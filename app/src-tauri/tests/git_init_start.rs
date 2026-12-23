use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use peroun_lib::{AgentHost, AgentStartRequest, SidecarSpec, StartRequest, git_init_notice};
use serde_json::{Value, json};

type Events = Arc<Mutex<Vec<(String, Value)>>>;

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
        script: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fake-sidecar.mjs"),
        env: vec![],
    };
    let host = AgentHost::new(spec, move |n, p| {
        sink.lock().unwrap().push((n.to_string(), p))
    })
    .with_request_timeout(Duration::from_secs(5));
    (host, events)
}

fn request(cwd: &Path) -> StartRequest {
    StartRequest {
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: None,
    }
}

#[test]
fn start_request_defaults_init_git_to_off() {
    let old: AgentStartRequest = serde_json::from_value(json!({ "cwd": "/work/a" })).unwrap();
    assert!(!old.init_git);
    assert_eq!(old.start.cwd, "/work/a");
    let new: AgentStartRequest = serde_json::from_value(json!({
        "cwd": "/work/a", "permissionMode": "plan", "initGit": true
    }))
    .unwrap();
    assert!(new.init_git);
    assert_eq!(new.start.permission_mode.as_deref(), Some("plan"));
}

#[test]
fn turned_off_leaves_the_folder_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path().to_string_lossy().into_owned();
    assert_eq!(git_init_notice(&cwd, false), None);
    assert!(!tmp.path().join(".git").exists());
}

#[test]
fn temporary_folders_and_roots_are_refused_with_a_fixed_reason() {
    let tmp = tempfile::tempdir().unwrap();
    let inner = tmp.path().join("plain");
    std::fs::create_dir(&inner).unwrap();
    let cwd = inner.to_string_lossy().into_owned();

    let notice = git_init_notice(&cwd, true).expect("a notice");
    assert_eq!(
        notice,
        format!("Did not create a git repository in {cwd}: this folder is excluded")
    );
    assert!(!inner.join(".git").exists());

    let root = if cfg!(windows) { "C:\\" } else { "/" };
    let notice = git_init_notice(root, true).expect("a notice");
    assert!(notice.ends_with(": this folder is excluded"), "{notice}");
}

#[test]
fn a_folder_inside_a_work_tree_gets_no_notice() {
    let inside = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    assert_eq!(git_init_notice(&inside.to_string_lossy(), true), None);
}

#[test]
fn the_notice_is_the_first_event_of_the_session() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host();
    let key = host
        .start_with(
            request(work.path()),
            Path::new("/opt/tools/claude"),
            None,
            || Some("Created a git repository in /work/a".to_string()),
        )
        .unwrap();

    let first = &host.history(&key).unwrap()[0];
    assert_eq!(first["event"]["kind"], "notice");
    assert_eq!(
        first["event"]["text"],
        "Created a git repository in /work/a"
    );
    let emitted = events.lock().unwrap().iter().any(|(name, p)| {
        name == "agent-event"
            && p["sessionKey"] == key.as_str()
            && p["event"]["text"] == "Created a git repository in /work/a"
    });
    assert!(emitted);
    host.shutdown();
}

#[test]
fn an_invalid_request_never_runs_the_preparation() {
    let work = tempfile::tempdir().unwrap();
    let (host, _events) = host();
    let mut req = request(work.path());
    req.permission_mode = Some("bypassPermissions".to_string());
    let ran = std::cell::Cell::new(false);
    let result = host.start_with(req, Path::new("/opt/tools/claude"), None, || {
        ran.set(true);
        None
    });
    assert!(result.is_err());
    assert!(!ran.get());
    host.shutdown();
}
