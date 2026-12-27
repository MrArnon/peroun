use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::{
    AgentHost, Consent, ConsentRequest, ForkAnswer, LiveSession, PromptInput, RewindAnswer,
    SidecarSpec, StartRequest, fork_mode,
};
use serde_json::{Value, json};

type Events = Arc<Mutex<Vec<Value>>>;

const FIRST: &str = "11111111-1111-4111-8111-111111111111";
const CLAUDE: &str = "/opt/tools/claude";
const PROFILE: &str = "fake-profile-1";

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

fn session(host: &AgentHost, cwd: &Path) -> String {
    let req = StartRequest {
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: Some(PROFILE.to_string()),
        agent_id: None,
    };
    let key = host.start(req, Path::new(CLAUDE), None).unwrap();
    wait_until(|| state(host, &key) == "ready");
    key
}

fn live(host: &AgentHost, key: &str) -> LiveSession {
    host.list().into_iter().find(|s| s.key == key).unwrap()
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

fn prompted(host: &AgentHost, events: &Events, key: &str, uuid: &str) {
    let ends = kind_count(events, key, "turnEnd");
    send(host, key, "hello", uuid);
    wait_until(|| kind_count(events, key, "turnEnd") > ends && state(host, key) == "ready");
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

fn fork(host: &AgentHost, key: &str, rewind: bool, consent: &Recorder) -> ForkAnswer {
    host.fork(key, FIRST, rewind, consent, Path::new(CLAUDE), None)
        .unwrap()
}

fn forked(answer: ForkAnswer) -> (LiveSession, Option<RewindAnswer>) {
    match answer {
        ForkAnswer::Forked { session, rewound } => (session, rewound),
        other => panic!("not forked: {other:?}"),
    }
}

#[test]
fn fork_starts_a_resumed_session() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[]);
    let key = session(&host, work.path());
    prompted(&host, &events, &key, FIRST);
    let original = live(&host, &key);

    let consent = Recorder::new(true);
    let (new, rewound) = forked(fork(&host, &key, false, &consent));
    assert_eq!(rewound, None);
    assert_ne!(new.key, key);
    assert_eq!(new.resume_id.as_deref(), Some("fake-fork-0001"));
    assert_eq!(new.cwd, original.cwd);
    assert_eq!(new.profile_id.as_deref(), Some(PROFILE));
    assert_eq!(new.permission_mode, None);
    assert!(consent.seen().is_empty());

    let seen = calls(&events, &key, "session/fork");
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0]["uuid"], FIRST);
    assert!(calls(&events, &key, "session/rewindFiles").is_empty());

    wait_until(|| live(&host, &new.key).agent_session_id.as_deref() == Some("fake-fork-0001"));
    assert_eq!(host.list().len(), 2);
    host.shutdown();
}

#[test]
fn fork_of_the_first_message_starts_fresh() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[("FAKE_FORK_ID", "none")]);
    let key = session(&host, work.path());
    prompted(&host, &events, &key, FIRST);

    let (new, _) = forked(fork(&host, &key, false, &Recorder::new(true)));
    assert_eq!(new.resume_id, None);
    assert_eq!(new.profile_id.as_deref(), Some(PROFILE));
    let fresh = format!("agent-{}", new.key);
    wait_until(|| live(&host, &new.key).agent_session_id.as_deref() == Some(fresh.as_str()));
    host.shutdown();
}

fn entry(seq: u64, event: Value) -> Value {
    json!({ "seq": seq, "event": event })
}

fn reported(modes: &[(&str, &str)]) -> Vec<Value> {
    modes
        .iter()
        .enumerate()
        .map(|(i, (kind, mode))| match *kind {
            "ready" => entry(
                i as u64 + 1,
                json!({ "kind": "ready", "agentSessionId": "agent-fake", "permissionMode": mode }),
            ),
            _ => entry(i as u64 + 1, json!({ "kind": "modeChanged", "mode": mode })),
        })
        .collect()
}

#[test]
fn fork_never_widens_the_mode() {
    let to_accept = reported(&[("ready", "plan"), ("modeChanged", "acceptEdits")]);
    let mut with_prompt = to_accept.clone();
    with_prompt.push(entry(3, json!({ "kind": "userPrompt", "text": "hello" })));
    let cases: Vec<(Vec<Value>, Option<&str>, Option<&str>)> = vec![
        (to_accept.clone(), Some("plan"), Some("acceptEdits")),
        (with_prompt, Some("plan"), Some("acceptEdits")),
        (to_accept, None, None),
        (
            reported(&[("ready", "plan"), ("modeChanged", "bypassPermissions")]),
            Some("plan"),
            Some("plan"),
        ),
        (
            reported(&[("ready", "bypassPermissions")]),
            Some("default"),
            Some("default"),
        ),
        (
            reported(&[("ready", "default"), ("modeChanged", "fakeUnknownMode")]),
            Some("acceptEdits"),
            Some("acceptEdits"),
        ),
        (
            reported(&[("modeChanged", "acceptEdits"), ("modeChanged", "plan")]),
            Some("default"),
            Some("plan"),
        ),
        (
            reported(&[("modeChanged", "plan"), ("ready", "acceptEdits")]),
            Some("default"),
            Some("acceptEdits"),
        ),
        (vec![], Some("plan"), Some("plan")),
        (reported(&[("ready", "bypassPermissions")]), None, None),
    ];
    for (history, started, want) in cases {
        let got = fork_mode(&history, started);
        assert_eq!(got.as_deref(), want, "{history:?} started {started:?}");
        assert_ne!(got.as_deref(), Some("bypassPermissions"));
    }
}

#[test]
fn fork_and_rewind_cancel_forks_nothing() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[]);
    let key = session(&host, work.path());
    prompted(&host, &events, &key, FIRST);

    let consent = Recorder::new(false);
    assert_eq!(fork(&host, &key, true, &consent), ForkAnswer::Cancelled);
    assert_eq!(consent.seen().len(), 1);
    assert!(matches!(
        consent.seen()[0],
        ConsentRequest::RewindFiles { .. }
    ));
    let runs = calls(&events, &key, "session/rewindFiles");
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0]["dryRun"], true);
    assert!(calls(&events, &key, "session/fork").is_empty());
    assert_eq!(host.list().len(), 1);
    host.shutdown();
}

#[test]
fn fork_and_rewind_with_nothing_to_rewind_forks() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[("FAKE_REWIND", "empty")]);
    let key = session(&host, work.path());
    prompted(&host, &events, &key, FIRST);

    let consent = Recorder::new(true);
    let (new, rewound) = forked(fork(&host, &key, true, &consent));
    assert_eq!(rewound, None);
    assert_eq!(new.resume_id.as_deref(), Some("fake-fork-0001"));
    assert!(consent.seen().is_empty());
    assert_eq!(calls(&events, &key, "session/fork").len(), 1);
    assert_eq!(host.list().len(), 2);
    host.shutdown();
}

#[test]
fn fork_needs_an_idle_session() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[]);
    let key = session(&host, work.path());

    send(&host, &key, "wait", FIRST);
    let consent = Recorder::new(true);
    assert_eq!(
        fork(&host, &key, false, &consent),
        ForkAnswer::Unavailable {
            reason: "Stop the agent first".to_string()
        }
    );
    assert!(calls(&events, &key, "session/fork").is_empty());
    assert_eq!(host.list().len(), 1);
    host.shutdown();
}
