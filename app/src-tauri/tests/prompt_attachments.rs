use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use peroun_lib::{
    AgentHost, AttachError, AttachmentStore, MAX_MESSAGE_IMAGE_BYTES, SidecarSpec, StartRequest,
    send_prompt,
};

const WAIT: Duration = Duration::from_secs(10);
const SHOT_BYTES: usize = 4_500_000;
const PNG_HEAD: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x60, 0x00, 0x00, 0x00,
    0x02, 0x00, 0x01, 0x48, 0xAF, 0xA4, 0x71, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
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

fn wait_state(host: &AgentHost, key: &str, state: &str) {
    let end = Instant::now() + WAIT;
    while Instant::now() < end {
        if host.list().iter().any(|s| s.key == key && s.state == state) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("session never reached {state}");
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
    wait_state(host, &key, "ready");
    key
}

fn shot(len: usize) -> Vec<u8> {
    let mut bytes = PNG_HEAD.to_vec();
    bytes.resize(len, 0);
    bytes
}

fn add_shots(store: &AttachmentStore, key: &str, count: usize, len: usize) -> Vec<String> {
    (0..count)
        .map(|n| {
            store
                .add_image(key, shot(len), &format!("shot-{n}.png"))
                .unwrap()
                .id
        })
        .collect()
}

#[test]
fn three_big_screenshots_are_refused_before_anything_is_taken() {
    let host = host();
    let dir = tempfile::tempdir().unwrap();
    let key = start(&host, dir.path());
    let store = AttachmentStore::default();
    let ids = add_shots(&store, &key, 3, SHOT_BYTES);
    const { assert!(3 * SHOT_BYTES > MAX_MESSAGE_IMAGE_BYTES) };

    let err = send_prompt(&host, &store, &key, "look".into(), None, &ids).unwrap_err();
    assert_eq!(err, AttachError::MessageTooLarge.message());
    assert_eq!(err, "Images up to 11 MB a message.");

    send_prompt(&host, &store, &key, "look".into(), None, &ids[..2]).unwrap();
    assert_eq!(store.take(&key, &ids[..2]), Err(AttachError::Unknown));
    assert_eq!(store.take(&key, &ids[2..]).unwrap().len(), 1);
    host.shutdown();
}

#[test]
fn a_failed_send_keeps_the_attachments() {
    let host = host();
    let dir = tempfile::tempdir().unwrap();
    let key = start(&host, dir.path());
    let store = AttachmentStore::default();
    let file = dir.path().join("notes.txt");
    std::fs::write(&file, "plain words\n").unwrap();
    let mut ids = add_shots(&store, &key, 2, 1000);
    ids.push(store.add_path(&key, &file).unwrap().id);

    host.close(&key).unwrap();
    wait_state(&host, &key, "closed");
    let err = send_prompt(&host, &store, &key, "look".into(), None, &ids).unwrap_err();
    assert_eq!(err, "session is closed");
    assert_eq!(store.take(&key, &ids).unwrap().len(), 3);
    host.shutdown();
}

#[test]
fn a_line_over_the_protocol_limit_fails_at_once_and_keeps_the_attachments() {
    let host = host();
    let dir = tempfile::tempdir().unwrap();
    let key = start(&host, dir.path());
    let store = AttachmentStore::default();
    let ids = add_shots(&store, &key, 2, SHOT_BYTES);
    let text = "w".repeat(5 * 1024 * 1024);

    let began = Instant::now();
    let err = send_prompt(&host, &store, &key, text, None, &ids).unwrap_err();
    assert_eq!(err, "The message is too long to send.");
    assert!(began.elapsed() < Duration::from_secs(3));
    assert_eq!(host.list()[0].state, "ready");
    assert_eq!(store.take(&key, &ids).unwrap().len(), 2);
    host.shutdown();
}
