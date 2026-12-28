mod config_common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, UNIX_EPOCH};

use config_common::*;
use peroun_cli::parse_plugin_list;
use peroun_config::locations::roots;
use peroun_config::stamps::stamps;
use peroun_config::{ItemKind, Level};
use peroun_lib::config::files::delete_with;
use peroun_lib::config::hooks::hook_set_on_with;
use peroun_lib::config::move_key::move_key_with;
use peroun_lib::config::notice::announce_with;
use peroun_lib::config::overview::{OverviewDeps, overview_with};
use peroun_lib::config::plugin_items::plugin_items_with;
use peroun_lib::config::provenance::resolve_with;
use peroun_lib::config::rulings::{Rulings, refusal};
use peroun_lib::config::types::{
    ConfigDeps, ConfigProvenance, Consent, KeyStore, OUTSIDE_SETTLE_POLLS, ProfileKeys,
    TEXT_HOOK_CHANGED, TEXT_NOTICE_NOW, TEXT_NOTICE_OUTSIDE, TEXT_NOTICE_RESTART,
    TEXT_OTHER_CONFIG_DIR, TEXT_PLUGIN_READ_ONLY, Written,
};
use peroun_lib::config::write::{preview_with, save_with};
use peroun_lib::editor::WriteEnds;
use peroun_lib::editor::save::editor_save_routed;
use peroun_lib::viewer::access::GONE;
use peroun_lib::{AgentHost, ProfileKind, ProfileStore, SidecarSpec, StartRequest};
use peroun_secrets::MemoryStore;
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(10);
const NOTICE_PREFIX: &str = "Agent configuration changed";
const KEY: &str = "FAKE_KEY_moved-e2e-0000-not-real";
const API: &str = "ANTHROPIC_API_KEY";
const PROFILE: &str = "Fake moved key";

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn host_with(env: Vec<(String, String)>) -> AgentHost {
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar-config.mjs"),
        env,
    };
    AgentHost::new(spec, |_, _| {}).with_request_timeout(Duration::from_secs(5))
}

fn wait_until(what: &str, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + WAIT;
    while Instant::now() < end {
        if f() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out waiting for {what}");
}

fn start(host: &AgentHost, cwd: &Path) -> String {
    let req = StartRequest {
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: None,
        agent_id: None,
    };
    let key = host
        .start(req, Path::new("/opt/tools/claude"), None)
        .unwrap();
    wait_until("ready", || {
        host.list()
            .iter()
            .any(|s| s.key == key && s.state == "ready")
    });
    key
}

fn config_notices(host: &AgentHost, key: &str) -> Vec<String> {
    host.history(key)
        .unwrap()
        .iter()
        .filter(|e| e["event"]["kind"] == "notice")
        .filter_map(|e| e["event"]["text"].as_str().map(str::to_string))
        .filter(|t| t.starts_with(NOTICE_PREFIX))
        .collect()
}

fn line(template: &str, list: &str) -> String {
    template.replace("{list}", list)
}

fn settle() -> usize {
    usize::try_from(OUTSIDE_SETTLE_POLLS).unwrap()
}

// Each write gets a later modification time and its own size, so a stamp never repeats.
fn put_outside(path: &Path, text: &str) {
    static TICK: AtomicU64 = AtomicU64::new(0);
    put(path, text);
    let tick = TICK.fetch_add(1, Ordering::SeqCst);
    let when = UNIX_EPOCH + Duration::from_secs(1_800_000_000 + tick * 7);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(when)
        .unwrap();
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap_or_else(|| panic!("not a list: {v}"))
}

fn str_of(v: &Value) -> String {
    v.as_str()
        .unwrap_or_else(|| panic!("not a string: {v}"))
        .to_string()
}

fn is_plg(id: &str) -> bool {
    id.strip_prefix("plg-")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn to_value<T: serde::Serialize>(r: Result<T, String>) -> Result<Value, String> {
    r.map(|v| serde_json::to_value(v).unwrap())
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, out);
        } else {
            out.push(path);
        }
    }
}

// A temporary configuration with an agent host on the fake sidecar, two open sessions of the
// default agent (one in the project, one elsewhere) and a profile store over memory.
struct Rig {
    w: World,
    host: AgentHost,
    inside: String,
    outside: String,
    scratch: PathBuf,
    profiles: ProfileStore,
}

impl Rig {
    fn new() -> Rig {
        Rig::with(World::new())
    }

    fn with(w: World) -> Rig {
        let elsewhere = w.home.join("work").join("beta-project");
        let scratch = w.base.join("scratch");
        for dir in [&elsewhere, &scratch] {
            fs::create_dir_all(dir).unwrap();
        }
        let file = w.base.join("data").join("profiles.json");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let profiles = ProfileStore::new(&file, Box::new(MemoryStore::new()));
        let host = host_with(vec![(
            "PEROUN_FAKE_PROVENANCE".to_string(),
            "levels".to_string(),
        )]);
        let inside = start(&host, &w.project);
        let outside = start(&host, &elsewhere);
        Rig {
            w,
            host,
            inside,
            outside,
            scratch,
            profiles,
        }
    }

    fn run<R>(&self, f: impl FnOnce(&ConfigDeps<'_>) -> R) -> R {
        self.run_by(&self.w.consent, f)
    }

    fn run_by<R>(&self, consent: &dyn Consent, f: impl FnOnce(&ConfigDeps<'_>) -> R) -> R {
        let live = self.host.list();
        let announce = |written: &Written| announce_with(&self.host, &live, written);
        let keys = ProfileKeys {
            profiles: &self.profiles,
        };
        let deps = ConfigDeps {
            env: &self.w.env,
            known: &self.w.known,
            state: &self.w.state,
            viewer: &self.w.viewer,
            consent,
            live: &live,
            announce: &announce,
            now_ms: self.w.now.load(Ordering::SeqCst),
            keys: &keys,
        };
        f(&deps)
    }

    fn overview_deps<R>(
        &self,
        rulings: Option<&Rulings>,
        f: impl FnOnce(&OverviewDeps<'_>) -> R,
    ) -> R {
        let live = self.host.list();
        let provenance =
            |cwd: &Path| -> Result<ConfigProvenance, String> { resolve_with(&self.host, cwd) };
        let deps = OverviewDeps {
            env: &self.w.env,
            known: &self.w.known,
            ids: &self.w.state.ids,
            off: &self.w.state.off,
            live: &live,
            profiles: &[],
            scratch: &self.scratch,
            provenance: &provenance,
            rulings,
        };
        f(&deps)
    }

    fn overview(&self, rulings: Option<&Rulings>) -> Value {
        let folder = s(&self.w.project);
        let o = self.overview_deps(rulings, |deps| overview_with(deps, Some(&folder)));
        serde_json::to_value(o.unwrap_or_else(|e| panic!("{e}"))).unwrap()
    }

    // One poll of the real watch, posting into the host's sessions.
    fn poll(&self) {
        let live = self.host.list();
        self.w
            .state
            .watch
            .poll_with(&self.w.env, &self.w.known, &live, &|key, text| {
                self.host.post_notice(key, text);
            });
    }

    fn polls(&self, n: usize) {
        for _ in 0..n {
            self.poll();
        }
    }

    fn notices(&self) -> (Vec<String>, Vec<String>) {
        (
            config_notices(&self.host, &self.inside),
            config_notices(&self.host, &self.outside),
        )
    }

    fn quiet(&self) {
        assert_eq!(self.notices(), (Vec::new(), Vec::new()));
    }

    fn routed_save(&self, id: &str, path: &Path, text: &str) -> Result<Value, String> {
        let base = hash_of(path).unwrap_or_default();
        to_value(self.run(|deps| editor_save_routed(deps, id, text, &base, WriteEnds::Lf)))
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.host.shutdown();
    }
}

#[test]
fn outside_change_reaches_the_right_session_once() {
    let r = Rig::new();
    let file = r.w.project.join("CLAUDE.md");
    put_outside(&file, "# Fake notes\n");
    r.poll();
    r.quiet();

    put_outside(&file, "# Fake notes, changed outside\n");
    r.polls(settle() - 1);
    r.quiet();
    r.poll();
    let want = vec![line(TEXT_NOTICE_OUTSIDE, "instructions")];
    assert_eq!(r.notices(), (want.clone(), Vec::new()));

    r.polls(settle() + 1);
    assert_eq!(r.notices(), (want, Vec::new()));
}

fn bindings(chord: &str) -> Value {
    json!({ "bindings": [{ "context": "Chat", "bindings": { chord: "command:fake-review" } }] })
}

#[test]
fn outside_keybindings_change_is_not_announced() {
    let r = Rig::new();
    let keys = r.w.config.join("keybindings.json");
    let notes = r.w.config.join("CLAUDE.md");
    put_outside(&keys, &format!("{}\n", bindings("ctrl+k")));
    put_outside(&notes, "# Fake user notes\n");

    let listed = stamps(&roots(&r.w.env, None), std::slice::from_ref(&r.w.project));
    let found = listed.iter().find(|s| s.path == keys);
    let found = found.unwrap_or_else(|| panic!("{} not in {listed:?}", keys.display()));
    assert_eq!(
        (found.level, found.kind),
        (Level::User, ItemKind::Keybindings)
    );

    r.poll();
    put_outside(&keys, &format!("{}\n", bindings("ctrl+shift+k")));
    r.polls(settle() + 2);
    r.quiet();

    // The watch is live: a user instruction change reaches both sessions.
    put_outside(&notes, "# Fake user notes, changed outside\n");
    r.polls(settle());
    let want = vec![line(TEXT_NOTICE_OUTSIDE, "instructions")];
    assert_eq!(r.notices(), (want.clone(), want));
}

#[test]
fn own_save_is_announced_once_only() {
    let r = Rig::new();
    let file = r.w.project.join("CLAUDE.md");
    put_outside(&file, "# Fake notes\n");
    r.polls(2);
    r.quiet();

    let id = r.w.grant_config(&file);
    let text = "# Fake notes, saved in the editor\n";
    let outcome = r
        .routed_save(&id, &file, text)
        .unwrap_or_else(|e| panic!("editor save refused: {e}"));
    assert_eq!(outcome["kind"], "saved", "{outcome}");
    assert_eq!(read(&file), text);
    let want = vec![line(TEXT_NOTICE_RESTART, "instructions")];
    assert_eq!(r.notices(), (want.clone(), Vec::new()));

    r.polls(settle() + 2);
    assert_eq!(r.notices(), (want, Vec::new()));
}

fn with_key() -> String {
    let value = json!({ "model": "fake-model", "env": { API: KEY, "FAKE_FLAG": "1" } });
    format!("{}\n", serde_json::to_string_pretty(&value).unwrap())
}

#[test]
fn moved_key_reaches_the_profile_then_leaves_the_file() {
    let r = Rig::new();
    let user = r.w.settings_of("user");
    put_outside(&user, &with_key());
    r.polls(2);

    let item = r.w.user_settings_id();
    let preview = r
        .run(|deps| move_key_with(deps, &item, API, PROFILE))
        .unwrap_or_else(|e| panic!("move refused: {e}"));
    let id = preview
        .preview_id
        .unwrap_or_else(|| panic!("no preview id: {:?}", preview.problems));
    let saved = to_value(r.run(|deps| save_with(deps, &id))).unwrap();
    assert_eq!(saved["kind"], "saved", "{saved}");

    let profiles = r.profiles.list().unwrap();
    let moved: Vec<_> = profiles
        .iter()
        .filter(|p| !matches!(p.kind, ProfileKind::Inherit))
        .collect();
    assert_eq!(moved.len(), 1, "{profiles:?}");
    assert_eq!(moved[0].name, PROFILE);
    assert!(moved[0].has_secret);
    let keys = ProfileKeys {
        profiles: &r.profiles,
    };
    assert_eq!(keys.read_key(&moved[0].id).unwrap().as_deref(), Some(KEY));

    let now = read(&user);
    assert!(!now.contains(KEY) && !now.contains(API), "{now}");
    assert!(now.contains("FAKE_FLAG"), "{now}");
    assert_eq!(r.w.backups_of(&user).len(), 1);
    let mut all = Vec::new();
    files_under(r.w.state.backups.dir(), &mut all);
    assert!(!all.is_empty());
    for file in &all {
        let bytes = fs::read(file).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains(KEY), "{} holds the key", file.display());
    }

    let want = vec![line(TEXT_NOTICE_NOW, "environment")];
    assert_eq!(r.notices(), (want.clone(), want.clone()));
    r.polls(settle() + 1);
    assert_eq!(r.notices(), (want.clone(), want));
}

fn hook_id(o: &Value, command: &str) -> String {
    let row = list(&o["hooks"])
        .iter()
        .find(|h| h["command"] == command)
        .unwrap_or_else(|| panic!("no hook {command:?} in {}", o["hooks"]));
    str_of(&row["id"])
}

fn read_only<'a>(o: &'a Value, level: &str) -> &'a Value {
    let info = list(&o["levels"]).iter().find(|l| l["level"] == level);
    &info.unwrap_or_else(|| panic!("no {level} level"))["readOnly"]
}

fn form_preview(r: &Rig, level: &str) -> Value {
    let target = serde_json::from_value(r.w.target(level)).unwrap();
    let edits: Vec<_> = serde_json::from_value(json!([
        { "op": "set", "path": ["model"], "value": "fake-model-form" }
    ]))
    .unwrap();
    let path = r.w.settings_of(level);
    let base = hash_of(&path);
    to_value(r.run(|deps| preview_with(deps, &target, &edits, base.as_deref())))
        .unwrap_or_else(|e| panic!("an error, not a preview: {e}"))
}

#[test]
fn ruled_level_refuses_forms_hooks_and_editor() {
    let r = Rig::new();
    let user = r.w.settings_of("user");
    put_json(
        &user,
        &json!({ "model": "fake-user-model", "hooks": { "PreToolUse": hook_group("echo fake-user-hook") } }),
    );
    let before = read(&user);
    let rulings = &r.w.state.rulings;
    assert_eq!(refusal(rulings, &user, Level::User), None);

    let o = r.overview(Some(rulings));
    let line = TEXT_OTHER_CONFIG_DIR;
    assert_eq!(read_only(&o, "user"), line);
    assert_eq!(refusal(rulings, &user, Level::User), Some(line));

    let preview = form_preview(&r, "user");
    assert!(preview["previewId"].is_null(), "{preview}");
    let want = json!({ "path": "", "message": line });
    assert!(list(&preview["problems"]).contains(&want), "{preview}");

    let hook = hook_id(&o, "echo fake-user-hook");
    let switched = to_value(r.run(|d| hook_set_on_with(d, &hook, false)));
    assert_refused_with(&switched, line);

    let grant = r.w.grant_config(&user);
    let edited = before.replace("fake-user-model", "fake-editor-model");
    assert_eq!(r.routed_save(&grant, &user, &edited), Err(line.to_string()));

    assert_eq!(read(&user), before);
    assert!(r.w.backups_of(&user).is_empty());
    assert!(r.w.consent.asked_nothing());
    r.quiet();

    let project = form_preview(&r, "project");
    assert!(project["previewId"].is_string(), "{project}");
}

fn plugin_fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/config/plugins")
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

// The probe's listing with its paths moved into this configuration and its plugin folders copied.
fn placed_listing(r: &Rig) -> Vec<u8> {
    const RECORDED: &str = "/home/someone/.claude/plugins/";
    let text = fs::read_to_string(plugin_fixtures().join("listing-folder.json")).unwrap();
    let mut rows: Vec<Value> = serde_json::from_str(&text).unwrap();
    let plugins = r.w.config.join("plugins");
    for row in &mut rows {
        if let Some(path) = row["installPath"].as_str().map(str::to_string) {
            let dir = plugins.join(path.strip_prefix(RECORDED).unwrap());
            let id = str_of(&row["id"]);
            let name = id.split('@').next().unwrap();
            copy_dir(&plugin_fixtures().join(name), &dir);
            row["installPath"] = json!(s(&dir));
        }
        if row["projectPath"].is_string() {
            row["projectPath"] = json!(s(&r.w.project));
        }
    }
    serde_json::to_vec(&rows).unwrap()
}

fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    files_under(dir, &mut all);
    all.sort();
    all.into_iter()
        .map(|p| {
            let bytes = fs::read(&p).unwrap();
            (p, bytes)
        })
        .collect()
}

#[test]
fn plugin_items_from_the_fake_listing() {
    let r = Rig::new();
    put_json(
        &r.w.settings_of("project"),
        &json!({ "hooks": { "Stop": hook_group("echo fake-project-hook") } }),
    );
    put(&r.w.project.join("CLAUDE.md"), "# Fake notes\n");
    let bytes = placed_listing(&r);
    let before = r.overview(None);
    let files = snapshot(&r.w.base);

    let folder = s(&r.w.project);
    let listing = |_: &Path| parse_plugin_list(&bytes).map_err(|_| "fake: no listing".to_string());
    let got = r
        .overview_deps(None, |deps| {
            plugin_items_with(deps, &r.w.state.plugin_files, &listing, Some(&folder))
        })
        .unwrap_or_else(|e| panic!("plugin items refused: {e}"));
    let got = serde_json::to_value(got).unwrap();

    let items = list(&got["items"]);
    let hooks = list(&got["hooks"]);
    let plugins: BTreeSet<String> = items.iter().map(|i| str_of(&i["plugin"])).collect();
    let want: BTreeSet<String> = ["p-local", "p-proj", "p-user"]
        .iter()
        .map(|n| format!("{n}@sample-market"))
        .collect();
    assert_eq!(plugins, want, "{got}");
    assert!(!hooks.is_empty(), "{got}");
    for item in items {
        let plugin = str_of(&item["plugin"]);
        assert_eq!(
            item["readOnly"],
            TEXT_PLUGIN_READ_ONLY.replace("{id}", &plugin),
            "{item}"
        );
        let id = str_of(&item["id"]);
        assert!(is_plg(&id), "{item}");
        assert_refused_with(&to_value(r.run(|d| delete_with(d, &id))), GONE);
    }
    for hook in hooks {
        assert!(hook["plugin"].is_string(), "{hook}");
        assert_eq!(hook["editable"], false, "{hook}");
        assert_eq!(hook["runnable"], false, "{hook}");
        let id = str_of(&hook["id"]);
        let (prefix, _) = id.split_once('/').unwrap_or_else(|| panic!("{id}"));
        assert!(is_plg(prefix), "{hook}");
        for on in [true, false] {
            let got = to_value(r.run(|d| hook_set_on_with(d, &id, on)));
            assert_refused_with(&got, TEXT_HOOK_CHANGED);
        }
        assert_refused_with(&to_value(r.run(|d| delete_with(d, prefix))), GONE);
    }

    let after = r.overview(None);
    assert_eq!(after["levels"], before["levels"]);
    assert_eq!(after["hooks"], before["hooks"]);
    assert_eq!(snapshot(&r.w.base), files);
    assert!(r.w.consent.asked_nothing());
    r.quiet();
}

#[cfg(windows)]
mod windows {
    use std::sync::Mutex;

    use peroun_lib::config::run::hook_run_with;
    use peroun_lib::config::types::{CodeChange, HookRun};

    use super::*;

    #[derive(Default)]
    struct Yes {
        runs: Mutex<Vec<(String, String)>>,
    }

    impl Consent for Yes {
        fn confirm_code(&self, _changes: &[CodeChange]) -> bool {
            true
        }
        fn confirm_secret(&self, _names: &[String]) -> bool {
            true
        }
        fn confirm_run(&self, command: &str, shell: &str) -> bool {
            let asked = (command.to_string(), shell.to_string());
            self.runs.lock().unwrap().push(asked);
            true
        }
    }

    // The runner's own search path and install folders, so the agent's shell is found.
    fn runner_world() -> World {
        let mut w = World::new();
        let path = std::env::var_os("PATH").unwrap_or_default();
        w.env.path = std::env::split_paths(&path).collect();
        for name in [
            "PATH",
            "PATHEXT",
            "SystemRoot",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "CLAUDE_CODE_GIT_BASH_PATH",
        ] {
            if let Ok(value) = std::env::var(name) {
                w.env.vars.insert(name.to_string(), value);
            }
        }
        let local = w.base.join("local");
        fs::create_dir_all(&local).unwrap();
        w.env.vars.insert("USERPROFILE".to_string(), s(&w.home));
        for name in ["TEMP", "TMP", "APPDATA", "LOCALAPPDATA"] {
            w.env.vars.insert(name.to_string(), s(&local));
        }
        w
    }

    fn scratch_left(temp: &Path) -> Vec<String> {
        fs::read_dir(temp)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|name| name.starts_with("hook-run-"))
            .collect()
    }

    fn ran(r: &Rig, consent: &Yes, temp: &Path, id: &str) -> HookRun {
        let sample = r#"{"hook_event_name":"PreToolUse","cwd":"<scratch>"}"#;
        r.run_by(consent, |deps| hook_run_with(deps, temp, id, sample))
            .unwrap_or_else(|e| panic!("{id}: {e}"))
            .unwrap_or_else(|| panic!("{id}: cancelled"))
    }

    fn file_name(path: &str) -> String {
        Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default()
    }

    #[test]
    fn windows_test_run_end_to_end() {
        let r = Rig::with(runner_world());
        let hook = |shell: Option<&str>| match shell {
            Some(shell) => json!({ "type": "command", "command": "exit 4", "shell": shell }),
            None => json!({ "type": "command", "command": "exit 3" }),
        };
        put_json(
            &r.w.settings_of("project"),
            &json!({ "hooks": { "PreToolUse": [
                { "matcher": "Bash", "hooks": [hook(None), hook(Some("powershell"))] }
            ] } }),
        );
        let o = r.overview(None);
        let temp = r.w.base.join("run");
        fs::create_dir_all(&temp).unwrap();
        let consent = Yes::default();

        let default = ran(&r, &consent, &temp, &hook_id(&o, "exit 3"));
        assert_eq!(default.code, Some(3), "{default:?}");
        let label = default.shell.clone().unwrap_or_default();
        assert!(
            ["bash.exe", "pwsh.exe"].contains(&label.as_str()),
            "{label}"
        );

        let ps = ran(&r, &consent, &temp, &hook_id(&o, "exit 4"));
        assert_eq!(ps.code, Some(4), "{ps:?}");
        let ps_label = ps.shell.clone().unwrap_or_default();
        assert!(
            ["pwsh.exe", "powershell.exe"].contains(&ps_label.as_str()),
            "{ps_label}"
        );

        let asked = consent.runs.lock().unwrap().clone();
        assert_eq!(asked.len(), 2, "{asked:?}");
        assert_eq!(asked[0].0, "exit 3");
        assert_eq!(file_name(&asked[0].1), label);
        assert_eq!(asked[1].0, "exit 4");
        assert_eq!(file_name(&asked[1].1), ps_label);
        assert!(scratch_left(&temp).is_empty(), "{:?}", scratch_left(&temp));
        r.quiet();
    }
}
