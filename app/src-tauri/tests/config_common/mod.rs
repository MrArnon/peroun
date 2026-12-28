#![allow(dead_code)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use peroun_config::{ItemKind, Level, Roots};
use peroun_edit::text::hash_hex;
use peroun_lib::ResolvedPaths;
use peroun_lib::config::types::{
    CodeChange, ConfigDeps, ConfigEntry, ConfigState, Consent, NoKeys, Written,
};
use peroun_lib::config::{files, write};
use peroun_lib::editor::WriteEnds;
use peroun_lib::editor::save::editor_save_routed;
use peroun_lib::viewer::ViewKind;
use peroun_lib::viewer::access::{Granted, ViewerState};
use peroun_paths::{Env, Os};
use serde_json::{Value, json};

pub const MASK: &str = "•••";
pub const FAKE_JWT: &str =
    "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJmYWtlLXN1YmplY3QifQ.ZmFrZS1zaWduYXR1cmUtZmFrZQ";
pub const PREVIEW_TTL_MS: u64 = 600_000;
pub const NOT_SAVED: &str = "The file could not be saved";
pub const START_MS: u64 = 1_700_000_000_000;

#[derive(Default)]
pub struct Fake {
    pub refuse_code: AtomicBool,
    pub refuse_secret: AtomicBool,
    pub delay_ms: AtomicU64,
    codes: Mutex<Vec<Vec<CodeChange>>>,
    secrets: Mutex<Vec<Vec<String>>>,
    runs: Mutex<Vec<String>>,
}

impl Consent for Fake {
    fn confirm_code(&self, changes: &[CodeChange]) -> bool {
        self.codes.lock().unwrap().push(changes.to_vec());
        let delay = self.delay_ms.load(Ordering::SeqCst);
        if delay > 0 {
            thread::sleep(Duration::from_millis(delay));
        }
        !self.refuse_code.load(Ordering::SeqCst)
    }

    fn confirm_secret(&self, names: &[String]) -> bool {
        self.secrets.lock().unwrap().push(names.to_vec());
        !self.refuse_secret.load(Ordering::SeqCst)
    }

    fn confirm_run(&self, command: &str, _shell: &str) -> bool {
        self.runs.lock().unwrap().push(command.to_string());
        false
    }
}

impl Fake {
    pub fn codes(&self) -> Vec<Vec<CodeChange>> {
        self.codes.lock().unwrap().clone()
    }

    pub fn secrets(&self) -> Vec<Vec<String>> {
        self.secrets.lock().unwrap().clone()
    }

    pub fn asked_nothing(&self) -> bool {
        self.codes.lock().unwrap().is_empty()
            && self.secrets.lock().unwrap().is_empty()
            && self.runs.lock().unwrap().is_empty()
    }

    pub fn clear(&self) {
        self.codes.lock().unwrap().clear();
        self.secrets.lock().unwrap().clear();
    }
}

pub type Notice = Value;

pub struct World {
    _tmp: tempfile::TempDir,
    pub base: PathBuf,
    pub config: PathBuf,
    pub home: PathBuf,
    pub project: PathBuf,
    pub env: Env,
    pub known: Vec<PathBuf>,
    pub state: ConfigState,
    pub viewer: ViewerState,
    pub consent: Fake,
    pub notices: Mutex<Vec<Notice>>,
    pub now: AtomicU64,
}

fn this_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

impl World {
    pub fn new() -> World {
        World::with_backups(|w| w.join("data").join("config-backups"))
    }

    pub fn with_backups(backups: impl FnOnce(&Path) -> PathBuf) -> World {
        let tmp = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let config = base.join("config");
        let home = base.join("home");
        let project = home.join("work").join("alpha");
        for dir in [&config, &home, &project] {
            fs::create_dir_all(dir).unwrap();
        }
        let mut vars = HashMap::new();
        vars.insert("CLAUDE_CONFIG_DIR".to_string(), s(&config));
        let env = Env {
            os: this_os(),
            home: home.clone(),
            vars,
            path: vec![],
        };
        let records = base.join("data").join("agent-config.json");
        let state = ConfigState::new(backups(&base), records);
        World {
            _tmp: tmp,
            known: vec![project.clone()],
            base,
            config,
            home,
            project,
            env,
            state,
            viewer: ViewerState::default(),
            consent: Fake::default(),
            notices: Mutex::new(Vec::new()),
            now: AtomicU64::new(START_MS),
        }
    }

    pub fn run<R>(&self, f: impl FnOnce(&ConfigDeps<'_>) -> R) -> R {
        self.run_known(&self.known, f)
    }

    pub fn run_known<R>(&self, known: &[PathBuf], f: impl FnOnce(&ConfigDeps<'_>) -> R) -> R {
        let announce = |w: &Written| {
            let notice = json!({
                "level": serde_json::to_value(w.level).unwrap(),
                "kind": serde_json::to_value(w.kind).unwrap(),
                "folder": w.folder.as_deref().map(s),
            });
            self.notices.lock().unwrap().push(notice);
        };
        let deps = ConfigDeps {
            env: &self.env,
            known,
            state: &self.state,
            viewer: &self.viewer,
            consent: &self.consent,
            live: &[],
            announce: &announce,
            now_ms: self.now.load(Ordering::SeqCst),
            keys: &NoKeys,
        };
        f(&deps)
    }

    pub fn roots(&self) -> Roots {
        peroun_config::locations::roots(&self.env, None)
    }

    pub fn advance(&self, ms: u64) {
        self.now.fetch_add(ms, Ordering::SeqCst);
    }

    pub fn notices(&self) -> Vec<Notice> {
        self.notices.lock().unwrap().clone()
    }

    pub fn settings_of(&self, level: &str) -> PathBuf {
        match level {
            "user" => self.config.join("settings.json"),
            "project" => self.project.join(".claude").join("settings.json"),
            "local" => self.project.join(".claude").join("settings.local.json"),
            other => panic!("no settings file for {other}"),
        }
    }

    pub fn target(&self, level: &str) -> Value {
        let folder = match level {
            "user" => Value::Null,
            _ => json!(s(&self.project)),
        };
        json!({ "level": level, "folder": folder })
    }

    pub fn preview_raw(&self, level: &str, edits: Value) -> Result<Value, String> {
        let base = hash_of(&self.settings_of(level));
        self.preview_base(level, edits, base.as_deref())
    }

    pub fn preview_base(
        &self,
        level: &str,
        edits: Value,
        base: Option<&str>,
    ) -> Result<Value, String> {
        let target = serde_json::from_value(self.target(level)).unwrap();
        let edits: Vec<_> = serde_json::from_value(edits).unwrap();
        self.run(|deps| write::preview_with(deps, &target, &edits, base))
            .map(|p| serde_json::to_value(p).unwrap())
    }

    pub fn preview(&self, level: &str, edits: Value) -> String {
        let p = self
            .preview_raw(level, edits)
            .unwrap_or_else(|e| panic!("preview refused: {e}"));
        held_id(&p)
    }

    pub fn save_raw(&self, preview_id: &str) -> Result<Value, String> {
        self.run(|deps| write::save_with(deps, preview_id))
            .map(|saved| serde_json::to_value(saved).unwrap())
    }

    pub fn save(&self, preview_id: &str) -> Value {
        self.save_raw(preview_id)
            .unwrap_or_else(|e| panic!("save refused: {e}"))
    }

    pub fn apply(&self, level: &str, edits: Value) -> Value {
        let id = self.preview(level, edits);
        self.save(&id)
    }

    pub fn applied(&self, level: &str, edits: Value) {
        let saved = self.apply(level, edits);
        assert_eq!(saved["kind"], "saved", "{saved}");
    }

    pub fn issue(
        &self,
        path: &Path,
        level: Level,
        kind: ItemKind,
        folder: Option<&Path>,
    ) -> String {
        self.state.ids.issue(ConfigEntry {
            path: path.to_path_buf(),
            level,
            kind,
            folder: folder.map(Path::to_path_buf),
        })
    }

    pub fn user_settings_id(&self) -> String {
        self.issue(
            &self.settings_of("user"),
            Level::User,
            ItemKind::Settings,
            None,
        )
    }

    pub fn grant_config(&self, path: &Path) -> String {
        let (id, _granted) = self
            .viewer
            .admit_config(path)
            .unwrap_or_else(|e| panic!("admit_config refused: {e}"));
        self.viewer.record_kind(&id, view_kind(path));
        id
    }

    pub fn grant_known(&self, path: &Path) -> (String, Granted) {
        let (id, granted) = self
            .viewer
            .admit(&s(path), &ResolvedPaths::new(8), &self.known)
            .unwrap_or_else(|e| panic!("admit refused: {e}"));
        self.viewer.record_kind(&id, view_kind(path));
        (id, granted)
    }

    pub fn grant_link(&self, path: &Path, root: &Path) -> String {
        let links = ResolvedPaths::new(8);
        links.remember(s(path), root.to_path_buf());
        let (id, _granted) = self
            .viewer
            .admit(&s(path), &links, &[])
            .unwrap_or_else(|e| panic!("link admit refused: {e}"));
        self.viewer.record_kind(&id, view_kind(path));
        id
    }

    pub fn editor_save(&self, id: &str, path: &Path, text: &str) -> Result<Value, String> {
        let base = hash_of(path).unwrap_or_default();
        self.run(|deps| write::editor_save_config_with(deps, id, text, &base, WriteEnds::Lf))
            .map(|outcome| serde_json::to_value(outcome).unwrap())
    }

    pub fn routed_save(&self, id: &str, path: &Path, text: &str) -> Result<Value, String> {
        let base = hash_of(path).unwrap_or_default();
        self.run(|deps| editor_save_routed(deps, id, text, &base, WriteEnds::Lf))
            .map(|outcome| serde_json::to_value(outcome).unwrap())
    }

    pub fn backups_of(&self, path: &Path) -> Vec<Value> {
        self.state
            .backups
            .list(path)
            .into_iter()
            .map(|b| serde_json::to_value(b).unwrap())
            .collect()
    }

    pub fn backups_by_id(&self, item_id: &str) -> Vec<Value> {
        self.run(|deps| files::backups_with(deps, item_id))
            .unwrap_or_else(|e| panic!("backups refused: {e}"))
            .into_iter()
            .map(|b| serde_json::to_value(b).unwrap())
            .collect()
    }

    pub fn restore(&self, item_id: &str, backup_id: &str) -> Result<Value, String> {
        self.run(|deps| files::restore_with(deps, item_id, backup_id))
            .map(|p| serde_json::to_value(p).unwrap())
    }

    pub fn route(&self, path: &Path) -> Option<Result<ConfigEntry, &'static str>> {
        write::config_route(path, &self.roots(), &self.known)
    }
}

// The kind the viewer finds for the file, as it records it when the file is opened.
pub fn view_kind(path: &Path) -> ViewKind {
    match path.extension().is_some_and(|e| e == "md") {
        true => ViewKind::Markdown,
        false => ViewKind::Code,
    }
}

pub fn s(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

/// A path as the core shows it: on Windows without the verbatim prefix canonicalizing gives.
pub fn shown(p: &Path) -> String {
    let text = s(p);
    if cfg!(windows) {
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{rest}");
        }
        if let Some(rest) = text.strip_prefix(r"\\?\")
            && rest.as_bytes().get(1) == Some(&b':')
        {
            return rest.to_string();
        }
    }
    text
}

pub fn hash_of(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|bytes| hash_hex(&bytes))
}

pub fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

pub fn put_json(path: &Path, value: &Value) {
    put(
        path,
        &format!("{}\n", serde_json::to_string_pretty(value).unwrap()),
    );
}

pub fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub fn held_id(preview: &Value) -> String {
    match preview["previewId"].as_str() {
        Some(id) => id.to_string(),
        None => panic!("no preview id: {preview}"),
    }
}

// A refusal may come as an error line, a preview with problems and no id, or an invalid save.
pub fn refusal(result: &Result<Value, String>) -> Option<String> {
    match result {
        Err(line) => Some(line.clone()),
        Ok(v) => {
            let held = v["previewId"].is_string() || v["kind"] == "saved";
            let first = v["problems"].as_array().and_then(|p| p.first()).cloned();
            match (held, first) {
                (false, Some(problem)) => problem["message"].as_str().map(str::to_string),
                _ => None,
            }
        }
    }
}

pub fn assert_refused_with(result: &Result<Value, String>, line: &str) {
    match result {
        Err(e) => assert_eq!(e, line),
        Ok(v) => {
            assert!(refusal(result).is_some(), "accepted: {v}");
            let messages: Vec<&str> = v["problems"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|p| p["message"].as_str())
                .collect();
            assert!(messages.contains(&line), "{line:?} not in {v}");
        }
    }
}

pub fn assert_refused(result: &Result<Value, String>) {
    assert!(refusal(result).is_some(), "accepted: {result:?}");
}

pub fn hook_group(command: &str) -> Value {
    json!([{ "matcher": "Bash", "hooks": [{ "type": "command", "command": command }] }])
}

pub fn add_hook(command: &str) -> Value {
    json!([{ "op": "set", "path": ["hooks", "PreToolUse"], "value": hook_group(command) }])
}

pub fn texts(changes: &[CodeChange]) -> String {
    changes
        .iter()
        .map(|c| format!("{}\n{}", c.place, c.text))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn asked_once_with(w: &World, needle: &str) {
    let codes = w.consent.codes();
    assert_eq!(codes.len(), 1, "asked {} times", codes.len());
    let shown = texts(&codes[0]);
    assert!(shown.contains(needle), "{needle:?} not in {shown:?}");
}

// Limits may be any integer type; these read them without a cast.
pub fn count<T: TryInto<usize>>(v: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    v.try_into().unwrap()
}

pub fn size<T: TryInto<u64>>(v: T) -> u64
where
    T::Error: std::fmt::Debug,
{
    v.try_into().unwrap()
}
