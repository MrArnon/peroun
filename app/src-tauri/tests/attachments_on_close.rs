use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use peroun_lib::{AgentHost, AttachmentStore, SidecarSpec, StartRequest};

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn png() -> Vec<u8> {
    let mut out = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    out.extend_from_slice(&13u32.to_be_bytes());
    out.extend_from_slice(b"IHDR");
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    out.resize(1024 * 1024, 0);
    out
}

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{what} never happened");
}

#[test]
fn a_closed_session_holds_no_attachments() {
    let work = tempfile::tempdir().unwrap();
    let store = Arc::new(AttachmentStore::default());
    let seen = Arc::clone(&store);
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar.mjs"),
        env: vec![],
    };
    let host = AgentHost::new(spec, move |name, payload| {
        seen.on_agent_event(name, &payload)
    })
    .with_request_timeout(Duration::from_secs(5));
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
    wait_for("ready", || {
        host.list()
            .iter()
            .any(|s| s.key == key && s.state == "ready")
    });
    store.add_image(&key, png(), "shot.png").unwrap();
    store.add_image("s-other", png(), "other.png").unwrap();

    host.close(&key).unwrap();
    wait_for("closed", || {
        host.list()
            .iter()
            .any(|s| s.key == key && s.state == "closed")
    });
    wait_for("release", || store.held_bytes() == 1024 * 1024);
    host.shutdown();
}
