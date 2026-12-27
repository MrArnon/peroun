use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_lib::{AgentHost, PromptInput, SidecarSpec, StartRequest};
use serde_json::{Value, json};

type Events = Arc<Mutex<Vec<Value>>>;

const WAIT: Duration = Duration::from_secs(10);
const UUID: &str = "12345678-1234-4abc-8def-1234567890ab";
const TINY_PNG: &[u8] = &[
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
    wait_ready(host, &key);
    key
}

fn wait_until(mut f: impl FnMut() -> bool) {
    let end = Instant::now() + WAIT;
    while Instant::now() < end {
        if f() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out");
}

fn wait_ready(host: &AgentHost, key: &str) {
    wait_until(|| {
        host.list()
            .iter()
            .any(|s| s.key == key && s.state == "ready")
    });
}

// The fake sidecar echoes each prompt's params as a notice `prompt <json>`.
fn prompts_seen(events: &Events, key: &str) -> Vec<Value> {
    events
        .lock()
        .unwrap()
        .iter()
        .filter(|p| p["sessionKey"] == key && p["event"]["kind"] == "notice")
        .filter_map(|p| {
            p["event"]["text"]
                .as_str()?
                .strip_prefix("prompt ")
                .map(str::to_owned)
        })
        .map(|body| serde_json::from_str(&body).unwrap())
        .collect()
}

fn wait_prompts(events: &Events, key: &str, count: usize) -> Vec<Value> {
    wait_until(|| prompts_seen(events, key).len() >= count);
    prompts_seen(events, key)
}

fn with_image(text: &str, uuid: Option<&str>) -> PromptInput {
    PromptInput {
        text: text.to_string(),
        uuid: uuid.map(str::to_owned),
        images: vec![("pasted image".to_string(), "image/png", TINY_PNG.to_vec())],
    }
}

fn text_only(text: &str, uuid: Option<&str>) -> PromptInput {
    PromptInput {
        text: text.to_string(),
        uuid: uuid.map(str::to_owned),
        images: vec![],
    }
}

#[test]
fn prompt_passes_uuid_and_images() {
    let (host, events) = host();
    let dir = tempfile::tempdir().unwrap();
    let key = start(&host, dir.path());
    host.prompt_with(&key, with_image("look at this", Some(UUID)))
        .unwrap();

    let seen = wait_prompts(&events, &key, 1);
    let params = &seen[0];
    assert_eq!(params["sessionKey"], key.as_str());
    assert_eq!(params["text"], "look at this");
    assert_eq!(params["uuid"], UUID);
    let images = params["images"].as_array().expect("images are sent");
    assert_eq!(images.len(), 1, "{params}");
    assert_eq!(images[0]["mediaType"], "image/png");
    assert_eq!(images[0]["data"], json!(STANDARD.encode(TINY_PNG).len()));
    host.shutdown();
}

#[test]
fn history_holds_no_image_data() {
    let (host, events) = host();
    let dir = tempfile::tempdir().unwrap();
    let key = start(&host, dir.path());
    host.prompt_with(&key, with_image("look at this", Some(UUID)))
        .unwrap();
    wait_prompts(&events, &key, 1);
    wait_ready(&host, &key);

    let history = host.history(&key).unwrap();
    let prompt = history
        .iter()
        .map(|e| &e["event"])
        .find(|e| e["kind"] == "userPrompt")
        .expect("the prompt is recorded");
    assert_eq!(prompt["text"], "look at this");
    assert_eq!(prompt["uuid"], UUID);
    assert_eq!(
        prompt["images"],
        json!([{ "name": "pasted image", "mediaType": "image/png", "bytes": TINY_PNG.len() }])
    );
    let encoded = STANDARD.encode(TINY_PNG);
    for entry in &history {
        let text = entry.to_string();
        assert!(!text.contains(&encoded), "{text}");
        assert!(!text.contains("iVBORw0KGgo"), "{text}");
    }
    host.shutdown();
}

#[test]
fn text_only_prompt_is_unchanged() {
    let (host, events) = host();
    let dir = tempfile::tempdir().unwrap();
    let key = start(&host, dir.path());
    host.prompt(&key, "hi").unwrap();

    let seen = wait_prompts(&events, &key, 1);
    assert_eq!(seen[0], json!({ "sessionKey": key, "text": "hi" }));
    host.shutdown();
}

#[test]
fn reused_id_is_refused() {
    let (host, events) = host();
    let dir = tempfile::tempdir().unwrap();
    let a = start(&host, dir.path());
    let b = start(&host, dir.path());

    host.prompt_with(&a, text_only("first", Some(UUID)))
        .unwrap();
    wait_prompts(&events, &a, 1);
    wait_ready(&host, &a);

    let err = host
        .prompt_with(&a, text_only("second", Some(UUID)))
        .unwrap_err();
    assert_eq!(err, "The message id was used already.");

    // Prompts reach the sidecar in order, so a later one shows whether the refused one was sent.
    host.prompt_with(&a, text_only("third", None)).unwrap();
    let texts: Vec<Value> = wait_prompts(&events, &a, 2)
        .iter()
        .map(|p| p["text"].clone())
        .collect();
    assert_eq!(texts, [json!("first"), json!("third")]);

    host.prompt_with(&b, text_only("elsewhere", Some(UUID)))
        .unwrap();
    let seen = wait_prompts(&events, &b, 1);
    assert_eq!(seen[0]["uuid"], UUID);
    host.shutdown();
}
