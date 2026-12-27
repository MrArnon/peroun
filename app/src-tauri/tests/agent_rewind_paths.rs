use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use peroun_lib::{
    AgentHost, Consent, ConsentRequest, PromptInput, RewindAnswer, SidecarSpec, StartRequest,
};

const FIRST: &str = "11111111-1111-4111-8111-111111111111";

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn host(mode: &str) -> AgentHost {
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar.mjs"),
        env: vec![("FAKE_REWIND".to_string(), mode.to_string())],
    };
    AgentHost::new(spec, |_, _| {}).with_request_timeout(Duration::from_secs(5))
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

/// The answer's files as the consent showed them, whether or not the real run names them.
fn rewound_files(mode: &str) -> (Vec<String>, Vec<String>) {
    let work = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(work.path().join("src")).unwrap();
    std::fs::write(
        work.path().join("src/alpha.ts"),
        "export const alpha = 1;\n",
    )
    .unwrap();
    let host = host(mode);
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
    let RewindAnswer::Rewound { files_changed, .. } = answer else {
        panic!("not rewound: {answer:?}");
    };
    let shown = match consent.0.lock().unwrap().as_slice() {
        [ConsentRequest::RewindFiles { files, .. }] => files.clone(),
        other => panic!("unexpected consent: {other:?}"),
    };
    host.shutdown();
    (files_changed, shown)
}

#[test]
fn rewound_files_match_the_dialog_when_the_real_run_names_none() {
    let (files, shown) = rewound_files("");
    assert_eq!(files, shown);
    assert_eq!(files[0], "src/alpha.ts");
}

#[test]
fn rewound_files_are_relative_when_the_real_run_names_them() {
    let (files, _) = rewound_files("named");
    assert_eq!(files, ["src/alpha.ts"]);
}
