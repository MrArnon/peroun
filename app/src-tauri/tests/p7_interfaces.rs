use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use peroun_lib::agent::host::{KILL_GRACE, SIDECAR_STOP_GRACE};
use peroun_lib::{AgentHost, SidecarSpec, StartRequest};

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

#[test]
fn host_graces_are_named() {
    assert_eq!(SIDECAR_STOP_GRACE, Duration::from_secs(4));
    assert_eq!(KILL_GRACE, Duration::from_secs(2));
}

#[test]
fn quit_waits_for_a_slow_sidecar_stop() {
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path();
    let stopped = work.join("stopped.txt");
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar-slow-stop.mjs"),
        env: vec![
            ("FAKE_STOP_DELAY_MS".to_string(), "2500".to_string()),
            (
                "FAKE_STOPPED_FILE".to_string(),
                stopped.to_string_lossy().into_owned(),
            ),
        ],
    };
    let host = AgentHost::new(spec, |_, _| {});
    let request = StartRequest {
        cwd: work.to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: None,
        agent_id: None,
    };
    let key = host
        .start(request, Path::new("/opt/tools/claude"), None)
        .unwrap();
    let ready = || {
        host.list()
            .iter()
            .any(|s| s.key == key && s.state == "ready")
    };
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end && !ready() {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(ready(), "session {key} never became ready");

    host.shutdown();

    let text = fs::read_to_string(&stopped).unwrap_or_default();
    assert_eq!(
        text, "clean",
        "shutdown returned before the sidecar finished its own stop"
    );
}
