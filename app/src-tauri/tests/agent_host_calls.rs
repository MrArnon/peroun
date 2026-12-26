use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::{AgentHost, PromptInput, SidecarSpec, StartRequest};
use serde_json::{Value, json};

type Events = Arc<Mutex<Vec<Value>>>;

const UUID: &str = "0f8e3a52-1c2d-4b6e-9a7f-0123456789ab";

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn host_with(env: Vec<(String, String)>) -> (AgentHost, Events) {
    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar-echo.mjs"),
        env,
    };
    let host = AgentHost::new(spec, move |name, payload| {
        if name == "agent-event" {
            sink.lock().unwrap().push(payload);
        }
    })
    .with_request_timeout(Duration::from_secs(5));
    (host, events)
}

fn wait_for<T>(mut f: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < end, "timed out");
        std::thread::sleep(Duration::from_millis(20));
    }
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
    wait_for(|| {
        host.list()
            .iter()
            .any(|s| s.key == key && s.state == "ready")
            .then_some(())
    });
    key
}

// The params of every request the fake reported for `method`.
fn calls(events: &Events, method: &str) -> Vec<Value> {
    events
        .lock()
        .unwrap()
        .iter()
        .filter(|e| e["event"]["kind"] == "notice")
        .filter_map(|e| serde_json::from_str::<Value>(e["event"]["text"].as_str()?).ok())
        .filter(|r| r["method"] == method)
        .map(|r| r["params"].clone())
        .collect()
}

fn state(host: &AgentHost, key: &str) -> String {
    host.list()
        .into_iter()
        .find(|s| s.key == key)
        .unwrap()
        .state
}

#[test]
fn interrupt_model_and_effort_requests_reach_the_agent() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host_with(vec![]);
    let key = start(&host, work.path());

    host.interrupt(&key).unwrap();
    host.set_model(&key, "fake-model-2").unwrap();
    host.set_effort(&key, "high").unwrap();
    assert_eq!(
        calls(&events, "session/interrupt"),
        [json!({ "sessionKey": key })]
    );
    assert_eq!(
        calls(&events, "session/setModel"),
        [json!({ "sessionKey": key, "model": "fake-model-2" })]
    );
    assert_eq!(
        calls(&events, "session/setEffort"),
        [json!({ "sessionKey": key, "level": "high" })]
    );

    let err = host.set_model(&key, "fail").unwrap_err();
    assert!(err.contains("refused by the fake"), "{err}");
    assert_eq!(
        host.set_effort(&key, "extreme").unwrap_err(),
        "effort level not allowed: extreme"
    );
    assert_eq!(
        host.set_model(&key, "two words").unwrap_err(),
        "not a model id"
    );
    assert_eq!(calls(&events, "session/setEffort").len(), 1);
    assert!(host.interrupt("s-404").is_err());
    host.shutdown();
}

#[test]
fn a_prompt_the_agent_refuses_puts_the_session_back() {
    let work = tempfile::tempdir().unwrap();
    let (host, _events) = host_with(vec![]);
    let key = start(&host, work.path());

    let err = host.prompt(&key, "fail").unwrap_err();
    assert!(err.contains("refused by the fake"), "{err}");
    assert_eq!(state(&host, &key), "ready");
    let kinds: Vec<Value> = host
        .history(&key)
        .unwrap()
        .into_iter()
        .map(|h| h["event"]["kind"].clone())
        .collect();
    let failed = kinds
        .iter()
        .position(|k| k == "promptFailed")
        .expect("no promptFailed");
    let asked = kinds
        .iter()
        .position(|k| k == "userPrompt")
        .expect("no userPrompt");
    assert!(asked < failed, "{kinds:?}");

    host.prompt(&key, "works").unwrap();
    wait_for(|| (state(&host, &key) == "ready").then_some(()));
    host.shutdown();
}

#[test]
fn a_message_id_counts_as_used_once_sent() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host_with(vec![]);
    let key = start(&host, work.path());
    let other = start(&host, work.path());
    assert!(!host.is_used_id(&key, UUID));

    let input = || PromptInput {
        text: "with id".into(),
        uuid: Some(UUID.into()),
        images: Vec::new(),
    };
    host.prompt_with(&key, input()).unwrap();
    assert!(host.is_used_id(&key, UUID));
    assert!(!host.is_used_id(&other, UUID));
    assert!(!host.is_used_id(&key, "1f8e3a52-1c2d-4b6e-9a7f-0123456789ab"));

    wait_for(|| (state(&host, &key) == "ready").then_some(()));
    assert_eq!(
        host.prompt_with(&key, input()).unwrap_err(),
        "The message id was used already."
    );
    let sent = calls(&events, "session/prompt");
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0]["uuid"], UUID);
    host.shutdown();
}

#[test]
fn inherited_variables_go_with_sessions_on_the_users_settings() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host_with(vec![]);
    let vars = vec![("FAKE_SHELL_VAR".to_string(), "from-login".to_string())];
    let host = host.with_inherit_env(vars);
    start(&host, work.path());
    let started = calls(&events, "session/start");
    assert_eq!(started.len(), 1);
    assert_eq!(started[0]["env"], json!({ "FAKE_SHELL_VAR": "from-login" }));
    host.shutdown();
}
