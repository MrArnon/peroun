use std::collections::HashMap;
use std::fmt::Debug;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use peroun_config::hooks::{Hook, hooks_of};
use peroun_config::limits::{MAX_COMMAND_CHARS, MAX_HOOK_TIMEOUT_S, MAX_MATCHER_CHARS};
use peroun_config::{ItemKind, Level};
use peroun_edit::text::hash_hex;
use peroun_lib::config::hooks::{hook_edit_with, hook_remove_with, hook_set_on_with};
use peroun_lib::config::off::OffRecords;
use peroun_lib::config::types::{
    CodeChange, ConfigDeps, ConfigEntry, ConfigSaved, ConfigState, ConfigTarget, Consent,
    HookInput, MAX_OFF_HOOKS, MAX_PEROUN_CONFIG_BYTES, NoKeys, Preview, SettingsEdit,
    TEXT_MASK_SENT, Written,
};
use peroun_lib::config::write::{preview_with, save_with};
use peroun_lib::viewer::access::ViewerState;
use peroun_paths::{Env, Os};
use serde_json::{Value, json};

const NOW: u64 = 1_800_000_000_000;
const FIXED: &str = "A hook's event and matcher are fixed; add a new hook instead";
const TOO_MANY: &str = "Too many hooks are turned off; turn some on or remove them";
const SET_ASIDE: &str = "Turned-off hooks could not be read; the file was kept as";
const JWT: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJmYWtlLXVzZXIifQ.ZmFrZS1zaWduYXR1cmUtMDAwMA";

fn n<T: TryInto<usize>>(v: T) -> usize
where
    T::Error: Debug,
{
    v.try_into().unwrap()
}

fn n64<T: TryInto<u64>>(v: T) -> u64
where
    T::Error: Debug,
{
    v.try_into().unwrap()
}

fn host_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

fn quiet(_: &Written) {}

#[derive(Default)]
struct Fake {
    code: Mutex<Vec<Vec<CodeChange>>>,
    refuse_code: AtomicBool,
}

impl Consent for Fake {
    fn confirm_code(&self, changes: &[CodeChange]) -> bool {
        self.code.lock().unwrap().push(changes.to_vec());
        !self.refuse_code.load(Ordering::SeqCst)
    }
    fn confirm_secret(&self, _names: &[String]) -> bool {
        true
    }
    fn confirm_run(&self, _command: &str, _shell: &str) -> bool {
        false
    }
}

struct Rig {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    k: PathBuf,
    env: Env,
    known: Vec<PathBuf>,
    state: ConfigState,
    viewer: ViewerState,
    consent: Fake,
}

impl Rig {
    fn new() -> Rig {
        let tmp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let home = root.join("home");
        fs::create_dir_all(home.join(".claude")).unwrap();
        let k = root.join("alpha-project");
        fs::create_dir_all(k.join(".claude")).unwrap();
        let app = root.join("app-data");
        fs::create_dir_all(&app).unwrap();
        let env = Env {
            os: host_os(),
            home,
            vars: HashMap::new(),
            path: Vec::new(),
        };
        let state = ConfigState::new(app.join("config-backups"), app.join("agent-config.json"));
        Rig {
            _tmp: tmp,
            root,
            known: vec![k.clone()],
            k,
            env,
            state,
            viewer: ViewerState::default(),
            consent: Fake::default(),
        }
    }

    fn deps(&self) -> ConfigDeps<'_> {
        ConfigDeps {
            env: &self.env,
            known: &self.known,
            state: &self.state,
            viewer: &self.viewer,
            consent: &self.consent,
            live: &[],
            announce: &quiet,
            now_ms: NOW,
            keys: &NoKeys,
        }
    }

    fn settings(&self) -> PathBuf {
        self.k.join(".claude").join("settings.json")
    }

    fn write(&self, text: &str) {
        fs::write(self.settings(), text).unwrap();
    }

    fn read(&self) -> String {
        fs::read_to_string(self.settings()).unwrap()
    }

    fn value(&self) -> Value {
        serde_json::from_str(&self.read()).unwrap()
    }

    fn item(&self) -> String {
        self.state.ids.issue(ConfigEntry {
            path: fs::canonicalize(self.settings()).unwrap(),
            level: Level::Project,
            kind: ItemKind::Settings,
            folder: Some(self.k.clone()),
        })
    }

    fn hooks(&self) -> Vec<Hook> {
        hooks_of(Level::Project, Some(&self.k), &self.value())
    }

    fn hook(&self, command: &str) -> Hook {
        let found = self
            .hooks()
            .into_iter()
            .find(|h| h.command.as_deref() == Some(command));
        found.unwrap_or_else(|| panic!("no hook {command} in {}", self.read()))
    }

    fn id(&self, command: &str) -> String {
        format!("{}/{}", self.item(), self.hook(command).key)
    }

    fn target(&self) -> ConfigTarget {
        let folder = self.k.to_str().unwrap();
        serde_json::from_value(json!({ "level": "project", "folder": folder })).unwrap()
    }

    fn asked_code(&self) -> usize {
        self.consent.code.lock().unwrap().len()
    }
}

fn input(
    event: &str,
    matcher: Option<&str>,
    command: Option<&str>,
    timeout: Option<u64>,
) -> HookInput {
    let v = json!({ "event": event, "matcher": matcher, "command": command, "timeout": timeout });
    serde_json::from_value(v).unwrap()
}

fn held(r: Result<Preview, String>) -> String {
    let v = serde_json::to_value(r.unwrap_or_else(|e| panic!("{e}"))).unwrap();
    v["previewId"]
        .as_str()
        .unwrap_or_else(|| panic!("no preview id: {v}"))
        .to_string()
}

fn refused(r: Result<Preview, String>) -> String {
    match r {
        Err(e) => e,
        Ok(p) => {
            let v = serde_json::to_value(p).unwrap();
            assert!(v["previewId"].is_null(), "{v}");
            let problems = v["problems"].as_array().cloned().unwrap_or_default();
            assert!(!problems.is_empty(), "{v}");
            let lines: Vec<&str> = problems
                .iter()
                .filter_map(|p| p["message"].as_str())
                .collect();
            lines.join("\n")
        }
    }
}

fn saved(rig: &Rig, preview: &str) -> Value {
    let answer: ConfigSaved = save_with(&rig.deps(), preview).unwrap_or_else(|e| panic!("{e}"));
    serde_json::to_value(answer).unwrap()
}

fn cmd(text: &str) -> Value {
    json!({ "type": "command", "command": text })
}

const KEPT: &str = r#"{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          { "type": "command", "command": "fake-check --header 'Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJmYWtlLXVzZXIifQ.ZmFrZS1zaWduYXR1cmUtMDAwMA'", "timeout": 10 },
          { "type": "command", "command": "echo fake-plain" }
        ]
      }
    ]
  }
}
"#;

#[test]
fn kept_commands_and_fixed_matchers() {
    let rig = Rig::new();
    rig.write(KEPT);
    let line = KEPT.lines().find(|l| l.contains(JWT)).unwrap().trim();
    let token_line = line.split(", \"timeout\"").next().unwrap().to_string();
    let token = rig.hook(&format!("fake-check --header 'Bearer {JWT}'"));
    let id = format!("{}/{}", rig.item(), token.key);
    let keep = input("PreToolUse", Some("Bash"), None, Some(20));
    let preview = held(hook_edit_with(&rig.deps(), &rig.target(), &keep, Some(&id)));
    assert_eq!(saved(&rig, &preview)["kind"], "saved");
    let text = rig.read();
    assert!(
        text.contains(&token_line),
        "{token_line} not kept in {text}"
    );
    let v = rig.value();
    let hook = &v["hooks"]["PreToolUse"][0]["hooks"][0];
    assert_eq!(hook["timeout"], 20);
    assert_eq!(
        hook["command"],
        format!("fake-check --header 'Bearer {JWT}'")
    );

    let plain = rig.id("echo fake-plain");
    for masked in ["•••", "echo •••"] {
        let sent = input("PreToolUse", Some("Bash"), Some(masked), None);
        let line = refused(hook_edit_with(
            &rig.deps(),
            &rig.target(),
            &sent,
            Some(&plain),
        ));
        assert!(line.contains(TEXT_MASK_SENT), "{line}");
        let line = refused(hook_edit_with(&rig.deps(), &rig.target(), &sent, None));
        assert!(line.contains(TEXT_MASK_SENT), "{line}");
    }
    let add = input("PreToolUse", Some("Bash"), None, None);
    refused(hook_edit_with(&rig.deps(), &rig.target(), &add, None));
    for (event, matcher) in [
        ("Stop", None),
        ("PreToolUse", Some("Edit")),
        ("PreToolUse", None),
    ] {
        let moved = input(event, matcher, Some("echo fake-plain"), None);
        let line = refused(hook_edit_with(
            &rig.deps(),
            &rig.target(),
            &moved,
            Some(&plain),
        ));
        assert!(line.contains(FIXED), "{event} {matcher:?}: {line}");
    }
    assert!(rig.read().contains("echo fake-plain"));
}

const PRUNED: &str = r#"{
  "model": "fake-model",
  "hooks": {
    "PreToolUse": [
      { "matcher": "Bash", "hooks": [ { "type": "command", "command": "echo fake-a" }, { "type": "command", "command": "echo fake-b" } ] },
      { "matcher": "Edit", "hooks": [ { "type": "command", "command": "echo fake-c" } ] }
    ],
    "Stop": [ { "hooks": [ { "type": "command", "command": "echo fake-d" } ] } ]
  }
}
"#;

fn remove(rig: &Rig, command: &str) {
    let preview = held(hook_remove_with(&rig.deps(), &rig.id(command)));
    assert_eq!(saved(rig, &preview)["kind"], "saved");
}

#[test]
fn removing_prunes_empty_groups() {
    let rig = Rig::new();
    rig.write(PRUNED);
    remove(&rig, "echo fake-a");
    let v = rig.value();
    assert_eq!(
        v["hooks"]["PreToolUse"][0],
        json!({ "matcher": "Bash", "hooks": [cmd("echo fake-b")] })
    );
    remove(&rig, "echo fake-b");
    let v = rig.value();
    assert_eq!(
        v["hooks"]["PreToolUse"],
        json!([{ "matcher": "Edit", "hooks": [cmd("echo fake-c")] }])
    );
    remove(&rig, "echo fake-c");
    let v = rig.value();
    assert!(v["hooks"].get("PreToolUse").is_none(), "{v}");
    assert_eq!(
        v["hooks"]["Stop"],
        json!([{ "hooks": [cmd("echo fake-d")] }])
    );
    remove(&rig, "echo fake-d");
    let v = rig.value();
    assert!(v.get("hooks").is_none(), "{v}");
    assert_eq!(v["model"], "fake-model");
    assert_eq!(rig.asked_code(), 0);
}

const OFF: &str = r#"{
  "hooks": {
    "PreToolUse": [
      { "matcher": "Bash", "hooks": [ { "type": "command", "command": "echo fake-a", "timeout": 5 }, { "type": "command", "command": "echo fake-x" } ] },
      { "matcher": "Write", "hooks": [ { "type": "command", "command": "echo fake-z" } ] },
      { "matcher": "Edit", "hooks": [ { "type": "command", "command": "echo fake-y" } ] }
    ]
  }
}
"#;

fn rows(rig: &Rig) -> Vec<peroun_lib::config::off::OffRecord> {
    rig.state.off.rows(Level::Project, Some(&rig.k))
}

fn turn_off(rig: &Rig, command: &str) -> String {
    let hook = rig.hook(command);
    let item = rig.item();
    let preview = held(hook_set_on_with(
        &rig.deps(),
        &format!("{item}/{}", hook.key),
        false,
    ));
    assert_eq!(saved(rig, &preview)["kind"], "saved");
    format!("{item}/off-{}", hook.key)
}

#[test]
fn turning_off_removes_and_records() {
    let rig = Rig::new();
    rig.write(OFF);
    let a = rig.hook("echo fake-a");
    let preview = held(hook_set_on_with(&rig.deps(), &rig.id("echo fake-a"), false));
    assert!(rows(&rig).is_empty());
    assert_eq!(rig.read(), OFF);
    assert_eq!(saved(&rig, &preview)["kind"], "saved");
    assert!(!rig.read().contains("echo fake-a"));
    let kept = rows(&rig);
    assert_eq!(kept.len(), 1);
    let r = &kept[0];
    assert_eq!(
        (r.key.as_str(), r.event.as_str()),
        (a.key.as_str(), "PreToolUse")
    );
    assert_eq!(r.matcher.as_deref(), Some("Bash"));
    assert_eq!(
        r.json,
        json!({ "type": "command", "command": "echo fake-a", "timeout": 5 })
    );
    assert!(matches!(r.level, Level::Project));
    assert_eq!(r.folder.as_deref(), Some(rig.k.as_path()));

    let unsaved = held(hook_set_on_with(&rig.deps(), &rig.id("echo fake-x"), false));
    assert!(!unsaved.is_empty());
    assert_eq!(rows(&rig).len(), 1);
    let conflict = held(hook_set_on_with(&rig.deps(), &rig.id("echo fake-x"), false));
    let changed = format!("{}\n", rig.read());
    rig.write(&changed);
    assert_eq!(saved(&rig, &conflict)["kind"], "conflict");
    assert_eq!(rows(&rig).len(), 1);
    assert_eq!(rig.read(), changed);
}

#[test]
fn turning_on_restores_after_confirmation() {
    let rig = Rig::new();
    rig.write(OFF);
    let off_a = turn_off(&rig, "echo fake-a");
    let before = rig.read();
    rig.consent.refuse_code.store(true, Ordering::SeqCst);
    let preview = held(hook_set_on_with(&rig.deps(), &off_a, true));
    assert_eq!(saved(&rig, &preview)["kind"], "cancelled");
    let asked = rig.consent.code.lock().unwrap().last().cloned().unwrap();
    assert!(
        asked.iter().any(|c| c.text.contains("echo fake-a")),
        "{asked:?}"
    );
    assert_eq!(rig.read(), before);
    assert_eq!(rows(&rig).len(), 1);

    rig.consent.refuse_code.store(false, Ordering::SeqCst);
    let preview = held(hook_set_on_with(&rig.deps(), &off_a, true));
    assert_eq!(saved(&rig, &preview)["kind"], "saved");
    let a = json!({ "type": "command", "command": "echo fake-a", "timeout": 5 });
    let v = rig.value();
    assert_eq!(
        v["hooks"]["PreToolUse"][0],
        json!({ "matcher": "Bash", "hooks": [cmd("echo fake-x"), a] })
    );
    assert!(rows(&rig).is_empty());

    let off_z = turn_off(&rig, "echo fake-z");
    assert_eq!(
        rig.value()["hooks"]["PreToolUse"].as_array().unwrap().len(),
        2
    );
    let preview = held(hook_set_on_with(&rig.deps(), &off_z, true));
    assert_eq!(saved(&rig, &preview)["kind"], "saved");
    let groups = rig.value()["hooks"]["PreToolUse"].clone();
    assert_eq!(groups.as_array().unwrap().len(), 3);
    assert_eq!(groups[1]["matcher"], "Edit");
    assert_eq!(
        groups[2],
        json!({ "matcher": "Write", "hooks": [cmd("echo fake-z")] })
    );
    assert!(rows(&rig).is_empty());
}

fn record(key: &str, folder: &Path) -> peroun_lib::config::off::OffRecord {
    peroun_lib::config::off::OffRecord {
        key: key.to_string(),
        level: Level::Project,
        folder: Some(folder.to_path_buf()),
        event: "PreToolUse".to_string(),
        matcher: Some("Bash".to_string()),
        json: cmd("echo fake-off"),
        off_ms: NOW,
    }
}

fn corrupt(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with("agent-config.json.corrupt-"))
        .collect();
    names.sort();
    names
}

#[test]
fn records_are_capped_and_set_aside() {
    let rig = Rig::new();
    let dir = rig.root.join("records");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("agent-config.json");
    let records = OffRecords::open(path.clone());
    assert_eq!(records.status(), None);
    records.add(record("0000000000000000", &rig.k)).unwrap();
    let mut file: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let one = file["offHooks"][0].clone();
    let many: Vec<Value> = (0..n(MAX_OFF_HOOKS) - 1)
        .map(|i| {
            let mut r = one.clone();
            r["key"] = json!(format!("{i:016x}"));
            r
        })
        .collect();
    file["offHooks"] = json!(many);
    fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
    let records = OffRecords::open(path.clone());
    assert_eq!(records.status(), None);
    assert_eq!(
        records.rows(Level::Project, Some(&rig.k)).len(),
        n(MAX_OFF_HOOKS) - 1
    );
    records.add(record("ffffffffffffff00", &rig.k)).unwrap();
    let err = records.add(record("ffffffffffffff01", &rig.k)).unwrap_err();
    assert_eq!(err, TOO_MANY);
    assert_eq!(
        records.rows(Level::Project, Some(&rig.k)).len(),
        n(MAX_OFF_HOOKS)
    );

    let dir = rig.root.join("broken");
    fs::create_dir_all(&dir).unwrap();
    for ms in ["100", "200", "300"] {
        fs::write(
            dir.join(format!("agent-config.json.corrupt-{ms}")),
            b"fake old",
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let path = dir.join("agent-config.json");
    fs::write(&path, b"{ not json").unwrap();
    let records = OffRecords::open(path.clone());
    let line = records.status().expect("a set-aside line");
    assert!(line.starts_with(SET_ASIDE), "{line}");
    assert!(line.contains("agent-config.json.corrupt-"), "{line}");
    assert!(records.rows(Level::Project, Some(&rig.k)).is_empty());
    assert!(!path.exists());
    let names = corrupt(&dir);
    assert_eq!(names.len(), 3, "{names:?}");
    assert!(
        !names.contains(&"agent-config.json.corrupt-100".to_string()),
        "{names:?}"
    );
    assert!(
        names.contains(&"agent-config.json.corrupt-300".to_string()),
        "{names:?}"
    );

    let empty = r#"{"version":1,"offHooks":[]}"#;
    for (size, broken) in [
        (n(MAX_PEROUN_CONFIG_BYTES), false),
        (n(MAX_PEROUN_CONFIG_BYTES) + 1, true),
    ] {
        let dir = rig.root.join(format!("size-{size}"));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agent-config.json");
        let text = format!("{empty}{}", " ".repeat(size - empty.len()));
        assert_eq!(text.len(), size);
        fs::write(&path, text).unwrap();
        let records = OffRecords::open(path);
        assert_eq!(records.status().is_some(), broken, "{size} B");
        assert_eq!(corrupt(&dir).len(), usize::from(broken), "{size} B");
    }
}

fn edit(v: Value) -> SettingsEdit {
    serde_json::from_value(v).unwrap()
}

#[test]
fn all_hooks_switch() {
    let rig = Rig::new();
    rig.write("{\n  \"model\": \"fake-model\"\n}\n");
    let off = [edit(
        json!({ "op": "set", "path": ["disableAllHooks"], "value": true }),
    )];
    let base = hash_hex(rig.read().as_bytes());
    let preview = held(preview_with(&rig.deps(), &rig.target(), &off, Some(&base)));
    assert_eq!(saved(&rig, &preview)["kind"], "saved");
    assert_eq!(rig.value()["disableAllHooks"], true);
    assert_eq!(rig.value()["model"], "fake-model");
    assert_eq!(rig.asked_code(), 0);

    let on = [edit(json!({ "op": "remove", "path": ["disableAllHooks"] }))];
    let base = hash_hex(rig.read().as_bytes());
    let preview = held(preview_with(&rig.deps(), &rig.target(), &on, Some(&base)));
    assert_eq!(saved(&rig, &preview)["kind"], "saved");
    assert!(
        rig.value().get("disableAllHooks").is_none(),
        "{}",
        rig.read()
    );
    assert_eq!(rig.value()["model"], "fake-model");
    assert_eq!(rig.asked_code(), 1);
}

fn adds(rig: &Rig, hook: &HookInput) -> Result<Preview, String> {
    hook_edit_with(&rig.deps(), &rig.target(), hook, None)
}

#[test]
fn hook_limits_hold_at_n_and_n_plus_one() {
    let rig = Rig::new();
    rig.write("{}\n");
    let matcher = "m".repeat(n(MAX_MATCHER_CHARS));
    held(adds(
        &rig,
        &input("PreToolUse", Some(&matcher), Some("echo fake"), None),
    ));
    let longer = format!("{matcher}m");
    refused(adds(
        &rig,
        &input("PreToolUse", Some(&longer), Some("echo fake"), None),
    ));

    let command = "c".repeat(n(MAX_COMMAND_CHARS));
    held(adds(&rig, &input("Stop", None, Some(&command), None)));
    let longer = format!("{command}c");
    refused(adds(&rig, &input("Stop", None, Some(&longer), None)));
    refused(adds(&rig, &input("Stop", None, Some(""), None)));
    refused(adds(
        &rig,
        &input("Stop", None, Some("echo fake\0more"), None),
    ));

    let top = n64(MAX_HOOK_TIMEOUT_S);
    held(adds(
        &rig,
        &input("Stop", None, Some("echo fake"), Some(top)),
    ));
    held(adds(&rig, &input("Stop", None, Some("echo fake"), Some(1))));
    refused(adds(
        &rig,
        &input("Stop", None, Some("echo fake"), Some(top + 1)),
    ));
    refused(adds(&rig, &input("Stop", None, Some("echo fake"), Some(0))));

    refused(adds(
        &rig,
        &input("Stop", Some("fake"), Some("echo fake"), None),
    ));
    refused(adds(
        &rig,
        &input("FakeEvent", None, Some("echo fake"), None),
    ));
    assert_eq!(rig.read(), "{}\n");
}
