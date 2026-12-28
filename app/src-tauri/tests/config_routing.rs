use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use peroun_config::Roots;
use peroun_config::locations::roots;
use peroun_edit::text::hash_hex;
use peroun_lib::config::types::{CodeChange, ConfigDeps, ConfigState, Consent, NoKeys, Written};
use peroun_lib::editor::WriteEnds;
use peroun_lib::editor::save::{
    CANNOT_SAVE, editor_open_routed, editor_open_with, editor_save_routed, editor_save_with,
};
use peroun_lib::viewer::ViewKind;
use peroun_lib::viewer::access::{Origin, ViewerState};
use peroun_lib::viewer::read::text_allowed;
use peroun_lib::{AgentHost, ResolvedPaths, SidecarSpec, StartRequest};
use peroun_paths::{Env, Os};
use serde_json::{Value, json};

const OLD: &str = "fake old\nline two\n";
const NEW: &str = "fake new\nline two\nline three\n";

#[derive(Default)]
struct Asked(AtomicUsize);

impl Consent for Asked {
    fn confirm_code(&self, _changes: &[CodeChange]) -> bool {
        self.0.fetch_add(1, Ordering::SeqCst);
        false
    }
    fn confirm_secret(&self, _names: &[String]) -> bool {
        self.0.fetch_add(1, Ordering::SeqCst);
        false
    }
    fn confirm_run(&self, _command: &str, _shell: &str) -> bool {
        self.0.fetch_add(1, Ordering::SeqCst);
        false
    }
}

fn base() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    (tmp, real)
}

fn s(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

fn file(path: &Path, text: &str) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    path.to_path_buf()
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

fn env_at(home: &Path) -> Env {
    Env {
        os: host_os(),
        home: home.to_path_buf(),
        vars: HashMap::new(),
        path: Vec::new(),
    }
}

// The kind `viewer_open` would have recorded for the id.
#[allow(clippy::let_unit_value)]
fn opened_as(state: &ViewerState, id: &str) {
    let _ = state.record_kind(id, ViewKind::Code);
}

fn known_id(state: &ViewerState, path: &Path, known: &[PathBuf]) -> String {
    let (id, _) = state
        .admit(&s(path), &ResolvedPaths::new(8), known)
        .unwrap_or_else(|e| panic!("admit refused: {e}"));
    opened_as(state, &id);
    id
}

// Two opens or saves of twin files agree but for the modification time.
fn without_time(mut v: Value) -> Value {
    match &mut v {
        Value::Object(map) => {
            map.remove("modifiedMs");
            for value in map.values_mut() {
                *value = without_time(value.take());
            }
        }
        Value::Array(items) => {
            for value in items.iter_mut() {
                *value = without_time(value.take());
            }
        }
        _ => {}
    }
    v
}

fn json_of<T: serde::Serialize>(r: Result<T, String>) -> Result<Value, String> {
    r.map(|v| without_time(serde_json::to_value(v).unwrap()))
}

struct Twin {
    viewer: ViewerState,
    id: String,
    path: PathBuf,
}

fn twin(known_root: &Path, name: &str, known: &[PathBuf]) -> Twin {
    let path = file(&known_root.join("src").join(name), OLD);
    let viewer = ViewerState::default();
    let id = known_id(&viewer, &path, known);
    Twin { viewer, id, path }
}

#[test]
fn editor_and_viewer_are_routed() {
    let (_tmp, base) = base();
    let k = base.join("k");
    let known = vec![k.clone()];
    let env = env_at(&base.join("home"));
    let r: Roots = roots(&env, Some(&k));
    let state = ConfigState::new(base.join("backups"), base.join("agent-config.json"));
    let asked = Asked::default();
    let announced = AtomicUsize::new(0);
    let announce = |_: &Written| {
        announced.fetch_add(1, Ordering::SeqCst);
    };

    let routed = twin(&k, "a.txt", &known);
    let plain = twin(&k, "b.txt", &known);
    let opened = json_of(editor_open_routed(
        &routed.viewer,
        &routed.id,
        &known,
        &r,
        &|_| None,
    ));
    assert_eq!(
        opened,
        json_of(editor_open_with(&plain.viewer, &plain.id, &known))
    );
    assert_eq!(
        opened.as_ref().map(|v| v["writable"].clone()),
        Ok(json!(true))
    );

    let hash = hash_hex(OLD.as_bytes());
    let saved = json_of(editor_save_routed(
        &deps(&env, &known, &state, &routed.viewer, &asked, &announce),
        &routed.id,
        NEW,
        &hash,
        WriteEnds::Lf,
    ));
    let want = json_of(editor_save_with(
        &plain.viewer,
        &plain.id,
        NEW,
        &hash,
        WriteEnds::Lf,
        &known,
    ));
    assert_eq!(saved, want);
    assert_eq!(
        saved.as_ref().map(|v| v["kind"].clone()),
        Ok(json!("saved"))
    );
    assert_eq!(fs::read_to_string(&routed.path).unwrap(), NEW);
    assert_eq!(fs::read_to_string(&plain.path).unwrap(), NEW);

    let stale = json_of(editor_save_routed(
        &deps(&env, &known, &state, &routed.viewer, &asked, &announce),
        &routed.id,
        OLD,
        &hash,
        WriteEnds::Crlf,
    ));
    let plain_stale = json_of(editor_save_with(
        &plain.viewer,
        &plain.id,
        OLD,
        &hash,
        WriteEnds::Crlf,
        &known,
    ));
    assert_eq!(stale, plain_stale, "a stale base answers alike");
    assert_eq!(fs::read_to_string(&routed.path).unwrap(), NEW);

    let (_, granted) = routed
        .viewer
        .admit(&s(&routed.path), &ResolvedPaths::new(8), &known)
        .unwrap();
    assert_eq!(text_allowed(&granted, &r, &known), Ok(()));
    assert_eq!(asked.0.load(Ordering::SeqCst), 0, "nothing was asked");
    assert_eq!(announced.load(Ordering::SeqCst), 0, "nothing was announced");
}

fn deps<'a>(
    env: &'a Env,
    known: &'a [PathBuf],
    state: &'a ConfigState,
    viewer: &'a ViewerState,
    consent: &'a dyn Consent,
    announce: &'a dyn Fn(&Written),
) -> ConfigDeps<'a> {
    ConfigDeps {
        env,
        known,
        state,
        viewer,
        consent,
        live: &[],
        announce,
        now_ms: 1_000,
        keys: &NoKeys,
    }
}

#[test]
fn config_origin_is_recorded() {
    let (_tmp, base) = base();
    let k = base.join("k");
    let known = vec![k.clone()];
    let settings = file(&base.join("home/.claude/settings.json"), "{}\n");
    let state = ViewerState::default();

    let (id, granted) = state
        .admit_config(&settings)
        .unwrap_or_else(|e| panic!("admit_config refused: {e}"));
    assert_eq!(state.origin(&id), Some(Origin::Config));
    assert_eq!(granted.path, settings);
    assert_eq!(
        granted.root, settings,
        "a config grant's root is the file itself"
    );
    opened_as(&state, &id);

    let hash = hash_hex(b"{}\n");
    match editor_save_with(
        &state,
        &id,
        "{\"model\": \"fake\"}\n",
        &hash,
        WriteEnds::Lf,
        &known,
    ) {
        Err(e) => assert_eq!(e, CANNOT_SAVE),
        Ok(v) => panic!(
            "a Config id saved through Plan 5's save: {:?}",
            serde_json::to_value(v)
        ),
    }
    assert_eq!(CANNOT_SAVE, "This file cannot be saved here");
    assert_eq!(fs::read_to_string(&settings).unwrap(), "{}\n");

    let (again, _) = state
        .admit(&s(&settings), &ResolvedPaths::new(8), &known)
        .expect("a later open of the same path is admitted");
    assert_eq!(state.origin(&again), Some(Origin::Config));

    let folder = base.join("home/.claude");
    assert!(state.admit_config(&folder).is_err(), "a folder");
    assert!(
        state.admit_config(&folder.join("missing.json")).is_err(),
        "a missing file"
    );
}

#[test]
fn relative_opens_from_a_config_tab_reach_nothing() {
    let (_tmp, base) = base();
    let k = base.join("k");
    let known = vec![k.clone()];
    let config = base.join("home/.claude");
    let settings = file(&config.join("settings.json"), "{}\n");
    let credentials = file(
        &config.join(".credentials.json"),
        "{\"fake\": \"not-a-secret\"}\n",
    );
    file(
        &config.join("agents/fake-agent.md"),
        "---\nname: fake\n---\n",
    );
    let state = ViewerState::default();
    let (id, _) = state.admit_config(&settings).unwrap();

    for rel in [
        ".credentials.json",
        "./.credentials.json",
        "../.claude/.credentials.json",
        "agents/fake-agent.md",
    ] {
        assert!(
            state.admit_relative(&id, rel).is_err(),
            "{rel} from a Config tab"
        );
    }
    assert!(
        state
            .admit(&s(&credentials), &ResolvedPaths::new(8), &known)
            .is_err(),
        "the sibling was never granted"
    );

    let readme = file(&k.join("README.md"), "# Fake\n");
    file(&k.join("notes/b.md"), "# Fake b\n");
    let picked = file(&base.join("picked/p.json"), "{}\n");
    let known_id = known_id(&state, &readme, &known);
    let (rel_id, _) = state.admit_relative(&known_id, "notes/b.md").unwrap();
    let (picked_id, _) = state.admit_picked(&picked).unwrap();
    for (what, id, want) in [
        ("known", &known_id, Origin::Known),
        ("relative", &rel_id, Origin::Relative),
        ("picked", &picked_id, Origin::Picked),
    ] {
        assert_eq!(state.origin(id), Some(want), "{what}");
    }
}

fn find_node() -> PathBuf {
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    let path = std::env::var_os("PATH").expect("PATH is not set; cannot locate node");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|c| c.is_file())
        .expect("node not found on PATH; install Node.js to run these tests")
}

fn synthetic_env(home: &Path) -> Env {
    let mut vars = HashMap::new();
    vars.insert(
        "CLAUDE_CONFIG_DIR".to_string(),
        home.join("fake-config").to_string_lossy().into_owned(),
    );
    vars.insert("FAKE_LOGIN_ONLY".to_string(), "fake-value".to_string());
    Env {
        os: Os::Linux,
        home: home.to_path_buf(),
        vars,
        path: vec![home.join("fake-bin")],
    }
}

fn request(cwd: &Path) -> StartRequest {
    StartRequest {
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: None,
        agent_id: None,
    }
}

#[test]
fn agent_env_is_the_hosts() {
    let (_tmp, base) = base();
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar.mjs"),
        env: vec![],
    };
    let host = AgentHost::new(spec, |_, _| {})
        .with_request_timeout(Duration::from_secs(5))
        .with_env(synthetic_env(&base.join("home")));
    let want = synthetic_env(&base.join("home"));
    let got = host.agent_env();
    assert!(matches!(got.os, Os::Linux));
    assert_eq!(got.home, want.home);
    assert_eq!(got.vars, want.vars);
    assert_eq!(got.path, want.path);

    let claude = Path::new("/opt/tools/claude");
    let work = base.join("work");
    fs::create_dir_all(&work).unwrap();
    let named = host
        .start(
            request(&work),
            claude,
            Some(json!({ "model": "fake-model-1" })),
        )
        .unwrap();
    let decided = host.start(request(&work), claude, None).unwrap();
    let end = Instant::now() + Duration::from_secs(10);
    let live = loop {
        let list = host.list();
        if [&named, &decided]
            .iter()
            .all(|k| list.iter().any(|s| s.key == **k))
        {
            break list;
        }
        assert!(Instant::now() < end, "the sessions never listed");
        std::thread::sleep(Duration::from_millis(20));
    };
    let of = |key: &str| live.iter().find(|s| s.key == key).unwrap().clone();
    assert_eq!(of(&named).model.as_deref(), Some("fake-model-1"));
    assert_eq!(of(&decided).model, None);
    assert_eq!(
        serde_json::to_value(of(&named)).unwrap()["model"],
        "fake-model-1"
    );
    assert!(serde_json::to_value(of(&decided)).unwrap()["model"].is_null());
    host.close(&named).unwrap();
    host.close(&decided).unwrap();
}
