mod config_common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use config_common::*;
use peroun_lib::config::hooks::hook_set_on_with;
use peroun_lib::config::notice::announce_with;
use peroun_lib::config::overview::{OverviewDeps, overview_with};
use peroun_lib::config::provenance::resolve_with;
use peroun_lib::config::types::{
    ConfigDeps, ConfigProvenance, NoKeys, Preview, TEXT_FALLBACK, TEXT_NOTICE_NOW,
    TEXT_OTHER_CONFIG_DIR, Written,
};
use peroun_lib::config::write::save_with;
use peroun_lib::editor::WriteEnds;
use peroun_lib::editor::save::editor_save_routed;
use peroun_lib::{AgentHost, SidecarSpec, StartRequest};
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(10);
const NOTICE_PREFIX: &str = "Agent configuration changed";

type Prov<'a> = &'a dyn Fn(&Path) -> Result<ConfigProvenance, String>;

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

// A temporary configuration with an agent host on the fake sidecar and two open sessions of
// the default agent: one in the project and one elsewhere.
struct Rig {
    w: World,
    host: AgentHost,
    inside: String,
    outside: String,
    scratch: PathBuf,
    log: PathBuf,
}

impl Rig {
    fn new() -> Rig {
        let w = World::new();
        let elsewhere = w.home.join("work").join("beta-project");
        let scratch = w.base.join("scratch");
        for dir in [&elsewhere, &scratch] {
            fs::create_dir_all(dir).unwrap();
        }
        let log = w.base.join("fake-calls.jsonl");
        let host = host_with(vec![
            ("PEROUN_FAKE_PROVENANCE".to_string(), "levels".to_string()),
            ("PEROUN_FAKE_LOG".to_string(), s(&log)),
        ]);
        let inside = start(&host, &w.project);
        let outside = start(&host, &elsewhere);
        Rig {
            w,
            host,
            inside,
            outside,
            scratch,
            log,
        }
    }

    fn run<R>(&self, f: impl FnOnce(&ConfigDeps<'_>) -> R) -> R {
        let live = self.host.list();
        let announce = |written: &Written| announce_with(&self.host, &live, written);
        let deps = ConfigDeps {
            env: &self.w.env,
            known: &self.w.known,
            state: &self.w.state,
            viewer: &self.w.viewer,
            consent: &self.w.consent,
            live: &live,
            announce: &announce,
            now_ms: self.w.now.load(Ordering::SeqCst),
            keys: &NoKeys,
        };
        f(&deps)
    }

    fn overview(&self, folder: Option<&Path>) -> Value {
        self.overview_by(folder, &|cwd: &Path| resolve_with(&self.host, cwd))
    }

    fn overview_by(&self, folder: Option<&Path>, provenance: Prov<'_>) -> Value {
        let live = self.host.list();
        let deps = OverviewDeps {
            env: &self.w.env,
            known: &self.w.known,
            ids: &self.w.state.ids,
            off: &self.w.state.off,
            live: &live,
            profiles: &[],
            scratch: &self.scratch,
            provenance,
            rulings: None,
        };
        let folder = folder.map(s);
        let o = overview_with(&deps, folder.as_deref()).unwrap_or_else(|e| panic!("{e}"));
        serde_json::to_value(o).unwrap()
    }

    fn routed_save(&self, id: &str, path: &Path, text: &str) -> Value {
        let base = hash_of(path).unwrap_or_default();
        self.run(|deps| editor_save_routed(deps, id, text, &base, WriteEnds::Lf))
            .map(|outcome| serde_json::to_value(outcome).unwrap())
            .unwrap_or_else(|e| panic!("editor save refused: {e}"))
    }
}

impl Rig {
    fn save(&self, preview: Result<Preview, String>) -> Value {
        let preview = preview.unwrap_or_else(|e| panic!("preview refused: {e}"));
        let id = preview
            .preview_id
            .unwrap_or_else(|| panic!("no preview id: {:?}", preview.problems));
        let saved = self.run(|deps| save_with(deps, &id));
        serde_json::to_value(saved.unwrap_or_else(|e| panic!("save refused: {e}"))).unwrap()
    }

    fn set_on(&self, hook_id: &str, on: bool) -> Value {
        let saved = self.save(self.run(|deps| hook_set_on_with(deps, hook_id, on)));
        assert_eq!(saved["kind"], "saved", "{saved}");
        saved
    }

    // The project session gets the notice for a project write; the one elsewhere does not.
    fn announced_inside_only(&self, want: &str) {
        wait_until("the notice", || {
            !config_notices(&self.host, &self.inside).is_empty()
        });
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(config_notices(&self.host, &self.inside), [want.to_string()]);
        assert!(config_notices(&self.host, &self.outside).is_empty());
    }

    fn calls(&self, method: &str) -> Vec<Value> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|v| v["method"] == method)
            .collect()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.host.shutdown();
    }
}

fn pretty(value: &Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(value).unwrap())
}

fn hooks_now() -> String {
    line(TEXT_NOTICE_NOW, "hooks")
}

fn line(template: &str, list: &str) -> String {
    template.replace("{list}", list)
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap_or_else(|| panic!("not a list: {v}"))
}

fn hook_rows(o: &Value) -> &Vec<Value> {
    list(&o["hooks"])
}

fn hook_row<'a>(o: &'a Value, command: &str, on: bool) -> &'a Value {
    hook_rows(o)
        .iter()
        .find(|h| h["command"] == command && h["on"] == on)
        .unwrap_or_else(|| panic!("no hook {command:?} on={on} in {}", o["hooks"]))
}

fn settings_item_id(o: &Value, level: &str) -> String {
    list(&o["levels"])
        .iter()
        .filter(|l| l["level"] == level)
        .flat_map(|l| list(&l["items"]))
        .find(|i| i["kind"] == "settings")
        .and_then(|i| i["id"].as_str())
        .unwrap_or_else(|| panic!("no {level} settings item"))
        .to_string()
}

fn with_hook(command: &str) -> String {
    pretty(&json!({ "hooks": { "PreToolUse": hook_group(command) } }))
}

// A save that adds a hook to the project's settings file asks once, backs up the old text and
// tells only the session in the project.
fn saved_end_to_end(r: &Rig, id: &str, path: &Path) {
    let text = with_hook("echo fake-e2e-hook");
    let outcome = r.routed_save(id, path, &text);
    assert_eq!(outcome["kind"], "saved", "{outcome}");
    assert_eq!(read(path), text);
    asked_once_with(&r.w, "echo fake-e2e-hook");
    let backups = r.w.backups_of(path);
    assert_eq!(backups.len(), 1, "{backups:?}");
    r.announced_inside_only(&hooks_now());
}

#[test]
fn editor_save_of_a_config_file_is_backed_up_and_announced() {
    let r = Rig::new();
    let path = r.w.settings_of("project");
    put(&path, "{}\n");
    let id = r.w.grant_config(&path);
    assert_eq!(
        r.w.viewer.origin(&id),
        Some(peroun_lib::viewer::access::Origin::Config)
    );
    saved_end_to_end(&r, &id, &path);
}

#[test]
fn file_tree_save_of_a_config_file_is_checked_end_to_end() {
    let r = Rig::new();
    let path = r.w.settings_of("project");
    put(&path, "{}\n");
    let (id, _granted) = r.w.grant_known(&path);
    assert_eq!(
        r.w.viewer.origin(&id),
        Some(peroun_lib::viewer::access::Origin::Known)
    );
    saved_end_to_end(&r, &id, &path);

    r.w.consent.clear();
    r.w.consent.refuse_code.store(true, Ordering::SeqCst);
    let before = read(&path);
    let outcome = r.routed_save(&id, &path, &with_hook("echo fake-refused-hook"));
    assert_eq!(outcome["kind"], "cancelled", "{outcome}");
    assert_eq!(read(&path), before);
    assert_eq!(r.w.backups_of(&path).len(), 1);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(config_notices(&r.host, &r.inside).len(), 1);
}

fn cmd(command: &str) -> Value {
    json!({ "type": "command", "command": command })
}

fn two_groups() -> Value {
    json!({ "hooks": { "PreToolUse": [
        { "matcher": "Bash", "hooks": [cmd("echo fake-first"), cmd("echo fake-last")] },
        { "matcher": "Write", "hooks": [cmd("echo fake-write")] },
    ] } })
}

#[test]
fn hook_off_and_on_end_to_end() {
    let r = Rig::new();
    let path = r.w.settings_of("project");
    put_json(&path, &two_groups());
    let before: Value = serde_json::from_str(&read(&path)).unwrap();

    let o = r.overview(Some(&r.w.project));
    let live_id = id_of(&o, "echo fake-last", true);
    r.set_on(&live_id, false);
    assert!(!read(&path).contains("echo fake-last"));
    r.announced_inside_only(&hooks_now());

    let o = r.overview(Some(&r.w.project));
    assert!(
        hook_rows(&o)
            .iter()
            .all(|h| h["command"] != "echo fake-last" || h["on"] == false),
        "{}",
        o["hooks"]
    );
    let off = hook_row(&o, "echo fake-last", false);
    assert_eq!(off["level"], "project");
    assert_eq!(off["event"], "PreToolUse");
    assert_eq!(off["matcher"], "Bash");
    assert_eq!(off["runnable"], false);
    let off_id = off["id"].as_str().unwrap().to_string();
    assert_ne!(off_id, live_id);

    r.w.consent.clear();
    r.set_on(&off_id, true);
    asked_once_with(&r.w, "echo fake-last");
    let after: Value = serde_json::from_str(&read(&path)).unwrap();
    assert_eq!(after, before);
    let bash = &after["hooks"]["PreToolUse"][0];
    assert_eq!(bash["matcher"], "Bash");
    assert_eq!(list(&bash["hooks"]).last(), Some(&cmd("echo fake-last")));

    let o = r.overview(Some(&r.w.project));
    assert!(
        hook_rows(&o).iter().all(|h| h["on"] == true),
        "{}",
        o["hooks"]
    );
    assert_eq!(hook_row(&o, "echo fake-last", true)["matcher"], "Bash");
    assert_eq!(r.w.backups_of(&path).len(), 2);
}

fn winners(o: &Value) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = list(&o["effective"])
        .iter()
        .filter(|r| r["level"] != "managed")
        .map(|r| {
            let text = |k: &str| r[k].as_str().unwrap().to_string();
            (text("path"), text("level"))
        })
        .collect();
    found.sort();
    found
}

fn pairs(want: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = want
        .iter()
        .map(|(p, l)| ((*p).to_string(), (*l).to_string()))
        .collect();
    found.sort();
    found
}

#[test]
fn overview_uses_the_agent_s_order() {
    let r = Rig::new();
    put_json(
        &r.w.settings_of("project"),
        &json!({
            "model": "fake-model-project",
            "outputStyle": "fake-project-style",
            "permissions": { "defaultMode": "acceptEdits" },
        }),
    );
    put_json(
        &r.w.settings_of("local"),
        &json!({ "model": "fake-model-local", "env": { "SAMPLE_VAR": "fake-local" } }),
    );

    let o = r.overview(Some(&r.w.project));
    assert_eq!(o["provenance"], Value::Null, "the answer was not read");
    let asked = r.calls("config/resolve");
    assert_eq!(asked.len(), 1, "{asked:?}");
    let sent = PathBuf::from(asked[0]["cwd"].as_str().unwrap());
    assert_eq!(fs::canonicalize(sent).unwrap(), r.w.project);

    // The fixture's local tier sets no model, so the project's wins over the local file's.
    assert_eq!(
        winners(&o),
        pairs(&[
            ("model", "project"),
            ("outputStyle", "project"),
            ("permissions.defaultMode", "project"),
            ("env.SAMPLE_VAR", "local"),
            ("env.ANTHROPIC_MODEL", "local"),
        ])
    );
    let model = list(&o["effective"])
        .iter()
        .find(|row| row["path"] == "model")
        .unwrap();
    assert_eq!(
        model["value"],
        json!({ "kind": "plain", "value": "fake-model-project" })
    );
    assert_eq!(model["overridden"], true, "env.ANTHROPIC_MODEL outranks it");
    let env_model = list(&o["effective"])
        .iter()
        .find(|row| row["path"] == "env.ANTHROPIC_MODEL")
        .unwrap();
    assert_eq!(
        env_model["value"],
        json!({ "kind": "plain", "value": "m-env-local" })
    );

    // Without the agent's answer the documented order gives the local file's model instead.
    let fallback = r.overview_by(Some(&r.w.project), &|_: &Path| {
        Err("fake: no answer".to_string())
    });
    assert_eq!(fallback["provenance"], TEXT_FALLBACK);
    let documented = winners(&fallback);
    assert!(
        documented.contains(&("model".to_string(), "local".to_string())),
        "{documented:?}"
    );
}

fn id_of(o: &Value, command: &str, on: bool) -> String {
    hook_row(o, command, on)["id"].as_str().unwrap().to_string()
}

fn hooks_at_three_levels(r: &Rig) {
    let group = |matcher: Option<&str>, commands: &[&str]| {
        let hooks: Vec<Value> = commands.iter().map(|c| cmd(c)).collect();
        match matcher {
            Some(m) => json!([{ "matcher": m, "hooks": hooks }]),
            None => json!([{ "hooks": hooks }]),
        }
    };
    let files = [
        (
            "user",
            "Stop",
            None,
            ["echo fake-user-a", "echo fake-user-b"],
        ),
        (
            "project",
            "PreToolUse",
            Some("Bash"),
            ["echo fake-project-a", "echo fake-project-b"],
        ),
        (
            "local",
            "PostToolUse",
            Some("Edit"),
            ["echo fake-local-a", "echo fake-local-b"],
        ),
    ];
    for (level, event, matcher, commands) in files {
        let value = json!({ "hooks": { event: group(matcher, &commands) } });
        put_json(&r.w.settings_of(level), &value);
    }
}

#[test]
fn overview_lists_hooks_and_off_records() {
    let r = Rig::new();
    hooks_at_three_levels(&r);
    let o = r.overview(Some(&r.w.project));
    for level in ["user", "project", "local"] {
        r.set_on(&id_of(&o, &format!("echo fake-{level}-b"), true), false);
    }

    let o = r.overview(Some(&r.w.project));
    let rows = hook_rows(&o);
    assert_eq!(rows.len(), 6, "{}", o["hooks"]);
    for level in ["user", "project", "local"] {
        let live = hook_row(&o, &format!("echo fake-{level}-a"), true);
        let off = hook_row(&o, &format!("echo fake-{level}-b"), false);
        assert_eq!(live["level"], level);
        assert_eq!(off["level"], level);
        // The fixture's user tier names another config folder, so that level is read-only.
        let writable = level != "user";
        assert_eq!(read_only(&o, level).is_null(), writable, "{}", o["levels"]);
        assert_eq!(off["editable"], writable, "{off}");
        assert_eq!(live["editable"], writable, "{live}");
    }
    assert_eq!(read_only(&o, "user"), TEXT_OTHER_CONFIG_DIR);
    let mut ids: Vec<&str> = rows.iter().map(|h| h["id"].as_str().unwrap()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 6, "{ids:?}");

    for row in rows {
        let id = row["id"].as_str().unwrap();
        let on = row["on"] == false;
        let preview = r
            .run(|deps| hook_set_on_with(deps, id, on))
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(preview.preview_id.is_some(), "{id}: {:?}", preview.problems);
    }
}

#[test]
fn hook_rows_name_their_file() {
    let r = Rig::new();
    let token = format!("echo {FAKE_JWT}");
    put_json(
        &r.w.settings_of("user"),
        &json!({ "hooks": { "Stop": [{ "hooks": [cmd(&token), cmd("echo fake-plain")] }] } }),
    );
    let project = r.w.settings_of("project");
    put_json(&project, &two_groups());
    let o = r.overview(Some(&r.w.project));
    r.set_on(&id_of(&o, "echo fake-write", true), false);
    // The same hook written back by hand, while its record is still kept.
    put_json(&project, &two_groups());

    let o = r.overview(Some(&r.w.project));
    for row in hook_rows(&o) {
        let level = row["level"].as_str().unwrap();
        let item = settings_item_id(&o, level);
        let id = row["id"].as_str().unwrap();
        assert!(
            id.starts_with(&format!("{item}/")),
            "{id} is not under {item}"
        );
        let off = id.starts_with(&format!("{item}/off-"));
        assert_eq!(off, row["on"] == false, "{row}");
    }
    let live = id_of(&o, "echo fake-write", true);
    let record = id_of(&o, "echo fake-write", false);
    assert_ne!(live, record);
    assert_eq!(
        hook_row(&o, "echo fake-write", true)["matcher"],
        hook_row(&o, "echo fake-write", false)["matcher"]
    );

    let text = o["hooks"].to_string();
    assert!(!text.contains(FAKE_JWT), "{text}");
    let hidden: Vec<&Value> = hook_rows(&o)
        .iter()
        .filter(|h| h["commandHidden"] == true)
        .collect();
    assert_eq!(hidden.len(), 1, "{text}");
    assert_eq!(hidden[0]["level"], "user");
    let shown = hidden[0]["command"].as_str().unwrap();
    assert!(
        shown.starts_with("echo ") && shown.contains(MASK),
        "{shown}"
    );
    assert_eq!(
        hook_row(&o, "echo fake-plain", true)["commandHidden"],
        false
    );
}

fn read_only<'a>(o: &'a Value, level: &str) -> &'a Value {
    let info = list(&o["levels"]).iter().find(|l| l["level"] == level);
    &info.unwrap_or_else(|| panic!("no {level} level"))["readOnly"]
}
