use std::path::{Path, PathBuf};
use std::time::Duration;

use peroun_lib::{AgentHost, SidecarSpec, StartRequest};

fn find_node() -> PathBuf {
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    let path = std::env::var_os("PATH").expect("PATH is not set; cannot locate node");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|c| c.is_file())
        .expect("node not found on PATH; install Node.js to run these tests")
}

fn host() -> AgentHost {
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar.mjs"),
        env: vec![],
    };
    AgentHost::new(spec, |_, _| {}).with_request_timeout(Duration::from_secs(5))
}

fn start(host: &AgentHost, cwd: &Path, mode: Option<&str>) -> String {
    let req = StartRequest {
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: mode.map(str::to_string),
        profile_id: None,
        agent_id: None,
    };
    host.start(req, Path::new("/opt/tools/claude"), None)
        .unwrap()
}

#[test]
fn live_list_keeps_the_requested_mode() {
    let work = tempfile::tempdir().unwrap();
    let host = host();
    let plan = start(&host, work.path(), Some("plan"));
    let settings = start(&host, work.path(), None);

    let list = host.list();
    let of = |key: &str| list.iter().find(|s| s.key == key).unwrap().clone();
    assert_eq!(of(&plan).permission_mode.as_deref(), Some("plan"));
    assert_eq!(of(&settings).permission_mode, None);

    let json = serde_json::to_value(of(&plan)).unwrap();
    assert_eq!(json["permissionMode"], "plan");
    let json = serde_json::to_value(of(&settings)).unwrap();
    assert!(json["permissionMode"].is_null(), "{json}");

    host.close(&plan).unwrap();
    host.close(&settings).unwrap();
}

#[test]
fn the_requested_mode_outlives_the_session_closing() {
    let work = tempfile::tempdir().unwrap();
    let host = host();
    let key = start(&host, work.path(), Some("default"));
    host.close(&key).unwrap();
    let closed = || {
        host.list()
            .into_iter()
            .find(|s| s.key == key && s.state == "closed")
    };
    let end = std::time::Instant::now() + Duration::from_secs(10);
    while closed().is_none() && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    let live = closed().expect("the session never closed");
    assert_eq!(live.permission_mode.as_deref(), Some("default"));
}
