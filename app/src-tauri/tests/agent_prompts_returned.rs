use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::{
    AgentHost, Consent, ConsentRequest, PromptInput, RewindAnswer, SidecarSpec, StartRequest,
};
use serde_json::Value;

type Events = Arc<Mutex<Vec<Value>>>;

const FIRST: &str = "11111111-1111-4111-8111-111111111111";
const HELD: &str = "33333333-3333-4333-8333-333333333333";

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

struct Decline;

impl Consent for Decline {
    fn confirm(&self, _: &ConsentRequest) -> bool {
        false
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

fn count(events: &Events, key: &str, kind: &str) -> usize {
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

#[test]
fn a_returned_message_leaves_the_session_ready() {
    let work = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(work.path().join("src")).unwrap();
    std::fs::write(
        work.path().join("src/alpha.ts"),
        "export const alpha = 1;\n",
    )
    .unwrap();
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
    wait_until(|| state(&host, &key) == "ready");
    send(&host, &key, "hello", FIRST);
    wait_until(|| count(&events, &key, "turnEnd") == 1 && state(&host, &key) == "ready");

    send(&host, &key, "returned", HELD);
    wait_until(|| count(&events, &key, "promptsReturned") == 1);
    wait_until(|| state(&host, &key) == "ready");
    assert_eq!(
        host.rewind_files(&key, FIRST, &Decline),
        Ok(RewindAnswer::Cancelled)
    );
    host.shutdown();
}
