use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::{AgentHost, SidecarSpec, StartRequest, drop_disallowed_mode_updates};
use serde_json::{Value, json};

type Events = Arc<Mutex<Vec<(String, Value)>>>;

fn find_node() -> PathBuf {
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    let path = std::env::var_os("PATH").expect("PATH is not set; cannot locate node");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|c| c.is_file())
        .expect("node not found on PATH; install Node.js to run these tests")
}

fn host() -> (AgentHost, Events) {
    let events: Events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar.mjs"),
        env: vec![],
    };
    let host = AgentHost::new(spec, move |name, payload| {
        sink.lock().unwrap().push((name.to_string(), payload));
    })
    .with_request_timeout(Duration::from_secs(5));
    (host, events)
}

fn wait_event(events: &Events, key: &str, kind: &str) -> Value {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        let found = events.lock().unwrap().iter().find_map(|(name, p)| {
            (name == "agent-event" && p["sessionKey"] == key && p["event"]["kind"] == kind)
                .then(|| p["event"].clone())
        });
        if let Some(e) = found {
            return e;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("no {kind} event for {key}");
}

fn wait_state(host: &AgentHost, key: &str, state: &str) {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if host.list().iter().any(|s| s.key == key && s.state == state) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{key} never reached {state}");
}

fn set_mode(mode: &str) -> Value {
    json!({ "type": "setMode", "mode": mode, "destination": "session" })
}

#[test]
fn bypass_update_in_a_response_is_never_forwarded() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host();
    let req = StartRequest {
        cwd: work.path().to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: None,
        agent_id: None,
    };
    let key = host
        .start(req, Path::new("/opt/tools/claude"), None)
        .unwrap();
    wait_state(&host, &key, "ready");
    host.prompt(&key, "ask").unwrap();
    wait_event(&events, &key, "permissionRequest");
    wait_state(&host, &key, "waiting");

    let response = json!({
        "kind": "permission",
        "decision": "allowAlways",
        "updatedPermissions": [set_mode("bypassPermissions"), set_mode("plan")],
    });
    host.respond(&key, "r1", response).unwrap();

    let notice = wait_event(&events, &key, "notice");
    let text = notice["text"].as_str().unwrap();
    assert!(!text.contains("bypassPermissions"), "forwarded: {text}");
    assert!(text.contains("\"plan\""), "allowed update dropped: {text}");
    host.close(&key).unwrap();
}

#[test]
fn disallowed_mode_updates_are_dropped_from_events() {
    let other = json!({ "type": "addRules", "rules": [], "behavior": "allow" });
    let mut event = json!({
        "kind": "permissionRequest",
        "suggestions": [
            set_mode("bypassPermissions"),
            set_mode("yolo"),
            json!({ "type": "setMode" }),
            set_mode("acceptEdits"),
            other,
        ],
    });
    drop_disallowed_mode_updates(&mut event);
    assert_eq!(
        event["suggestions"],
        json!([set_mode("acceptEdits"), other])
    );

    let mut plain = json!({ "kind": "notice", "text": "setMode bypassPermissions" });
    let before = plain.clone();
    drop_disallowed_mode_updates(&mut plain);
    assert_eq!(plain, before);
}
