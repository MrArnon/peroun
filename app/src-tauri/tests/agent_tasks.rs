use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::{
    AgentHost, Consent, ConsentRequest, PromptInput, RewindAnswer, SidecarSpec, StartRequest,
};
use serde_json::Value;

type Events = Arc<Mutex<Vec<Value>>>;

const FIRST: &str = "11111111-1111-4111-8111-111111111111";

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn host(env: &[(&str, &str)]) -> (AgentHost, Events) {
    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar.mjs"),
        env: env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    };
    let host = AgentHost::new(spec, move |name, payload| {
        if name == "agent-event" {
            sink.lock().unwrap().push(payload);
        }
    })
    .with_request_timeout(Duration::from_secs(5));
    (host, events)
}

struct Recorder {
    answer: bool,
    seen: Mutex<Vec<ConsentRequest>>,
}

impl Recorder {
    fn new(answer: bool) -> Self {
        Self {
            answer,
            seen: Mutex::new(Vec::new()),
        }
    }

    fn seen(&self) -> Vec<ConsentRequest> {
        self.seen.lock().unwrap().clone()
    }
}

impl Consent for Recorder {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        self.seen.lock().unwrap().push(request.clone());
        self.answer
    }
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

fn state(host: &AgentHost, key: &str) -> String {
    host.list()
        .into_iter()
        .find(|s| s.key == key)
        .map(|s| s.state)
        .unwrap_or_default()
}

fn session(host: &AgentHost, cwd: &Path, resume: Option<&str>) -> String {
    let req = StartRequest {
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: resume.map(str::to_string),
        permission_mode: None,
        profile_id: None,
    };
    let key = host
        .start(req, Path::new("/opt/tools/claude"), None)
        .unwrap();
    wait_until(|| state(host, &key) == "ready");
    key
}

fn kind_count(events: &Events, key: &str, kind: &str) -> usize {
    events
        .lock()
        .unwrap()
        .iter()
        .filter(|p| p["sessionKey"] == key && p["event"]["kind"] == kind)
        .count()
}

fn send(host: &AgentHost, key: &str, text: &str, uuid: &str) {
    host.prompt_with(
        key,
        PromptInput {
            text: text.to_string(),
            uuid: Some(uuid.to_string()),
            images: vec![],
        },
    )
    .unwrap();
}
fn notices(events: &Events, key: &str) -> Vec<String> {
    events
        .lock()
        .unwrap()
        .iter()
        .filter(|p| p["sessionKey"] == key && p["event"]["kind"] == "notice")
        .filter_map(|p| p["event"]["text"].as_str().map(str::to_string))
        .collect()
}

fn calls(events: &Events, key: &str, method: &str) -> Vec<Value> {
    std::thread::sleep(Duration::from_millis(150));
    notices(events, key)
        .iter()
        .filter_map(|t| t.strip_prefix("call "))
        .map(|j| serde_json::from_str::<Value>(j).unwrap())
        .filter(|c| c["method"] == method)
        .map(|c| c["params"].clone())
        .collect()
}

#[test]
fn task_calls_pass_through() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[]);
    let key = session(&host, work.path(), None);

    host.stop_task(&key, "t1").unwrap();
    assert!(host.background_tasks(&key, Some("tu1")).unwrap());
    assert!(!host.background_tasks(&key, None).unwrap());

    let stops = calls(&events, &key, "session/stopTask");
    assert_eq!(stops.len(), 1, "{stops:?}");
    assert_eq!(stops[0]["taskId"], "t1");
    assert_eq!(stops[0]["sessionKey"], key.as_str());
    let moves = calls(&events, &key, "session/backgroundTasks");
    assert_eq!(moves.len(), 2, "{moves:?}");
    assert_eq!(moves[0]["toolUseId"], "tu1");
    assert!(
        moves[1].get("toolUseId").is_none_or(Value::is_null),
        "{moves:?}"
    );
    host.shutdown();
}

#[test]
fn bad_task_ids_are_refused() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[]);
    let key = session(&host, work.path(), None);

    let long = "x".repeat(201);
    for bad in ["", long.as_str(), "a\nb", "a\u{1b}[31mb"] {
        assert!(host.stop_task(&key, bad).is_err(), "{bad:?}");
        assert!(host.background_tasks(&key, Some(bad)).is_err(), "{bad:?}");
    }
    assert!(calls(&events, &key, "session/stopTask").is_empty());
    assert!(calls(&events, &key, "session/backgroundTasks").is_empty());

    let longest = "x".repeat(200);
    host.stop_task(&key, &longest).unwrap();
    let stops = calls(&events, &key, "session/stopTask");
    assert_eq!(stops.len(), 1);
    assert_eq!(stops[0]["taskId"], longest.as_str());
    host.shutdown();
}

#[test]
fn agent_started_turn_is_running() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[]);
    let key = session(&host, work.path(), None);

    send(&host, &key, "self-turn", FIRST);
    wait_until(|| kind_count(&events, &key, "ready") == 2);
    wait_until(|| state(&host, &key) == "running");
    assert_eq!(kind_count(&events, &key, "turnEnd"), 1);

    let consent = Recorder::new(true);
    assert_eq!(
        host.rewind_files(&key, FIRST, &consent),
        Ok(RewindAnswer::Unavailable {
            reason: "Stop the agent first".to_string()
        })
    );
    assert!(consent.seen().is_empty());

    wait_until(|| kind_count(&events, &key, "turnEnd") == 2);
    wait_until(|| state(&host, &key) == "ready");
    assert!(calls(&events, &key, "session/rewindFiles").is_empty());
    host.shutdown();
}

#[test]
fn task_events_replace_in_history() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[]);
    let key = session(&host, work.path(), None);

    host.prompt(&key, "tasks").unwrap();
    wait_until(|| kind_count(&events, &key, "turnEnd") == 1);
    assert_eq!(kind_count(&events, &key, "task"), 4);

    let history = host.history(&key).unwrap();
    let tasks: Vec<&Value> = history
        .iter()
        .map(|e| &e["event"])
        .filter(|e| e["kind"] == "task")
        .collect();
    assert_eq!(tasks.len(), 2, "{tasks:?}");
    let of = |id: &str| -> Vec<&Value> {
        tasks
            .iter()
            .copied()
            .filter(|e| e["task"]["taskId"] == id)
            .collect()
    };
    let t1 = of("t1");
    assert_eq!(t1.len(), 1, "{t1:?}");
    assert_eq!(t1[0]["task"]["status"], "completed");
    let t2 = of("t2");
    assert_eq!(t2.len(), 1, "{t2:?}");
    assert_eq!(t2[0]["task"]["status"], "running");
    host.shutdown();
}
