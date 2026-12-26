use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::{AgentHost, SidecarSpec, StartRequest};
use serde_json::{Value, json};

type Events = Arc<Mutex<Vec<Value>>>;

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn host() -> (AgentHost, Events) {
    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar.mjs"),
        env: vec![],
    };
    let host = AgentHost::new(spec, move |name, payload| {
        if name == "agent-event" {
            sink.lock().unwrap().push(payload);
        }
    })
    .with_request_timeout(Duration::from_secs(5));
    (host, events)
}

fn start(host: &AgentHost, cwd: &Path) -> String {
    let req = StartRequest {
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: None,
        agent_id: None,
    };
    host.start(req, Path::new("/opt/tools/claude"), None)
        .unwrap()
}

fn wait_until(mut f: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if f() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out");
}

fn kinds(history: &[Value]) -> Vec<String> {
    history
        .iter()
        .map(|e| e["event"]["kind"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn history_keeps_events_prompts_and_answers_in_order() {
    let (host, events) = host();
    let dir = tempfile::tempdir().unwrap();
    let key = start(&host, dir.path());
    wait_until(|| host.list()[0].state == "ready");
    host.prompt(&key, "ask").unwrap();
    wait_until(|| host.list()[0].state == "waiting");
    host.respond(
        &key,
        "r1",
        json!({ "kind": "permission", "decision": "allowOnce" }),
    )
    .unwrap();
    let has_notice = || {
        events
            .lock()
            .unwrap()
            .iter()
            .any(|p| p["event"]["kind"] == "notice")
    };
    wait_until(has_notice);

    let history = host.history(&key).unwrap();
    // The answer is recorded once the sidecar accepts it, so the agent's next event may come first.
    let mut order = kinds(&history);
    let at = order.iter().position(|k| k == "responded").unwrap();
    order.remove(at);
    assert_eq!(
        order,
        ["ready", "userPrompt", "permissionRequest", "notice"]
    );
    assert!(at > 2, "{at}");
    assert_eq!(history[1]["event"]["text"], "ask");
    assert_eq!(history[at]["event"]["requestId"], "r1");
    assert_eq!(history[at]["event"]["response"]["decision"], "allowOnce");
    let seqs: Vec<u64> = history.iter().map(|e| e["seq"].as_u64().unwrap()).collect();
    assert!(seqs.windows(2).all(|w| w[0] < w[1]), "{seqs:?}");

    let emitted: Vec<(String, u64)> = events
        .lock()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["event"]["kind"].as_str().unwrap().to_string(),
                p["seq"].as_u64().unwrap(),
            )
        })
        .collect();
    let recorded: Vec<(String, u64)> = history
        .iter()
        .filter(|e| !["userPrompt", "responded"].contains(&e["event"]["kind"].as_str().unwrap()))
        .map(|e| {
            (
                e["event"]["kind"].as_str().unwrap().to_string(),
                e["seq"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(emitted, recorded);
    host.shutdown();
}

#[test]
fn history_keeps_the_close_reason_after_a_crash() {
    let (host, _events) = host();
    let dir = tempfile::tempdir().unwrap();
    let key = start(&host, dir.path());
    let _ = host.prompt(&key, "crash");
    wait_until(|| host.list()[0].state == "closed");
    let history = host.history(&key).unwrap();
    let last = &history.last().unwrap()["event"];
    assert_eq!(last["kind"], "closed");
    assert_eq!(last["reason"], "agent process exited");
}

#[test]
fn history_of_unknown_session_is_an_error() {
    let (host, _events) = host();
    assert!(host.history("s-404").is_err());
}

#[test]
fn history_is_per_session() {
    let (host, _events) = host();
    let dir = tempfile::tempdir().unwrap();
    let a = start(&host, dir.path());
    let b = start(&host, dir.path());
    host.prompt(&a, "alpha").unwrap();
    wait_until(|| host.history(&a).unwrap().len() == 4);
    wait_until(|| !host.history(&b).unwrap().is_empty());
    let other = host.history(&b).unwrap();
    assert_eq!(kinds(&other), ["ready"]);
    host.shutdown();
}
