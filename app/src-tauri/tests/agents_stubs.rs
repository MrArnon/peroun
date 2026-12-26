// Items of the agents crate are imported by module glob, so where each one lives stays free.
#![allow(unused_imports)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use peroun_agents::custom::*;
use peroun_agents::resolve::*;
use peroun_agents::settings::*;
use peroun_lib::agent::acp::{
    self, MAX_ACP_HISTORY_BYTES, MAX_AUTH_METHOD_ID_CHARS, MAX_CONFIG_ID_CHARS,
    MAX_MODE_OR_VALUE_CHARS, PID_START_TOLERANCE,
};
use peroun_lib::agents::{AgentConsent, AgentsState, history, settings};
use peroun_lib::{AgentHost, AppState, LISTED_SESSION, SidecarSpec, StartRequest, get_transcript};
use serde_json::{Value, json};
use tauri::async_runtime::block_on;
use tauri::test::{mock_builder, mock_context, noop_assets};

const NOT_AVAILABLE: &str = "Not available yet";

type Events = Arc<Mutex<Vec<(String, Value)>>>;

fn find_node() -> PathBuf {
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    let path = std::env::var_os("PATH").expect("PATH is not set; cannot locate node");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .expect("node not found on PATH; install Node.js to run these tests")
}

fn host(script: &str) -> (AgentHost, Events) {
    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join(script),
        env: vec![],
    };
    let host = AgentHost::new(spec, move |name, payload| {
        sink.lock().unwrap().push((name.to_string(), payload));
    })
    .with_request_timeout(Duration::from_secs(5));
    (host, events)
}

fn request(cwd: &Path, agent_id: Option<&str>) -> StartRequest {
    StartRequest {
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: None,
        agent_id: agent_id.map(str::to_string),
    }
}

fn wait_until(what: &str, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if f() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out waiting for {what}");
}

fn launch() -> Launch {
    Launch {
        agent_id: "fake-agent".to_string(),
        name: "fake-agent --fake-acp".to_string(),
        program: PathBuf::from("/opt/fake/bin/fake-agent"),
        args: vec!["--fake-acp".to_string()],
    }
}

fn agents_state(folder: &Path) -> AgentsState {
    AgentsState {
        folder: folder.to_path_buf(),
        settings: Mutex::new(AgentSettings::default()),
        notice: Mutex::new(None),
    }
}

#[derive(Default)]
struct FakeConsent {
    asked: Mutex<Vec<String>>,
}

impl AgentConsent for FakeConsent {
    fn ask_start(&self, command: &str, _program: &Path, _launch: &Path) -> bool {
        self.asked.lock().unwrap().push(format!("start {command}"));
        true
    }
    fn ask_add(&self, command_line: &str, _editing: bool, _secret_warning: bool) -> bool {
        self.asked
            .lock()
            .unwrap()
            .push(format!("add {command_line}"));
        true
    }
    fn pick_program(&self) -> Option<PathBuf> {
        self.asked.lock().unwrap().push("pick".to_string());
        None
    }
}

#[test]
fn new_commands_answer_not_available() {
    let folder = tempfile::tempdir().unwrap();
    let app = mock_builder()
        .manage(agents_state(folder.path()))
        .build(mock_context(noop_assets()))
        .expect("mock app");
    let h = app.handle().clone();
    let id = || "fake-agent".to_string();
    let key = || "s-fake-1".to_string();
    let args = || vec!["--fake-acp".to_string()];
    let name = || "Fake custom".to_string();
    let answers: Vec<(&str, Option<String>)> = vec![
        (
            "agents_list",
            block_on(settings::agents_list(h.clone())).err(),
        ),
        (
            "agents_pick_program",
            block_on(settings::agents_pick_program(h.clone(), id())).err(),
        ),
        (
            "agents_clear_program",
            block_on(settings::agents_clear_program(h.clone(), id())).err(),
        ),
        (
            "agents_add_custom",
            block_on(settings::agents_add_custom(h.clone(), name(), args())).err(),
        ),
        (
            "agents_update_custom",
            block_on(settings::agents_update_custom(
                h.clone(),
                id(),
                name(),
                args(),
            ))
            .err(),
        ),
        (
            "agents_remove_custom",
            block_on(settings::agents_remove_custom(h.clone(), id())).err(),
        ),
        (
            "agents_forget",
            block_on(settings::agents_forget(h.clone(), id())).err(),
        ),
        (
            "agents_refresh_history",
            block_on(history::agents_refresh_history(h.clone(), id())).err(),
        ),
        (
            "agents_describe",
            block_on(acp::agents_describe(h.clone(), id())).err(),
        ),
        (
            "agent_set_agent_mode",
            block_on(acp::agent_set_agent_mode(
                h.clone(),
                key(),
                "fake-plan".into(),
            ))
            .err(),
        ),
        (
            "agent_set_config",
            block_on(acp::agent_set_config(
                h.clone(),
                key(),
                "fake-model".into(),
                json!(true),
            ))
            .err(),
        ),
        (
            "agent_authenticate",
            block_on(acp::agent_authenticate(
                h.clone(),
                key(),
                "fake-login".into(),
            ))
            .err(),
        ),
    ];
    assert_eq!(answers.len(), 12);
    for (command, answer) in answers {
        assert_eq!(answer.as_deref(), Some(NOT_AVAILABLE), "{command}");
    }

    let consent = FakeConsent::default();
    let state = agents_state(folder.path());
    let answer = settings::ensure_consent(&state, &launch(), &consent).err();
    assert_eq!(answer.as_deref(), Some(NOT_AVAILABLE));

    let (host, _events) = host("fake-sidecar.mjs");
    let work = tempfile::tempdir().unwrap();
    let started = host.start(
        request(work.path(), Some("fake-agent")),
        Path::new("/opt/tools/fake-claude"),
        None,
    );
    assert_eq!(started.err().as_deref(), Some(NOT_AVAILABLE));
    assert!(host.list().is_empty());
    let answer = host.describe_agent(&launch(), work.path()).err();
    assert_eq!(answer.as_deref(), Some(NOT_AVAILABLE));
    let answer = host.list_agent_sessions(&launch(), work.path()).err();
    assert_eq!(answer.as_deref(), Some(NOT_AVAILABLE));

    let key = host
        .start(
            request(work.path(), None),
            Path::new("/opt/tools/fake-claude"),
            None,
        )
        .unwrap();
    assert!(host.list().iter().any(|s| s.key == key));
    host.shutdown();
    assert!(consent.asked.lock().unwrap().is_empty());
}

#[test]
fn agent_process_pids_are_recorded() {
    let (host, events) = host("fake-sidecar-acp.mjs");
    let work = tempfile::tempdir().unwrap();
    assert!(host.agent_pids().is_empty());
    let key = host
        .start(
            request(work.path(), None),
            Path::new("/opt/tools/fake-claude"),
            None,
        )
        .unwrap();
    let notice_seen = || {
        events
            .lock()
            .unwrap()
            .iter()
            .any(|(_, p)| p["event"]["kind"] == "notice")
    };
    wait_until("the notice", notice_seen);

    let pids: Vec<(u32, u64)> = host
        .agent_pids()
        .into_iter()
        .map(|p| (p.pid, p.start_ms))
        .collect();
    assert_eq!(pids, [(4_194_402, 1_000_002)]);

    let history = host.history(&key).unwrap();
    let kinds: Vec<&str> = history
        .iter()
        .map(|e| e["event"]["kind"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(kinds, ["notice"], "{history:?}");
    assert_eq!(history[0]["event"]["text"], "fake notice after the reports");

    let emitted = events.lock().unwrap().clone();
    let agent_events: Vec<&Value> = emitted
        .iter()
        .filter(|(name, _)| name == "agent-event")
        .map(|(_, p)| p)
        .collect();
    assert_eq!(agent_events.len(), 1, "{emitted:?}");
    assert_eq!(agent_events[0]["event"]["kind"], "notice");
    for (name, payload) in &emitted {
        let text = payload.to_string();
        assert!(
            !text.contains("4194401") && !text.contains("4194402") && !text.contains("startMs"),
            "{name}: {text}"
        );
        assert!(!name.contains("process"), "{name}: {text}");
    }
    host.shutdown();
}

#[test]
fn rust_limits_match_the_spec() {
    assert_eq!(MAX_ACP_HISTORY_BYTES, 67_108_864);
    assert_eq!(MAX_MODE_OR_VALUE_CHARS, 200);
    assert_eq!(MAX_AUTH_METHOD_ID_CHARS, 64);
    assert_eq!(MAX_CONFIG_ID_CHARS, 200);
    assert_eq!(PID_START_TOLERANCE, Duration::from_secs(2));
    assert_eq!(MAX_CUSTOM, 32);
    assert_eq!(MAX_CONSENTED, 256);
    assert_eq!(MAX_SETTINGS_BYTES, 1_048_576);
    assert_eq!(MAX_CUSTOM_NAME_CHARS, 100);
    assert_eq!(MAX_CUSTOM_ARGS, 32);
    assert_eq!(MAX_CUSTOM_ARG_CHARS, 1_024);
    assert_eq!(peroun_index::MAX_LISTED_PER_AGENT, 5_000);
    assert_eq!(peroun_paths::shell::MAX_LOGIN_VARS, 2_000);
    assert_eq!(peroun_paths::shell::MAX_LOGIN_ENV_BYTES, 1_048_576);
    assert_eq!(
        peroun_paths::SIDECAR_LOADER_VARS,
        [
            "NODE_OPTIONS",
            "NODE_PATH",
            "NODE_REPL_EXTERNAL_MODULE",
            "NODE_PRESERVE_SYMLINKS",
            "NODE_PRESERVE_SYMLINKS_MAIN",
            "NODE_ICU_DATA",
            "NODE_V8_COVERAGE",
            "NODE_COMPILE_CACHE",
            "LD_PRELOAD",
            "LD_LIBRARY_PATH",
            "LD_AUDIT",
            "DYLD_INSERT_LIBRARIES",
            "DYLD_LIBRARY_PATH",
            "DYLD_FRAMEWORK_PATH",
            "DYLD_FALLBACK_LIBRARY_PATH",
        ]
    );
    assert_eq!(peroun_paths::AGENT_ENV_PREFIX, "PEROUN_AGENT_ENV_");
}

#[test]
fn listed_transcripts_answer_listed_session() {
    assert_eq!(LISTED_SESSION, "listed session");
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    let file = projects.join("-fake-work").join("fake-file-1.jsonl");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let line = json!({"type":"user","sessionId":"fake-file-1","timestamp":"2026-01-01T10:00:00Z",
        "cwd":"/fake/work","message":{"role":"user","content":"fake question"}});
    std::fs::write(&file, format!("{line}\n")).unwrap();
    let db = tmp.path().join("index.db");

    let state = AppState::new(&db, &projects).unwrap();
    let (tx, rx) = mpsc::channel();
    state.start_background(move |r| {
        let _ = tx.send(r);
    });
    rx.recv_timeout(Duration::from_secs(20)).unwrap();
    assert!(get_transcript(&state, "fake-file-1".into()).is_ok());

    rusqlite::Connection::open(&db)
        .unwrap()
        .execute_batch(
            "CREATE TEMP TABLE fake_row AS SELECT * FROM sessions WHERE id = 'fake-file-1';
             UPDATE fake_row SET id = 'acp:fake-agent:fake-listed-1', agent = 'fake-agent',
                 file = 'listed:fake-agent';
             INSERT INTO sessions SELECT * FROM fake_row;",
        )
        .unwrap();
    let answer = get_transcript(&state, "acp:fake-agent:fake-listed-1".into()).err();
    assert_eq!(answer.as_deref(), Some(LISTED_SESSION));
    assert!(get_transcript(&state, "fake-file-1".into()).is_ok());
}
