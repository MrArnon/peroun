use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use peroun_lib::{
    AgentHost, Consent, ConsentRequest, PromptInput, RewindAnswer, SidecarSpec, StartRequest,
    rewind_body,
};

const FIRST: &str = "11111111-1111-4111-8111-111111111111";

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

struct Grant(Mutex<Vec<ConsentRequest>>);

impl Consent for Grant {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        self.0.lock().unwrap().push(request.clone());
        true
    }
}

fn wait_state(host: &AgentHost, key: &str, want: &str) {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if host.list().iter().any(|s| s.key == key && s.state == want) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{key} never became {want}");
}

#[test]
fn a_dry_run_that_lists_none_of_its_files_still_asks() {
    let work = tempfile::tempdir().unwrap();
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar-unlisted.mjs"),
        env: vec![],
    };
    let host = AgentHost::new(spec, |_, _| {}).with_request_timeout(Duration::from_secs(5));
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
    wait_state(&host, &key, "ready");
    let input = PromptInput {
        text: "hello".to_string(),
        uuid: Some(FIRST.to_string()),
        images: vec![],
    };
    host.prompt_with(&key, input).unwrap();
    wait_state(&host, &key, "ready");
    let consent = Grant(Mutex::new(Vec::new()));
    let answer = host.rewind_files(&key, FIRST, &consent).unwrap();
    host.shutdown();
    assert!(
        matches!(answer, RewindAnswer::Rewound { .. }),
        "not rewound: {answer:?}"
    );
    let asked = consent.0.lock().unwrap();
    let [ConsentRequest::RewindFiles { files, total, .. }] = asked.as_slice() else {
        panic!("unexpected consent: {asked:?}");
    };
    assert!(files.is_empty());
    assert_eq!(*total, 1);
    assert!(rewind_body(files, *total, 12, 40).contains("1 file will change"));
    assert!(rewind_body(files, *total, 12, 40).contains("\nand 1 more"));
}
