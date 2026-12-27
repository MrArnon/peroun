use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::{AgentHost, LiveSession, SidecarSpec, StartRequest};
use serde_json::{Value, json};

type Events = Arc<Mutex<Vec<(String, Value)>>>;

const WAIT: Duration = Duration::from_secs(10);

fn find_node() -> PathBuf {
    let names: &[&str] = if cfg!(windows) {
        &["node.exe"]
    } else {
        &["node"]
    };
    let path = std::env::var_os("PATH").expect("PATH is not set; cannot locate node");
    for dir in std::env::split_paths(&path) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    panic!("node not found on PATH; install Node.js to run these tests");
}

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar.mjs")
}

fn host(timeout: Duration) -> (AgentHost, Events) {
    let events: Events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: script(),
        env: vec![],
    };
    let host = AgentHost::new(spec, move |name, payload| {
        sink.lock().unwrap().push((name.to_string(), payload));
    })
    .with_request_timeout(timeout);
    (host, events)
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

fn start(host: &AgentHost, cwd: &Path) -> Result<String, String> {
    host.start(request(cwd), Path::new("/opt/tools/claude"), None)
}

fn wait_for<T>(mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + WAIT;
    while Instant::now() < end {
        if let Some(v) = f() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

fn events_of(events: &Events, key: &str, kind: &str) -> Vec<Value> {
    events
        .lock()
        .unwrap()
        .iter()
        .filter(|(name, p)| {
            name == "agent-event" && p["sessionKey"] == key && p["event"]["kind"] == kind
        })
        .map(|(_, p)| p["event"].clone())
        .collect()
}

fn wait_event(events: &Events, key: &str, kind: &str) -> Value {
    wait_for(|| events_of(events, key, kind).into_iter().next())
        .unwrap_or_else(|| panic!("no {kind} event for {key} within {WAIT:?}"))
}

fn state_of(host: &AgentHost, key: &str) -> Option<String> {
    host.list()
        .into_iter()
        .find(|s| s.key == key)
        .map(|s| s.state)
}

fn wait_state(host: &AgentHost, key: &str, want: &str) {
    let reached = wait_for(|| (state_of(host, key).as_deref() == Some(want)).then_some(()));
    assert!(
        reached.is_some(),
        "session {key} never reached state {want}; now {:?}",
        state_of(host, key)
    );
}

#[test]
fn start_returns_key_and_forwards_events() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(Duration::from_millis(500));
    let key = start(&host, work.path()).unwrap();
    assert_eq!(key, "s-1");

    let ready = wait_event(&events, &key, "ready");
    assert_eq!(ready["agentSessionId"], "agent-s-1");
    wait_state(&host, &key, "ready");

    let live: Vec<LiveSession> = host.list();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].key, "s-1");
    assert_eq!(live[0].cwd, work.path().to_string_lossy());
    assert_eq!(live[0].agent_session_id.as_deref(), Some("agent-s-1"));
    assert_eq!(live[0].state, "ready");
    host.close(&key).unwrap();
}

#[test]
fn prompt_sets_running_until_turn_end() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(Duration::from_millis(500));
    let key = start(&host, work.path()).unwrap();
    wait_state(&host, &key, "ready");

    host.prompt(&key, "wait").unwrap();
    assert_eq!(state_of(&host, &key).as_deref(), Some("running"));
    wait_event(&events, &key, "turnEnd");
    wait_state(&host, &key, "ready");
    host.close(&key).unwrap();
}

#[test]
fn respond_is_forwarded() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(Duration::from_millis(500));
    let key = start(&host, work.path()).unwrap();
    wait_state(&host, &key, "ready");

    host.prompt(&key, "ask").unwrap();
    let request = wait_event(&events, &key, "permissionRequest");
    assert_eq!(request["requestId"], "r1");
    wait_state(&host, &key, "waiting");

    let response = json!({ "kind": "permission", "decision": "allowOnce" });
    host.respond(&key, "r1", response.clone()).unwrap();

    let notice = wait_event(&events, &key, "notice");
    let text = notice["text"].as_str().unwrap();
    let body = text
        .strip_prefix("responded r1 ")
        .unwrap_or_else(|| panic!("unexpected notice: {text}"));
    assert_eq!(serde_json::from_str::<Value>(body).unwrap(), response);
    wait_state(&host, &key, "running");
    host.close(&key).unwrap();
}

#[test]
fn request_timeout_errors() {
    let work = tempfile::tempdir().unwrap();
    let (host, _events) = host(Duration::from_millis(500));
    let key = start(&host, work.path()).unwrap();

    let started = Instant::now();
    let err = host.set_mode(&key, "hang").unwrap_err();
    assert!(err.contains("timed out"), "unexpected error: {err}");
    assert!(started.elapsed() < WAIT);
    host.set_mode(&key, "plan").unwrap();
}

#[test]
fn sidecar_crash_closes_sessions_and_restarts() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(Duration::from_millis(500));
    let a = start(&host, work.path()).unwrap();
    let b = start(&host, work.path()).unwrap();
    assert_eq!((a.as_str(), b.as_str()), ("s-1", "s-2"));

    host.prompt(&a, "crash").unwrap();
    for key in [&a, &b] {
        let closed = wait_event(&events, key, "closed");
        assert_eq!(closed["reason"], "agent process exited");
        wait_state(&host, key, "closed");
    }

    let c = start(&host, work.path()).unwrap();
    assert_eq!(c, "s-3");
    let ready = wait_event(&events, &c, "ready");
    assert_eq!(ready["agentSessionId"], "agent-s-3");
    host.close(&c).unwrap();
}

#[test]
fn events_never_cross_sessions() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(Duration::from_millis(500));
    let a = start(&host, work.path()).unwrap();
    let b = start(&host, work.path()).unwrap();
    wait_state(&host, &a, "ready");
    wait_state(&host, &b, "ready");

    host.prompt(&a, "alpha").unwrap();
    host.prompt(&b, "bravo").unwrap();
    wait_event(&events, &a, "turnEnd");
    wait_event(&events, &b, "turnEnd");

    let text_of = |key: &str| -> Vec<String> {
        events_of(&events, key, "textDelta")
            .iter()
            .map(|e| e["text"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(text_of(&a), vec!["alpha".to_string()]);
    assert_eq!(text_of(&b), vec!["bravo".to_string()]);
    assert_eq!(events_of(&events, &a, "ready").len(), 1);
    assert_eq!(events_of(&events, &b, "ready").len(), 1);
    host.close(&a).unwrap();
    host.close(&b).unwrap();
}

#[test]
fn node_missing_error_names_locations() {
    let work = tempfile::tempdir().unwrap();
    let searched = vec![
        PathBuf::from("/nowhere/one/bin"),
        PathBuf::from("/nowhere/two/bin"),
    ];
    let spec = SidecarSpec {
        node: None,
        searched: searched.clone(),
        script: script(),
        env: vec![],
    };
    let host = AgentHost::new(spec, |_, _| {});
    let err = start(&host, work.path()).unwrap_err();
    let joined = searched
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    assert_eq!(err, format!("Node.js not found; looked in: {joined}"));
}
