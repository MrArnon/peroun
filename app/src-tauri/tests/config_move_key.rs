mod config_common;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use config_common::*;
use peroun_config::Edit;
use peroun_config::applies::Category;
use peroun_config::document::apply;
use peroun_config::limits::MAX_ENV_VALUE_CHARS;
use peroun_lib::config::move_key::move_key_with;
use peroun_lib::config::previews::{Held, Then};
use peroun_lib::config::types::{
    ConfigDeps, ConfigTarget, KeyStore, MAX_CONFIRM_CHARS, MAX_PROFILE_NAME_CHARS, ProfileKeys,
    TEXT_KEY_IN_BOTH, TEXT_KEY_NOT_STORED, TEXT_KEY_PROFILE_LEFT, TEXT_KEY_WARNING, Written,
};
use peroun_lib::config::{files, write};
use peroun_lib::{LiveSession, Profile, ProfileKind, ProfileStore};
use peroun_secrets::{MemoryStore, SecretStore};
use serde_json::{Value, json};

const KEY: &str = "FAKE_KEY_moved-0000-not-real";
const OTHER: &str = "FAKE_KEY_other-0000-not-real";
const API: &str = "ANTHROPIC_API_KEY";
const PROFILE: &str = "Fake moved key";
const NOT_MOVABLE: &str = "Only the agent's key can be moved to a profile";
const NO_VALUE: &str = "This entry has no value to move";
const CHILD: &str = "PEROUN_FAKE_MOVE_KEY_CHILD";

fn p(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

fn quoted(v: &str) -> String {
    format!("\"{v}\"")
}

// A user settings file; each env value is raw JSON.
fn settings(env: &[(&str, &str)]) -> String {
    let members: Vec<String> = env
        .iter()
        .map(|(name, value)| format!("    \"{name}\": {value}"))
        .collect();
    format!(
        "{{\n  \"model\": \"fake-model\",\n  \"env\": {{\n{}\n  }}\n}}\n",
        members.join(",\n")
    )
}

fn with_key(name: &str) -> String {
    settings(&[(name, &quoted(KEY)), ("FAKE_FLAG", "\"1\"")])
}

fn without_key(text: &str, name: &str) -> String {
    apply(text, &[Edit::Remove(p(&["env", name]))]).unwrap()
}

// The line a template gives with its one placeholder filled.
fn filled(template: &str, value: &str) -> String {
    match (template.find('{'), template.find('}')) {
        (Some(open), Some(close)) if open < close => {
            format!("{}{value}{}", &template[..open], &template[close + 1..])
        }
        _ => panic!("no placeholder in {template:?}"),
    }
}

fn session(cwd: &Path) -> LiveSession {
    LiveSession {
        key: "fake-session".to_string(),
        cwd: s(cwd),
        resume_id: None,
        agent_session_id: Some("fake-agent-session".to_string()),
        profile_id: None,
        permission_mode: None,
        state: "ready".to_string(),
        agent_id: None,
        model: None,
    }
}

struct Rig {
    w: World,
    profiles: ProfileStore,
    written: Mutex<Vec<Vec<Category>>>,
    live: Vec<LiveSession>,
}

impl Rig {
    fn new() -> Rig {
        Rig::over(Box::new(MemoryStore::new()))
    }

    fn over(secrets: Box<dyn SecretStore + Send + Sync>) -> Rig {
        let w = World::new();
        let file = w.base.join("data").join("profiles.json");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let profiles = ProfileStore::new(&file, secrets);
        let live = vec![session(&w.project)];
        Rig {
            w,
            profiles,
            written: Mutex::new(Vec::new()),
            live,
        }
    }

    fn user(&self) -> PathBuf {
        self.w.settings_of("user")
    }

    fn keys(&self) -> ProfileKeys<'_> {
        ProfileKeys {
            profiles: &self.profiles,
        }
    }

    fn run<R>(&self, keys: &dyn KeyStore, f: impl FnOnce(&ConfigDeps<'_>) -> R) -> R {
        let announce = |w: &Written| self.written.lock().unwrap().push(w.categories.clone());
        let deps = ConfigDeps {
            env: &self.w.env,
            known: &self.w.known,
            state: &self.w.state,
            viewer: &self.w.viewer,
            consent: &self.w.consent,
            live: &self.live,
            announce: &announce,
            now_ms: self.w.now.load(Ordering::SeqCst),
            keys,
        };
        f(&deps)
    }

    fn move_raw(&self, keys: &dyn KeyStore, name: &str, profile: &str) -> Result<Value, String> {
        let item = self.w.user_settings_id();
        self.run(keys, |d| move_key_with(d, &item, name, profile))
            .map(|preview| serde_json::to_value(preview).unwrap())
    }

    fn offer(&self, keys: &dyn KeyStore, name: &str) -> String {
        match self.move_raw(keys, name, PROFILE) {
            Ok(preview) => held_id(&preview),
            Err(e) => panic!("move refused: {e}"),
        }
    }

    fn save_raw(&self, keys: &dyn KeyStore, preview_id: &str) -> Result<Value, String> {
        self.run(keys, |d| write::save_with(d, preview_id))
            .map(|saved| serde_json::to_value(saved).unwrap())
    }

    fn held(&self, preview_id: &str) -> Held {
        let now = self.w.now.load(Ordering::SeqCst);
        self.w.state.previews.take(preview_id, now).expect("held")
    }

    fn listed(&self) -> Vec<Value> {
        let all = self.profiles.list().unwrap();
        all.iter()
            .map(|p| serde_json::to_value(p).unwrap())
            .collect()
    }

    fn stored(&self, profile_id: &str) -> Option<String> {
        self.keys().read_key(profile_id).unwrap()
    }

    // The store's list without the default profile it always starts with.
    fn added(&self) -> Vec<Profile> {
        let all = self.profiles.list().unwrap();
        all.into_iter()
            .filter(|p| !matches!(p.kind, ProfileKind::Inherit))
            .collect()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Pass,
    SaveFails,
    ReadsOther,
    ChangesFile,
}

// A key store over the rig's profiles that records each call and the file's bytes at the save.
struct Recorder<'a> {
    inner: ProfileKeys<'a>,
    mode: Mode,
    file: PathBuf,
    calls: Mutex<Vec<String>>,
    saved: Mutex<Vec<Profile>>,
    seen: Mutex<Option<Vec<u8>>>,
}

impl<'a> Recorder<'a> {
    fn new(r: &'a Rig, mode: Mode) -> Recorder<'a> {
        Recorder {
            inner: r.keys(),
            mode,
            file: r.user(),
            calls: Mutex::new(Vec::new()),
            saved: Mutex::new(Vec::new()),
            seen: Mutex::new(None),
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn profile(&self) -> Profile {
        let saved = self.saved.lock().unwrap();
        assert_eq!(saved.len(), 1, "profiles saved: {}", saved.len());
        saved[0].clone()
    }

    fn seen(&self) -> Vec<u8> {
        self.seen
            .lock()
            .unwrap()
            .clone()
            .expect("save_key was called")
    }

    fn note(&self, call: &str, id: &str) {
        self.calls.lock().unwrap().push(format!("{call} {id}"));
    }
}

impl KeyStore for Recorder<'_> {
    fn save_key(&self, profile: Profile, secret: &str) -> Result<(), String> {
        self.note("save_key", &profile.id);
        self.saved.lock().unwrap().push(profile.clone());
        *self.seen.lock().unwrap() = fs::read(&self.file).ok();
        match self.mode {
            Mode::SaveFails => Err("Fake keychain refused".to_string()),
            Mode::ChangesFile => {
                let answer = self.inner.save_key(profile, secret);
                let text = read(&self.file).replace("fake-model", "fake-changed");
                put(&self.file, &text);
                answer
            }
            Mode::Pass | Mode::ReadsOther => self.inner.save_key(profile, secret),
        }
    }

    fn read_key(&self, profile_id: &str) -> Result<Option<String>, String> {
        self.note("read_key", profile_id);
        match self.mode {
            Mode::ReadsOther => Ok(Some(OTHER.to_string())),
            _ => self.inner.read_key(profile_id),
        }
    }

    fn forget(&self, profile_id: &str) -> Result<(), String> {
        self.note("forget", profile_id);
        match self.mode {
            Mode::SaveFails => Ok(()),
            _ => self.inner.forget(profile_id),
        }
    }
}

// A secret store whose steps can be made to fail, shared with the test that flips them.
#[derive(Default)]
struct Flaky {
    map: Mutex<HashMap<String, String>>,
    fail_set: AtomicBool,
    fail_delete: AtomicBool,
    other_get: AtomicBool,
}

struct Shared(Arc<Flaky>);

impl SecretStore for Shared {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        if self.0.other_get.load(Ordering::SeqCst) {
            return Ok(Some(OTHER.to_string()));
        }
        Ok(self.0.map.lock().unwrap().get(id).cloned())
    }

    fn set(&self, id: &str, secret: &str) -> Result<(), String> {
        if self.0.fail_set.load(Ordering::SeqCst) {
            return Err("Fake keychain is locked".to_string());
        }
        let mut map = self.0.map.lock().unwrap();
        map.insert(id.to_string(), secret.to_string());
        Ok(())
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        if self.0.fail_delete.load(Ordering::SeqCst) {
            return Err("Fake keychain is locked".to_string());
        }
        self.0.map.lock().unwrap().remove(id);
        Ok(())
    }
}

fn moved_profile(held: Held) -> Profile {
    match held.then {
        Some(Then::MoveKey { profile, .. }) => profile,
        other => panic!("not a key move: {other:?}"),
    }
}

fn is_key_id(id: &str) -> bool {
    id.strip_prefix("key-").is_some_and(|hex| {
        hex.len() == 12
            && hex
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    })
}

fn diff_ops(preview: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for hunk in preview["diff"]["hunks"].as_array().unwrap() {
        for line in hunk["lines"].as_array().unwrap() {
            let op = line["op"].as_str().unwrap().to_string();
            out.push((op, line["text"].as_str().unwrap_or("").to_string()));
        }
    }
    out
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

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn is_preview(got: &Result<Value, String>) -> bool {
    got.as_ref().is_ok_and(|p| p["previewId"].is_string())
}

#[test]
fn move_offered_for_the_two_names_only() {
    for name in [API, "ANTHROPIC_AUTH_TOKEN"] {
        let r = Rig::new();
        put(&r.user(), &with_key(name));
        let got = r.move_raw(&r.keys(), name, PROFILE);
        assert!(is_preview(&got), "{name}: {got:?}");
    }

    let r = Rig::new();
    put(&r.user(), &with_key("GITHUB_TOKEN"));
    let got = r.move_raw(&r.keys(), "GITHUB_TOKEN", PROFILE);
    assert_refused_with(&got, NOT_MOVABLE);

    let r = Rig::new();
    put(&r.user(), &with_key("anthropic_api_key"));
    let lower = r.move_raw(&r.keys(), "anthropic_api_key", PROFILE);
    #[cfg(not(windows))]
    assert_refused_with(&lower, NOT_MOVABLE);
    #[cfg(windows)]
    assert!(is_preview(&lower), "{lower:?}");
}

#[test]
fn preview_removes_the_entry_and_warns() {
    let r = Rig::new();
    let text = with_key(API);
    put(&r.user(), &text);
    let preview = r.move_raw(&r.keys(), API, PROFILE).unwrap();
    let ops = diff_ops(&preview);
    let removed: Vec<_> = ops.iter().filter(|(op, _)| op == "-").collect();
    assert_eq!(removed.len(), 1, "{ops:?}");
    assert!(removed[0].1.contains(API), "{ops:?}");
    assert!(!ops.iter().any(|(op, _)| op == "+"), "{ops:?}");
    assert_eq!(
        preview["warnings"],
        json!([filled(TEXT_KEY_WARNING, PROFILE)])
    );

    let held = r.held(&held_id(&preview));
    let want = without_key(&text, API);
    assert_eq!(held.bytes.as_deref(), Some(want.as_bytes()));
    assert!(want.contains("    \"FAKE_FLAG\": \"1\"\n"), "{want}");
    assert!(want.contains("  \"model\": \"fake-model\",\n"), "{want}");

    let r = Rig::new();
    put(
        &r.user(),
        &settings(&[("ANTHROPIC_AUTH_TOKEN", &quoted(KEY))]),
    );
    let preview = r
        .move_raw(&r.keys(), "ANTHROPIC_AUTH_TOKEN", PROFILE)
        .unwrap();
    assert_eq!(
        preview["warnings"],
        json!([filled(TEXT_KEY_WARNING, PROFILE)])
    );
    let bytes = r.held(&held_id(&preview)).bytes.expect("a replace");
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(value, json!({ "model": "fake-model" }));
}

fn hidden(text: &str) -> String {
    text.replace(KEY, "<the made-up value>")
}

#[test]
fn the_value_never_leaves_the_core() {
    if std::env::var_os(CHILD).is_none() {
        let name = "the_value_never_leaves_the_core";
        let out = Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{}", hidden(&text));
        assert!(text.contains("1 passed"), "{}", hidden(&text));
        assert!(!text.contains(KEY), "a log line holds the value");
        return;
    }
    let mut shown: Vec<String> = Vec::new();
    let show = |got: &Result<Value, String>| match got {
        Ok(v) => serde_json::to_string(v).unwrap(),
        Err(e) => e.clone(),
    };

    let r = Rig::new();
    put(&r.user(), &with_key(API));
    let preview = r.move_raw(&r.keys(), API, PROFILE);
    shown.push(show(&preview));
    let held = r.held(&held_id(preview.as_ref().unwrap()));
    shown.push(format!("{held:?}"));
    let id =
        r.w.state
            .previews
            .hold(held, r.w.now.load(Ordering::SeqCst));
    let saved = r.save_raw(&r.keys(), &id);
    assert_eq!(
        saved.as_ref().map(|v| v["kind"].clone()),
        Ok(json!("saved"))
    );
    shown.push(show(&saved));
    shown.push(format!("{:?}", r.profiles.list()));

    for mode in [Mode::SaveFails, Mode::ReadsOther, Mode::ChangesFile] {
        let r = Rig::new();
        put(&r.user(), &with_key(API));
        let keys = Recorder::new(&r, mode);
        let id = r.offer(&keys, API);
        let got = r.save_raw(&keys, &id);
        assert!(got.is_err(), "{}", hidden(&show(&got)));
        shown.push(show(&got));
        shown.push(format!("{:?}", keys.profile()));
    }

    let r = Rig::new();
    put(&r.user(), &with_key("GITHUB_TOKEN"));
    shown.push(show(&r.move_raw(&r.keys(), "GITHUB_TOKEN", PROFILE)));
    put(&r.user(), &with_key(API));
    shown.push(show(&r.move_raw(&r.keys(), API, "Fake\u{7}name")));

    for line in &shown {
        assert!(!line.contains(KEY), "{}", hidden(line));
    }
}

#[test]
fn keychain_first_then_the_file() {
    let r = Rig::new();
    let text = with_key(API);
    put(&r.user(), &text);
    let keys = Recorder::new(&r, Mode::Pass);
    let id = r.offer(&keys, API);
    assert!(keys.calls().is_empty(), "{:?}", keys.calls());

    let saved = r.save_raw(&keys, &id).unwrap();
    assert_eq!(saved["kind"], "saved", "{saved}");
    let profile = keys.profile();
    assert!(is_key_id(&profile.id), "{}", profile.id);
    assert_eq!(
        keys.calls(),
        [
            format!("save_key {}", profile.id),
            format!("read_key {}", profile.id)
        ]
    );
    assert_eq!(
        keys.seen(),
        text.as_bytes(),
        "stored after the file changed"
    );
    assert_eq!(read(&r.user()), without_key(&text, API));

    let listed = r.profiles.list().unwrap();
    let found = listed.iter().find(|p| p.id == profile.id).expect("listed");
    assert!(found.has_secret);
    assert_eq!(found.name, PROFILE);
    assert!(matches!(found.kind, ProfileKind::AnthropicApiKey));
    assert!(found.models.is_none());
    assert!(found.default_model.is_none());
    assert_eq!(r.stored(&profile.id).as_deref(), Some(KEY));
}

#[test]
fn keychain_failure_writes_nothing() {
    for mode in [Mode::SaveFails, Mode::ReadsOther] {
        let r = Rig::new();
        let text = with_key(API);
        put(&r.user(), &text);
        let keys = Recorder::new(&r, mode);
        let id = r.offer(&keys, API);
        let got = r.save_raw(&keys, &id);
        assert_eq!(got, Err(TEXT_KEY_NOT_STORED.to_string()));
        assert_eq!(fs::read(r.user()).unwrap(), text.as_bytes());
        assert!(r.w.backups_of(&r.user()).is_empty());
        let profile = keys.profile();
        let forgets: Vec<String> = keys
            .calls()
            .into_iter()
            .filter(|c| c.starts_with("forget "))
            .collect();
        assert_eq!(forgets, [format!("forget {}", profile.id)]);
        assert!(r.added().is_empty());
        assert!(r.written.lock().unwrap().is_empty());
    }
}

fn existing() -> Profile {
    Profile {
        id: "k1".to_string(),
        name: "Fake existing".to_string(),
        kind: ProfileKind::AnthropicApiKey,
        models: None,
        default_model: None,
        has_secret: false,
    }
}

#[test]
fn keychain_failure_leaves_no_profile() {
    type Flip = fn(&Flaky);
    let cases: [(Flip, Option<&str>); 3] = [
        (|f| f.fail_set.store(true, Ordering::SeqCst), None),
        (|f| f.other_get.store(true, Ordering::SeqCst), None),
        (
            |f| {
                f.fail_set.store(true, Ordering::SeqCst);
                f.fail_delete.store(true, Ordering::SeqCst);
            },
            Some(TEXT_KEY_PROFILE_LEFT),
        ),
    ];
    for (n, (flip, left)) in cases.into_iter().enumerate() {
        let flaky = Arc::new(Flaky::default());
        let r = Rig::over(Box::new(Shared(flaky.clone())));
        r.profiles
            .save(existing(), Some("FAKE_KEY_existing-not-real".to_string()))
            .unwrap();
        let before = r.listed();
        let text = with_key(API);
        put(&r.user(), &text);
        let id = r.offer(&r.keys(), API);
        flip(&flaky);

        let got = r.save_raw(&r.keys(), &id);
        match left {
            None => {
                assert_eq!(got, Err(TEXT_KEY_NOT_STORED.to_string()), "case {n}");
                flaky.other_get.store(false, Ordering::SeqCst);
                assert_eq!(r.listed(), before, "case {n}");
            }
            Some(line) => assert_eq!(got, Err(filled(line, PROFILE)), "case {n}"),
        }
        assert_eq!(fs::read(r.user()).unwrap(), text.as_bytes(), "case {n}");
        assert!(r.w.backups_of(&r.user()).is_empty(), "case {n}");
    }
}

fn kept_in_both(r: &Rig, keys: &Recorder<'_>, got: Result<Value, String>) {
    assert_eq!(got, Err(filled(TEXT_KEY_IN_BOTH, PROFILE)));
    assert!(read(&r.user()).contains(KEY), "the file lost the key");
    let profile = keys.profile();
    assert_eq!(r.stored(&profile.id).as_deref(), Some(KEY));
    let listed = r.profiles.list().unwrap();
    assert!(listed.iter().any(|p| p.id == profile.id && p.has_secret));
}

#[test]
fn file_failure_keeps_both() {
    let r = Rig::new();
    let text = with_key(API);
    put(&r.user(), &text);
    let keys = Recorder::new(&r, Mode::Pass);
    let id = r.offer(&keys, API);
    let changed = text.replace("fake-model", "fake-edited");
    put(&r.user(), &changed);
    assert_eq!(r.save_raw(&keys, &id), Ok(json!({ "kind": "conflict" })));
    assert!(keys.calls().is_empty(), "{:?}", keys.calls());
    assert_eq!(read(&r.user()), changed);
    assert!(r.added().is_empty());

    let r = Rig::new();
    put(&r.user(), &text);
    let keys = Recorder::new(&r, Mode::ChangesFile);
    let id = r.offer(&keys, API);
    let got = r.save_raw(&keys, &id);
    kept_in_both(&r, &keys, got);
    assert_eq!(read(&r.user()), text.replace("fake-model", "fake-changed"));

    #[cfg(unix)]
    read_only_folders_keep_both();
}

// The write fails in a read-only settings folder, the backup in a read-only backups folder.
#[cfg(unix)]
fn read_only_folders_keep_both() {
    let text = with_key(API);

    let r = Rig::new();
    put(&r.user(), &text);
    let keys = Recorder::new(&r, Mode::Pass);
    let id = r.offer(&keys, API);
    set_mode(&r.w.config, 0o555);
    let got = r.save_raw(&keys, &id);
    set_mode(&r.w.config, 0o755);
    kept_in_both(&r, &keys, got);
    assert_eq!(read(&r.user()), text);

    let r = Rig::new();
    put(&r.user(), &text);
    let backups = r.w.state.backups.dir().to_path_buf();
    fs::create_dir_all(&backups).unwrap();
    let keys = Recorder::new(&r, Mode::Pass);
    let id = r.offer(&keys, API);
    set_mode(&backups, 0o555);
    let got = r.save_raw(&keys, &id);
    set_mode(&backups, 0o755);
    kept_in_both(&r, &keys, got);
    assert_eq!(read(&r.user()), text);
}

fn direct_profile() -> Profile {
    Profile {
        id: "key-0123456789ab".to_string(),
        name: PROFILE.to_string(),
        kind: ProfileKind::AnthropicApiKey,
        models: None,
        default_model: None,
        has_secret: false,
    }
}

// A key move held through the write rule's own entry point, with one more edit.
fn direct(r: &Rig, keys: &dyn KeyStore, extra: Edit) -> String {
    let target: ConfigTarget = serde_json::from_value(r.w.target("user")).unwrap();
    let edits = [Edit::Remove(p(&["env", API])), extra];
    let then = Then::MoveKey {
        name: API.to_string(),
        profile: direct_profile(),
    };
    let base = hash_of(&r.user());
    let preview = r
        .run(keys, |d| {
            write::preview_then_with(d, &target, &edits, base.as_deref(), Some(then))
        })
        .unwrap_or_else(|e| panic!("preview refused: {e}"));
    held_id(&serde_json::to_value(preview).unwrap())
}

#[test]
fn cancelled_or_invalid_saves_touch_no_keychain() {
    let text = with_key(API);
    let too_long = format!("echo {}", "x".repeat(count(MAX_CONFIRM_CHARS) + 1));

    let r = Rig::new();
    put(&r.user(), &text);
    let keys = Recorder::new(&r, Mode::Pass);
    let hook = Edit::Set(p(&["hooks", "PreToolUse"]), hook_group(&too_long));
    let id = direct(&r, &keys, hook);
    let saved = r.save_raw(&keys, &id).unwrap();
    assert_eq!(saved["kind"], "invalid", "{saved}");
    assert!(keys.calls().is_empty(), "{:?}", keys.calls());
    assert_eq!(read(&r.user()), text);
    assert!(r.w.backups_of(&r.user()).is_empty());

    let r = Rig::new();
    put(&r.user(), &text);
    let keys = Recorder::new(&r, Mode::Pass);
    let hook = Edit::Set(p(&["hooks", "PreToolUse"]), hook_group("echo fake-hook"));
    let id = direct(&r, &keys, hook);
    r.w.consent.refuse_code.store(true, Ordering::SeqCst);
    let saved = r.save_raw(&keys, &id).unwrap();
    assert_eq!(saved, json!({ "kind": "cancelled" }));
    assert!(keys.calls().is_empty(), "{:?}", keys.calls());
    assert_eq!(read(&r.user()), text);
    assert!(r.added().is_empty());

    r.w.consent.refuse_code.store(false, Ordering::SeqCst);
    let saved = r.save_raw(&keys, &id).unwrap();
    assert_eq!(saved["kind"], "saved", "{saved}");
    let listed = r.added();
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0].id, direct_profile().id);
    let saves = keys
        .calls()
        .iter()
        .filter(|c| c.starts_with("save_key"))
        .count();
    assert_eq!(saves, 1);
    assert!(!read(&r.user()).contains(KEY));
}

#[test]
fn only_config_ids_move() {
    let r = Rig::new();
    let text = with_key(API);
    put(&r.user(), &text);
    let keys = Recorder::new(&r, Mode::Pass);
    let unknown = r
        .run(&keys, |d| files::delete_with(d, "cfg-999999"))
        .map(|p| serde_json::to_value(p).unwrap());
    let gone = refusal(&unknown).expect("an unknown id is refused");
    for id in ["plg-1", "imp-1", "oth-1"] {
        let got = r
            .run(&keys, |d| move_key_with(d, id, API, PROFILE))
            .map(|p| serde_json::to_value(p).unwrap());
        assert_refused_with(&got, &gone);
    }
    assert!(keys.calls().is_empty(), "{:?}", keys.calls());
    assert_eq!(read(&r.user()), text);
}

#[test]
fn gateway_profile_when_the_base_url_passes() {
    let cases = [
        ("https://gateway.invalid", true),
        ("http://gateway.invalid", false),
        ("https://fake-user@gateway.invalid", false),
        ("http://localhost:9", true),
    ];
    for (url, gateway) in cases {
        let r = Rig::new();
        let env = [("ANTHROPIC_BASE_URL", quoted(url)), (API, quoted(KEY))];
        let env: Vec<(&str, &str)> = env.iter().map(|(n, v)| (*n, v.as_str())).collect();
        put(&r.user(), &settings(&env));
        let id = r.offer(&r.keys(), API);
        let profile = moved_profile(r.held(&id));
        match gateway {
            true => assert!(
                matches!(&profile.kind, ProfileKind::Gateway { base_url } if base_url == url),
                "{url}: {:?}",
                profile.kind
            ),
            false => assert!(
                matches!(profile.kind, ProfileKind::AnthropicApiKey),
                "{url}: {:?}",
                profile.kind
            ),
        }
        assert!(is_key_id(&profile.id), "{}", profile.id);
        assert_eq!(profile.name, PROFILE);
        assert!(profile.models.is_none() && profile.default_model.is_none());
    }
}

#[test]
fn masked_or_missing_values_are_problems() {
    let max = count(MAX_ENV_VALUE_CHARS);
    let long = |n: usize| quoted(&format!("FAKE_KEY_{}", "x".repeat(n - 9)));
    let refused = [
        settings(&[("FAKE_FLAG", "\"1\"")]),
        settings(&[(API, "\"\"")]),
        settings(&[(API, "42")]),
        settings(&[(API, &long(max + 1))]),
    ];
    for text in refused {
        let r = Rig::new();
        put(&r.user(), &text);
        assert_refused_with(&r.move_raw(&r.keys(), API, PROFILE), NO_VALUE);
    }
    let r = Rig::new();
    put(&r.user(), &settings(&[(API, &long(max))]));
    let got = r.move_raw(&r.keys(), API, PROFILE);
    assert!(is_preview(&got), "{:?}", refusal(&got));
}

#[test]
fn profile_name_limits_hold() {
    let max = count(MAX_PROFILE_NAME_CHARS);
    let r = Rig::new();
    put(&r.user(), &with_key(API));
    for name in ["n".to_string(), "n".repeat(max)] {
        let got = r.move_raw(&r.keys(), API, &name);
        assert!(
            is_preview(&got),
            "{} chars: {:?}",
            name.len(),
            refusal(&got)
        );
    }
    for name in [
        String::new(),
        "n".repeat(max + 1),
        "Fake\u{7}name".to_string(),
    ] {
        assert_refused(&r.move_raw(&r.keys(), API, &name));
    }
}

#[test]
fn moves_reach_sessions_as_environment() {
    let r = Rig::new();
    put(&r.user(), &with_key(API));
    let posts = Mutex::new(Vec::new());
    let post = |key: &str, line: &str| posts.lock().unwrap().push(format!("{key}: {line}"));
    let poll = || {
        r.w.state
            .watch
            .poll_with(&r.w.env, &r.w.known, &r.live, &post)
    };
    poll();
    poll();

    let id = r.offer(&r.keys(), API);
    let saved = r.save_raw(&r.keys(), &id).unwrap();
    assert_eq!(saved["kind"], "saved", "{saved}");
    assert_eq!(
        *r.written.lock().unwrap(),
        vec![vec![Category::Environment]]
    );

    // Without the write's own baseline the poll would announce this change as made outside.
    for _ in 0..3 {
        poll();
    }
    let posted = posts.lock().unwrap().clone();
    assert!(posted.is_empty(), "{posted:?}");
}

fn backup_texts(r: &Rig) -> Vec<String> {
    let user = r.user();
    let mut texts: Vec<String> =
        r.w.backups_of(&user)
            .iter()
            .map(|b| {
                let id = b["id"].as_str().unwrap();
                String::from_utf8(r.w.state.backups.read(&user, id).unwrap()).unwrap()
            })
            .collect();
    texts.sort();
    texts
}

fn back_up(r: &Rig, texts: &[&str]) {
    for (n, text) in texts.iter().enumerate() {
        put(&r.user(), text);
        r.w.state
            .backups
            .before(&r.user(), START_MS + 1 + n as u64)
            .unwrap();
    }
}

#[test]
fn moved_key_leaves_no_backup_in_clear() {
    let clean = settings(&[("FAKE_FLAG", "\"0\"")]);
    let first = settings(&[(API, &quoted(KEY)), ("FAKE_FLAG", "\"1\"")]);
    let second = settings(&[(API, &quoted(KEY)), ("FAKE_FLAG", "\"2\"")]);
    let now = settings(&[(API, &quoted(KEY)), ("FAKE_FLAG", "\"3\"")]);

    let r = Rig::new();
    back_up(&r, &[&clean, &first, &second]);
    put(&r.user(), &now);
    r.w.advance(1_000);
    let id = r.offer(&r.keys(), API);
    let saved = r.save_raw(&r.keys(), &id).unwrap();
    assert_eq!(saved["kind"], "saved", "{saved}");
    assert_eq!(saved["warning"], Value::Null, "{saved}");

    let mut all = Vec::new();
    files_under(r.w.state.backups.dir(), &mut all);
    for file in &all {
        let bytes = fs::read(file).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains(KEY), "{} holds the key", file.display());
    }
    let mut want = vec![
        clean.clone(),
        without_key(&first, API),
        without_key(&second, API),
        without_key(&now, API),
    ];
    want.sort();
    assert_eq!(backup_texts(&r), want);

    #[cfg(unix)]
    an_unreadable_backup_keeps_the_key(&first, &second, &now);
}

#[cfg(unix)]
fn an_unreadable_backup_keeps_the_key(first: &str, second: &str, now: &str) {
    use peroun_lib::config::types::TEXT_KEY_BACKUPS_LEFT;

    let r = Rig::new();
    back_up(&r, &[first, second]);
    put(&r.user(), now);
    let mut all = Vec::new();
    files_under(r.w.state.backups.dir(), &mut all);
    let locked = all
        .into_iter()
        .find(|f| fs::read(f).is_ok_and(|b| b == first.as_bytes()))
        .expect("the first backup");
    set_mode(&locked, 0o000);
    r.w.advance(1_000);
    let id = r.offer(&r.keys(), API);
    let saved = r.save_raw(&r.keys(), &id);
    set_mode(&locked, 0o600);
    let saved = saved.unwrap();
    assert_eq!(saved["kind"], "saved", "{saved}");
    assert_eq!(saved["warning"], json!(filled(TEXT_KEY_BACKUPS_LEFT, "1")));
    assert_eq!(fs::read(&locked).unwrap(), first.as_bytes());
    let mut want = vec![
        first.to_string(),
        without_key(second, API),
        without_key(now, API),
    ];
    want.sort();
    assert_eq!(backup_texts(&r), want);
}
