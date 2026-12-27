// The stubs of lane D; its first test author deletes this file.
#![allow(unused_imports)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use peroun_config::{Category, ItemKind, Level};
use peroun_lib::config::notice::*;
use peroun_lib::config::provenance::*;
use peroun_lib::config::types::*;
use peroun_lib::{AgentHost, SidecarSpec, StartRequest};
use serde_json::Value;

const NOT_AVAILABLE: &str = "Not available yet";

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
    let events: Events = Arc::default();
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

fn mentions(events: &Events, text: &str) -> usize {
    events
        .lock()
        .unwrap()
        .iter()
        .filter(|(name, payload)| name.contains(text) || payload.to_string().contains(text))
        .count()
}

fn settle() {
    std::thread::sleep(Duration::from_millis(500));
}

fn written() -> Written {
    Written {
        level: Level::User,
        folder: None,
        kind: ItemKind::Settings,
        categories: vec![
            Category::Permissions,
            Category::Model,
            Category::Instructions,
        ],
    }
}

#[test]
fn lane_d_stubs_answer_not_available() {
    let tmp = tempfile::tempdir().unwrap();
    let work = fs::canonicalize(tmp.path()).unwrap();
    let (host, events) = host();
    match resolve_with(&host, &work) {
        Err(e) => assert_eq!(e, NOT_AVAILABLE),
        Ok(_) => panic!("resolve_with is a stub until lane D"),
    }

    let key = start(&host, &work);
    let live = host.list();
    assert!(live.iter().any(|s| s.key == key));
    settle();
    let before = events.lock().unwrap().len();
    announce_with(&host, &live, &written());
    assert!(reached(&written(), &live).is_empty());
    let reach = reach_of(&written(), &live);
    assert_eq!((reach.sessions, reach.restart), (0, 0));
    assert!(reach.categories.is_empty());
    settle();
    assert_eq!(mentions(&events, "Agent configuration changed"), 0);
    let after: Vec<String> = events.lock().unwrap()[before..]
        .iter()
        .map(|(n, p)| format!("{n} {p}"))
        .collect();
    assert!(
        !after.iter().any(|e| e.contains("\"notice\"")),
        "announce_with posted: {after:?}"
    );
    host.close(&key).unwrap();
}

#[test]
fn post_notice_is_a_stub() {
    let tmp = tempfile::tempdir().unwrap();
    let work = fs::canonicalize(tmp.path()).unwrap();
    let (host, events) = host();
    let key = start(&host, &work);
    settle();
    host.post_notice(&key, "Fake notice text for the stub");
    host.post_notice("k-missing", "Fake notice text for the stub");
    settle();
    assert_eq!(mentions(&events, "Fake notice text for the stub"), 0);
    host.close(&key).unwrap();
}
