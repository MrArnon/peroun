mod config_common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::Ordering;

use config_common::*;
use peroun_config::Edit;
#[cfg(unix)]
use peroun_config::hooks::{HookShell, hooks_of};
use peroun_config::locations::roots;
#[cfg(unix)]
use peroun_config::{ItemKind, Level};
use peroun_lib::config::confirm::{confirm_fits, run_text};
use peroun_lib::config::files::{backups_with, delete_with, forget_backups_with, restore_with};
use peroun_lib::config::hooks::{hook_remove_with, hook_set_on_with};
use peroun_lib::config::overview::{OverviewDeps, overview_with};
use peroun_lib::config::previews::Then;
use peroun_lib::config::rulings::Rulings;
#[cfg(unix)]
use peroun_lib::config::run::{hook_run_with, hook_shell};
#[cfg(unix)]
use peroun_lib::config::types::TEXT_KEY_IN_BOTH;
use peroun_lib::config::types::{
    CodeChange, ConfigDeps, ConfigTarget, Consent, KeyStore, MAX_CONFIRM_CHARS, TEXT_LINKS_OUT,
    Written,
};
use peroun_lib::config::write::{check_target, preview_then_with, save_with};
use peroun_lib::editor::save::{CANNOT_SAVE, editor_open_routed};
use peroun_lib::{Profile, ProfileKind};
use serde_json::{Value, json};

const FAKE_KEY: &str = "sk-ant-fake-not-real-0000";
const KEY_NAME: &str = "ANTHROPIC_API_KEY";

#[derive(Default)]
struct Yes {
    asked: Mutex<Vec<String>>,
    runs: Mutex<Vec<(String, String)>>,
}

impl Consent for Yes {
    fn confirm_code(&self, _changes: &[CodeChange]) -> bool {
        self.asked.lock().unwrap().push("code".into());
        true
    }
    fn confirm_secret(&self, _names: &[String]) -> bool {
        self.asked.lock().unwrap().push("secret".into());
        true
    }
    fn confirm_run(&self, command: &str, shell: &str) -> bool {
        self.runs
            .lock()
            .unwrap()
            .push((command.to_string(), shell.to_string()));
        true
    }
}

#[derive(Default)]
struct Keys {
    calls: Mutex<Vec<String>>,
    // The keychain stand-in reads back what it was given, as the real one does.
    stored: Mutex<Option<String>>,
}

impl KeyStore for Keys {
    fn save_key(&self, profile: Profile, secret: &str) -> Result<(), String> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("save {}", profile.id));
        *self.stored.lock().unwrap() = Some(secret.to_string());
        Ok(())
    }
    fn read_key(&self, profile_id: &str) -> Result<Option<String>, String> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("read {profile_id}"));
        Ok(self.stored.lock().unwrap().clone())
    }
    fn forget(&self, profile_id: &str) -> Result<(), String> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("forget {profile_id}"));
        Ok(())
    }
}

struct Fakes {
    consent: Yes,
    keys: Keys,
}

fn fakes() -> Fakes {
    Fakes {
        consent: Yes::default(),
        keys: Keys::default(),
    }
}

fn quiet(_: &Written) {}

fn with<R>(w: &World, f: &Fakes, run: impl FnOnce(&ConfigDeps<'_>) -> R) -> R {
    let deps = ConfigDeps {
        env: &w.env,
        known: &w.known,
        state: &w.state,
        viewer: &w.viewer,
        consent: &f.consent,
        live: &[],
        announce: &quiet,
        now_ms: w.now.load(Ordering::SeqCst),
        keys: &f.keys,
    };
    run(&deps)
}

fn profile() -> Profile {
    Profile {
        id: "p-fake-moved".into(),
        name: "Fake moved key".into(),
        kind: ProfileKind::AnthropicApiKey,
        models: None,
        default_model: None,
        has_secret: false,
    }
}

fn never(_: &Path) -> Result<peroun_lib::config::types::ConfigProvenance, String> {
    Err("fake: never asked".to_string())
}

fn overview(w: &World, folder: Option<&Path>, rulings: Option<&Rulings>) -> Value {
    let deps = OverviewDeps {
        env: &w.env,
        known: &w.known,
        ids: &w.state.ids,
        off: &w.state.off,
        live: &[],
        profiles: &[],
        scratch: &w.base,
        provenance: &never,
        rulings,
    };
    let folder = folder.map(s);
    serde_json::to_value(overview_with(&deps, folder.as_deref()).unwrap()).unwrap()
}

fn user_target() -> ConfigTarget {
    serde_json::from_value(json!({ "level": "user", "folder": null })).unwrap()
}

fn key_world() -> (World, PathBuf) {
    let w = World::new();
    let user = w.settings_of("user");
    put_json(
        &user,
        &json!({ "env": { KEY_NAME: FAKE_KEY, "FAKE_VAR": "fake-one" }, "model": "fake-model" }),
    );
    (w, user)
}

// A key move's preview, held as the key-move pane makes it.
fn key_move(w: &World, f: &Fakes, user: &Path) -> String {
    let base = hash_of(user);
    let edits = [Edit::Remove(vec!["env".into(), KEY_NAME.into()])];
    let then = Then::MoveKey {
        name: KEY_NAME.into(),
        profile: profile(),
    };
    let preview = with(w, f, |d| {
        preview_then_with(d, &user_target(), &edits, base.as_deref(), Some(then))
    })
    .unwrap_or_else(|e| panic!("preview refused: {e}"));
    preview
        .preview_id
        .clone()
        .unwrap_or_else(|| panic!("no preview id: {}", serde_json::to_value(&preview).unwrap()))
}

fn env_of(path: &Path) -> Value {
    let value: Value = serde_json::from_str(&read(path)).unwrap();
    value["env"].clone()
}

#[cfg(unix)]
fn mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

// Whether this process can still create a file in a folder it made read-only.
#[cfg(unix)]
fn bypasses(dir: &Path) -> bool {
    let probe = dir.join("fake-probe");
    let wrote = fs::write(&probe, "x").is_ok();
    let _ = fs::remove_file(&probe);
    wrote
}

#[test]
fn move_key_hooks_wrap_the_write() {
    let (w, user) = key_world();
    let f = fakes();
    let id = key_move(&w, &f, &user);
    let saved = with(&w, &f, |d| save_with(d, &id)).unwrap_or_else(|e| panic!("save: {e}"));
    let saved = serde_json::to_value(saved).unwrap();
    assert_eq!(saved["kind"], "saved", "{saved}");
    assert!(saved["warning"].is_null(), "{saved}");
    let env = env_of(&user);
    assert!(env.get(KEY_NAME).is_none(), "the entry is removed: {env}");
    assert_eq!(env["FAKE_VAR"], "fake-one");
    assert!(!read(&user).contains(FAKE_KEY));

    #[cfg(unix)]
    {
        let (w, user) = key_world();
        let f = fakes();
        let before = read(&user);
        let id = key_move(&w, &f, &user);
        mode(&user, 0o444);
        mode(&w.config, 0o555);
        let skip = bypasses(&w.config);
        let result = with(&w, &f, |d| save_with(d, &id));
        mode(&w.config, 0o755);
        mode(&user, 0o644);
        if !skip {
            let line = result.expect_err("a failed write is an error");
            assert!(!line.is_empty());
            assert_eq!(read(&user), before, "the file is unchanged");
        }

        let (w, user) = key_world();
        let f = fakes();
        let before = read(&user);
        let id = key_move(&w, &f, &user);
        let backups = w.state.backups.dir().to_path_buf();
        fs::create_dir_all(&backups).unwrap();
        mode(&backups, 0o555);
        let skip = bypasses(&backups);
        let result = with(&w, &f, |d| save_with(d, &id));
        mode(&backups, 0o755);
        if !skip {
            // After the keychain step a failed backup leaves the key in both places.
            let line = result.expect_err("a failed backup is an error");
            assert!(
                line.starts_with(TEXT_KEY_IN_BOTH.split('{').next().unwrap()),
                "{line}"
            );
            assert_eq!(read(&user), before, "the file is unchanged");
        }
    }
}

// Every `id`, `itemId` and hook id string of an overview.
fn ids_in(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            for (k, x) in map {
                match (k.as_str(), x) {
                    ("id" | "itemId", Value::String(id)) => out.push(id.clone()),
                    _ => ids_in(x, out),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|x| ids_in(x, out)),
        _ => {}
    }
}

fn items_of(v: &Value) -> Vec<Value> {
    v["levels"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|l| l["items"].as_array().unwrap().clone())
        .collect()
}

fn plugin_tree(w: &World) -> PathBuf {
    let folder = w.config.join("plugins/cache/fake-market/fake-plugin/1.0.0");
    put(
        &folder.join(".claude-plugin/plugin.json"),
        "{ \"name\": \"fake-plugin\", \"version\": \"1.0.0\" }\n",
    );
    put(&folder.join("agents/fake-agent.md"), "Fake plugin agent.\n");
    put(
        &folder.join("commands/fake-cmd.md"),
        "Fake plugin command.\n",
    );
    put(&folder.join("skills/fake-skill/SKILL.md"), "Fake skill.\n");
    put_json(
        &folder.join("hooks/hooks.json"),
        &json!({ "hooks": { "Stop": hook_group("echo fake-plugin-hook") } }),
    );
    folder
}

fn files_under(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(at) = todo.pop() {
        for entry in fs::read_dir(&at).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                todo.push(path);
            } else {
                out.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    out
}

fn line<T>(result: Result<T, String>) -> Option<String> {
    result.err()
}

#[test]
fn config_ids_never_name_plugin_files_or_unrouted_imports() {
    let w = World::new();
    let plugins = w.config.join("plugins");
    let folder = plugin_tree(&w);
    put_json(
        &w.settings_of("user"),
        &json!({ "hooks": { "PreToolUse": hook_group("echo fake-user-hook") } }),
    );
    put_json(
        &w.settings_of("project"),
        &json!({ "hooks": { "Stop": hook_group("echo fake-project-hook") } }),
    );
    let import = w.home.join("fake-notes.md");
    put(&import, "Fake imported notes.\n");
    put(
        &w.project.join("CLAUDE.md"),
        "Fake notes.\n@../../fake-notes.md\n@~/fake-notes.md\n",
    );
    assert!(w.route(&import).is_none(), "the import has no route");
    #[cfg(unix)]
    {
        put(&w.base.join("elsewhere/out.md"), "Fake linked agent.\n");
        let agents = w.project.join(".claude/agents");
        fs::create_dir_all(&agents).unwrap();
        std::os::unix::fs::symlink(w.base.join("elsewhere/out.md"), agents.join("out.md")).unwrap();
    }

    let roots = roots(&w.env, Some(w.project.as_path()));
    let mut linked = 0;
    for view in [
        overview(&w, Some(w.project.as_path()), None),
        overview(&w, None, None),
    ] {
        let mut ids = Vec::new();
        ids_in(&view, &mut ids);
        assert!(ids.iter().any(|i| i.starts_with("cfg-")), "{view}");
        for id in ids.iter().filter(|i| i.starts_with("cfg-")) {
            let item = id.split('/').next().unwrap();
            let entry = w.state.ids.entry(item).unwrap_or_else(|| panic!("{id}"));
            assert!(
                !entry.path.starts_with(&plugins),
                "{id}: {}",
                entry.path.display()
            );
            assert_ne!(entry.path, import, "{id} names the unrouted import");
        }
        for item in items_of(&view) {
            let read_only = item["readOnly"].as_str();
            if read_only != Some(TEXT_LINKS_OUT) && item["level"] != "managed" {
                continue;
            }
            linked += usize::from(read_only == Some(TEXT_LINKS_OUT));
            let id = item["id"].as_str().unwrap();
            let entry = w.state.ids.entry(id).unwrap();
            assert!(
                check_target(&entry.path, &roots, &w.known).is_err(),
                "{id} stays refused: {item}"
            );
        }
    }
    #[cfg(unix)]
    assert!(linked > 0, "the link-out item is listed");
    let _ = linked;
    for managed in &roots.managed {
        let file = managed.join("managed-settings.json");
        assert!(
            check_target(&file, &roots, &w.known).is_err(),
            "{}",
            file.display()
        );
    }

    let f = fakes();
    let plugin_files = files_under(&folder);
    let backups = files_under(w.state.backups.dir());
    with(&w, &f, |d| {
        let gone = |id: &str| {
            vec![
                line(delete_with(d, id)),
                line(backups_with(d, id)),
                line(restore_with(d, id, "b-fake-1")),
                line(forget_backups_with(d, id)),
            ]
        };
        let unknown = gone("cfg-999999");
        assert!(unknown.iter().all(Option::is_some), "{unknown:?}");
        for id in ["plg-1", "plg-2", "imp-1"] {
            assert_eq!(gone(id), unknown, "{id}");
        }
        let hook = |id: &str| {
            vec![
                line(hook_remove_with(d, id)),
                line(hook_set_on_with(d, id, false)),
                line(hook_set_on_with(d, id, true)),
            ]
        };
        for (id, unknown) in [
            ("plg-1/fake-key", "cfg-999999/fake-key"),
            ("plg-1/off-fake-key", "cfg-999999/off-fake-key"),
            ("imp-1/fake-key", "cfg-999999/fake-key"),
        ] {
            let want = hook(unknown);
            assert!(want.iter().all(Option::is_some), "{want:?}");
            assert_eq!(hook(id), want, "{id}");
        }
    });
    assert_eq!(
        files_under(&folder),
        plugin_files,
        "no plugin file was touched"
    );
    assert_eq!(files_under(w.state.backups.dir()), backups);
    assert!(f.consent.asked.lock().unwrap().is_empty());
    assert!(f.keys.calls.lock().unwrap().is_empty());
}

// Ids issued anew by each overview read the same.
fn without_ids(v: &Value) -> Value {
    match v {
        Value::String(text) if text.starts_with("cfg-") => {
            let rest = text.split_once('/').map(|(_, r)| r).unwrap_or("");
            Value::String(format!("cfg-#/{rest}"))
        }
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, x)| (k.clone(), without_ids(x)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(without_ids).collect()),
        other => other.clone(),
    }
}

#[test]
fn overview_records_rulings_when_given() {
    let w = World::new();
    put_json(
        &w.settings_of("user"),
        &json!({ "model": "fake-model", "hooks": { "Stop": hook_group("echo fake-hook") } }),
    );
    put_json(&w.settings_of("project"), &json!({ "model": "fake-other" }));
    put(&w.project.join("CLAUDE.md"), "Fake notes.\n");
    let rulings = Rulings::default();
    for folder in [Some(w.project.as_path()), None] {
        let plain = overview(&w, folder, None);
        let ruled = overview(&w, folder, Some(&rulings));
        assert_eq!(without_ids(&ruled), without_ids(&plain), "{folder:?}");
    }
    let state = &w.state.rulings;
    let again = overview(&w, Some(w.project.as_path()), Some(state));
    assert_eq!(
        without_ids(&again),
        without_ids(&overview(&w, Some(w.project.as_path()), None))
    );
}

#[test]
fn editor_open_takes_the_refused_line() {
    let w = World::new();
    let settings = w.settings_of("project");
    put_json(&settings, &json!({ "model": "fake-model" }));
    let (id, _granted) = w.grant_known(&settings);
    let asked = Mutex::new(Vec::new());
    let open = |line: Option<&str>| {
        let refused = |p: &Path| {
            asked.lock().unwrap().push(p.to_path_buf());
            line.map(str::to_string)
        };
        editor_open_routed(&w.viewer, &id, &w.known, &w.roots(), &refused)
            .map(|t| serde_json::to_value(t).unwrap())
            .unwrap_or_else(|e| panic!("open refused: {e}"))
    };
    let text = open(None);
    assert_eq!(text["writable"], true, "{text}");
    let paths = asked.lock().unwrap().clone();
    assert!(!paths.is_empty(), "the open asks for a refusal");
    assert!(
        paths.iter().all(|p| *p == settings),
        "the canonical path: {paths:?}"
    );
    let text = open(Some("Fake ruled line"));
    assert_eq!(text["writable"], false, "{text}");
    assert_eq!(text["readOnly"], "Fake ruled line", "{text}");

    let folder = plugin_tree(&w);
    let agent = folder.join("agents/fake-agent.md");
    assert!(w.route(&agent).is_none(), "plugin files have no route");
    let id = w.grant_config(&agent);
    let none = |_: &Path| -> Option<String> { None };
    let text = editor_open_routed(&w.viewer, &id, &w.known, &w.roots(), &none)
        .map(|t| serde_json::to_value(t).unwrap())
        .unwrap();
    assert_eq!(text["writable"], false, "{text}");
    assert_eq!(text["readOnly"], CANNOT_SAVE, "{text}");
    let line = |_: &Path| Some("Fake plugin line".to_string());
    let text = editor_open_routed(&w.viewer, &id, &w.known, &w.roots(), &line)
        .map(|t| serde_json::to_value(t).unwrap())
        .unwrap();
    assert_eq!(text["writable"], false, "{text}");
    assert_eq!(text["readOnly"], "Fake plugin line", "{text}");
}

#[test]
fn run_text_names_the_shell() {
    let text = run_text("echo fake-run", "/fake/tools/bin/sh");
    let lines: Vec<&str> = text.split('\n').collect();
    let blank = lines
        .iter()
        .position(|l| l.trim().is_empty())
        .unwrap_or_else(|| panic!("the question ends with an empty line: {text:?}"));
    let shell = lines[blank + 1];
    assert!(shell.starts_with("Shell: "), "{text:?}");
    assert!(shell.contains("/fake/tools/bin/sh"), "{text:?}");
    let command = lines
        .iter()
        .position(|l| l.contains("echo fake-run"))
        .unwrap_or_else(|| panic!("the command is shown: {text:?}"));
    assert!(
        command > blank + 1,
        "the shell comes before the command: {text:?}"
    );
    assert!(
        lines[..blank].iter().all(|l| !l.contains("Shell: ")),
        "{text:?}"
    );

    let hidden = run_text("echo a\u{200b}b", "/bin/sh");
    let line = hidden.split('\n').find(|l| l.contains("echo a")).unwrap();
    let after = &line[line.find("echo a").unwrap() + "echo a".len()..];
    let code = after
        .strip_suffix('b')
        .unwrap_or_else(|| panic!("{line:?}"));
    assert!(!code.is_empty() && !code.contains('\u{200b}'), "{line:?}");
    let text = run_text("echo fake", "/fake/tools/ba\u{200b}sh");
    assert!(!text.contains('\u{200b}'), "{text:?}");
    assert!(
        text.contains(&format!("/fake/tools/ba{code}sh")),
        "the shell's hidden character shows as the command's do: {text:?}"
    );
    let control = run_text("echo fake", "/fake/tools/b\u{1b}[0mash");
    assert!(!control.contains('\u{1b}'), "{control:?}");

    let base = run_text("echo fake", "").chars().count();
    let room = count(MAX_CONFIRM_CHARS) - base;
    assert!(confirm_fits(&run_text("echo fake", &"x".repeat(room))));
    assert!(
        !confirm_fits(&run_text("echo fake", &"x".repeat(room + 1))),
        "the cap counts the shell"
    );
}

#[cfg(unix)]
#[test]
fn run_confirmation_gets_the_full_path() {
    let w = World::new();
    let settings = w.settings_of("project");
    put_json(
        &settings,
        &json!({ "hooks": { "PreToolUse": hook_group("echo fake-run") } }),
    );
    let value: Value = serde_json::from_str(&read(&settings)).unwrap();
    let hook = hooks_of(Level::Project, Some(&w.project), &value).remove(0);
    let item = w.issue(
        &settings,
        Level::Project,
        ItemKind::Settings,
        Some(&w.project),
    );
    let id = format!("{item}/{}", hook.key);
    let temp = w.base.join("runs");
    fs::create_dir_all(&temp).unwrap();

    let shell = hook_shell(&w.env, HookShell::Default).unwrap();
    assert!(shell.program.is_absolute(), "{:?}", shell.program);
    assert_eq!(shell.label, "/bin/sh");

    let f = fakes();
    let run = with(&w, &f, |d| hook_run_with(d, &temp, &id, "{}"))
        .unwrap_or_else(|e| panic!("run refused: {e}"))
        .expect("the fake consent says yes");
    let runs = f.consent.runs.lock().unwrap().clone();
    assert_eq!(
        runs,
        vec![(
            "echo fake-run".to_string(),
            shell.program.to_str().unwrap().to_string()
        )]
    );
    let run = serde_json::to_value(run).unwrap();
    assert_eq!(run["shell"], "/bin/sh", "{run}");
    assert_eq!(run["code"], 0, "{run}");
}
