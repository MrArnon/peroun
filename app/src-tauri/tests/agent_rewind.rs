use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::{
    AgentHost, Consent, ConsentRequest, PromptInput, RewindAnswer, SHOWN_FILES, SidecarSpec,
    StartRequest, consent_text, rewind_body,
};
use serde_json::Value;

type Events = Arc<Mutex<Vec<Value>>>;

const FIRST: &str = "11111111-1111-4111-8111-111111111111";
const NEVER: &str = "22222222-2222-4222-8222-222222222222";

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn host(env: &[(&str, &str)]) -> (AgentHost, Events) {
    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar.mjs"),
        env: env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    };
    let host = AgentHost::new(spec, move |name, payload| {
        if name == "agent-event" {
            sink.lock().unwrap().push(payload);
        }
    })
    .with_request_timeout(Duration::from_secs(5));
    (host, events)
}

struct Recorder {
    answer: bool,
    seen: Mutex<Vec<ConsentRequest>>,
}

impl Recorder {
    fn new(answer: bool) -> Self {
        Self {
            answer,
            seen: Mutex::new(Vec::new()),
        }
    }

    fn seen(&self) -> Vec<ConsentRequest> {
        self.seen.lock().unwrap().clone()
    }
}

impl Consent for Recorder {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        self.seen.lock().unwrap().push(request.clone());
        self.answer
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

fn session(host: &AgentHost, cwd: &Path, resume: Option<&str>) -> String {
    let req = StartRequest {
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: resume.map(str::to_string),
        permission_mode: None,
        profile_id: None,
        agent_id: None,
    };
    let key = host
        .start(req, Path::new("/opt/tools/claude"), None)
        .unwrap();
    wait_until(|| state(host, &key) == "ready");
    key
}

fn kind_count(events: &Events, key: &str, kind: &str) -> usize {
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

fn prompted(host: &AgentHost, events: &Events, key: &str, uuid: &str) {
    let ends = kind_count(events, key, "turnEnd");
    send(host, key, "hello", uuid);
    wait_until(|| kind_count(events, key, "turnEnd") > ends && state(host, key) == "ready");
}

fn notices(events: &Events, key: &str) -> Vec<String> {
    events
        .lock()
        .unwrap()
        .iter()
        .filter(|p| p["sessionKey"] == key && p["event"]["kind"] == "notice")
        .filter_map(|p| p["event"]["text"].as_str().map(str::to_string))
        .collect()
}

fn calls(events: &Events, key: &str, method: &str) -> Vec<Value> {
    std::thread::sleep(Duration::from_millis(150));
    notices(events, key)
        .iter()
        .filter_map(|t| t.strip_prefix("call "))
        .map(|j| serde_json::from_str::<Value>(j).unwrap())
        .filter(|c| c["method"] == method)
        .map(|c| c["params"].clone())
        .collect()
}

fn unavailable(reason: &str) -> Result<RewindAnswer, String> {
    Ok(RewindAnswer::Unavailable {
        reason: reason.to_string(),
    })
}

fn outside() -> String {
    if cfg!(windows) {
        std::path::absolute(r"\elsewhere\gamma.txt")
            .unwrap()
            .to_string_lossy()
            .into_owned()
    } else {
        "/elsewhere/gamma.txt".to_string()
    }
}

fn with_alpha(dir: &Path) {
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/alpha.ts"), "export const alpha = 1;\n").unwrap();
}

fn rewind_files_of(request: &ConsentRequest) -> (Vec<String>, u64, u64) {
    match request {
        ConsentRequest::RewindFiles {
            files,
            insertions,
            deletions,
            ..
        } => (files.clone(), *insertions, *deletions),
        other => panic!("unexpected consent request: {other:?}"),
    }
}

#[test]
fn cancel_rewinds_nothing() {
    let work = tempfile::tempdir().unwrap();
    with_alpha(work.path());
    let (host, events) = host(&[]);
    let key = session(&host, work.path(), None);
    prompted(&host, &events, &key, FIRST);

    let consent = Recorder::new(false);
    assert_eq!(
        host.rewind_files(&key, FIRST, &consent),
        Ok(RewindAnswer::Cancelled)
    );
    assert_eq!(consent.seen().len(), 1);
    let seen = calls(&events, &key, "session/rewindFiles");
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0]["uuid"], FIRST);
    assert_eq!(seen[0]["dryRun"], true);
    host.shutdown();
}

#[test]
fn consent_lists_the_core_dry_run() {
    let work = tempfile::tempdir().unwrap();
    with_alpha(work.path());
    let (host, events) = host(&[]);
    let key = session(&host, work.path(), None);
    prompted(&host, &events, &key, FIRST);

    let consent = Recorder::new(false);
    host.rewind_files(&key, FIRST, &consent).unwrap();
    assert_eq!(
        consent.seen(),
        vec![ConsentRequest::RewindFiles {
            files: vec!["src/alpha.ts".to_string(), outside()],
            total: 2,
            insertions: 12,
            deletions: 40,
        }]
    );

    let files: Vec<String> = ["src/alpha.ts", "notes/beta.md", "/elsewhere/gamma.txt"]
        .map(str::to_string)
        .to_vec();
    let body = rewind_body(&files, 3, 12, 40);
    assert_eq!(
        body,
        "Files go back to how they were before this message. 3 files will change (+12 \u{2212}40):\n\
         src/alpha.ts\n\
         notes/beta.md\n\
         /elsewhere/gamma.txt\n\
         Files created after it are deleted. The conversation stays as it is."
    );
    let (title, shown, ok) = consent_text(&ConsentRequest::RewindFiles {
        files: files.clone(),
        total: 3,
        insertions: 12,
        deletions: 40,
    });
    assert_eq!(title.to_string(), "Rewind files?");
    assert_eq!(shown.to_string(), body);
    assert_eq!(ok.to_string(), "Rewind");

    let one = rewind_body(&["src/alpha.ts".to_string()], 1, 1, 0);
    assert!(
        one.contains(" 1 file will change (+1 \u{2212}0):\n"),
        "{one}"
    );
    host.shutdown();
}

#[test]
fn rewind_reports_and_records_a_notice() {
    let work = tempfile::tempdir().unwrap();
    with_alpha(work.path());
    let (host, events) = host(&[]);
    let key = session(&host, work.path(), None);
    prompted(&host, &events, &key, FIRST);

    let consent = Recorder::new(true);
    let answer = host.rewind_files(&key, FIRST, &consent).unwrap();
    let RewindAnswer::Rewound {
        files_changed,
        skipped,
        ..
    } = answer
    else {
        panic!("not rewound: {answer:?}");
    };
    assert_eq!(files_changed.len(), 2, "{files_changed:?}");
    assert!(files_changed[0].ends_with("alpha.ts"), "{files_changed:?}");
    assert!(files_changed[1].ends_with("gamma.txt"), "{files_changed:?}");
    assert_eq!(skipped, 0);

    let runs: Vec<Value> = calls(&events, &key, "session/rewindFiles")
        .iter()
        .map(|p| p["dryRun"].clone())
        .collect();
    assert_eq!(runs, vec![Value::Bool(true), Value::Bool(false)]);
    for p in calls(&events, &key, "session/rewindFiles") {
        assert_eq!(p["uuid"], FIRST);
    }

    let want = "Files rewound: 2 files";
    assert!(
        notices(&events, &key).iter().any(|t| t == want),
        "{:?}",
        notices(&events, &key)
    );
    let history = host.history(&key).unwrap();
    assert!(
        history
            .iter()
            .any(|e| e["event"]["kind"] == "notice" && e["event"]["text"] == want),
        "{history:?}"
    );
    host.shutdown();
}

#[test]
fn skipped_files_are_said() {
    let work = tempfile::tempdir().unwrap();
    with_alpha(work.path());
    let (host, events) = host(&[("FAKE_REWIND", "skip")]);
    let key = session(&host, work.path(), None);
    prompted(&host, &events, &key, FIRST);

    let answer = host
        .rewind_files(&key, FIRST, &Recorder::new(true))
        .unwrap();
    assert!(
        matches!(answer, RewindAnswer::Rewound { skipped: 2, .. }),
        "{answer:?}"
    );
    let all = notices(&events, &key);
    let notice = all
        .iter()
        .find(|t| t.starts_with("Files rewound: 2 files"))
        .unwrap_or_else(|| panic!("no rewind notice: {all:?}"));
    assert!(
        notice.ends_with("2 files were left as they are."),
        "{notice}"
    );
    host.shutdown();
}

#[test]
fn rewind_needs_an_idle_open_session() {
    let work = tempfile::tempdir().unwrap();
    with_alpha(work.path());
    let (host, events) = host(&[]);
    let key = session(&host, work.path(), None);

    send(&host, &key, "wait", FIRST);
    let consent = Recorder::new(true);
    assert_eq!(
        host.rewind_files(&key, FIRST, &consent),
        unavailable("Stop the agent first")
    );
    wait_until(|| kind_count(&events, &key, "turnEnd") == 1 && state(&host, &key) == "ready");

    host.close(&key).unwrap();
    wait_until(|| state(&host, &key) == "closed");
    assert_eq!(
        host.rewind_files(&key, FIRST, &consent),
        unavailable("Restart the session first")
    );
    assert!(consent.seen().is_empty());
    assert!(calls(&events, &key, "session/rewindFiles").is_empty());
    host.shutdown();
}

#[test]
fn rewind_needs_a_message_of_this_session() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[]);
    let key = session(&host, work.path(), None);
    prompted(&host, &events, &key, FIRST);

    let consent = Recorder::new(true);
    assert_eq!(
        host.rewind_files(&key, NEVER, &consent),
        unavailable("This message cannot be rewound")
    );
    assert!(consent.seen().is_empty());
    assert!(calls(&events, &key, "session/rewindFiles").is_empty());
    host.shutdown();
}

#[test]
fn resumed_session_rewinds_earlier_messages() {
    let work = tempfile::tempdir().unwrap();
    with_alpha(work.path());
    let (host, events) = host(&[]);
    let key = session(&host, work.path(), Some("fake-resume-0001"));

    let consent = Recorder::new(false);
    assert_eq!(
        host.rewind_files(&key, NEVER, &consent),
        Ok(RewindAnswer::Cancelled)
    );
    let seen = calls(&events, &key, "session/rewindFiles");
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0]["uuid"], NEVER);
    assert_eq!(seen[0]["dryRun"], true);

    for bad in ["not-a-message-id", "22222222-2222-1222-8222-222222222222"] {
        assert_eq!(
            host.rewind_files(&key, bad, &consent),
            unavailable("This message cannot be rewound"),
            "{bad}"
        );
    }
    assert_eq!(calls(&events, &key, "session/rewindFiles").len(), 1);
    assert_eq!(consent.seen().len(), 1);
    host.shutdown();
}

#[cfg(unix)]
#[test]
fn paths_are_relative_to_the_canonical_folder() {
    let root = tempfile::tempdir().unwrap();
    let real = root.path().join("real");
    with_alpha(&real);
    let link = root.path().join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let (host, events) = host(&[]);
    let key = session(&host, &link, None);
    prompted(&host, &events, &key, FIRST);

    let consent = Recorder::new(false);
    assert_eq!(
        host.rewind_files(&key, FIRST, &consent),
        Ok(RewindAnswer::Cancelled)
    );
    let seen = consent.seen();
    assert_eq!(seen.len(), 1);
    let (files, _, _) = rewind_files_of(&seen[0]);
    assert_eq!(files, vec!["src/alpha.ts".to_string(), outside()]);
    host.shutdown();
}

#[test]
fn nothing_to_rewind_asks_nothing() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[("FAKE_REWIND", "empty")]);
    let key = session(&host, work.path(), None);
    prompted(&host, &events, &key, FIRST);

    let consent = Recorder::new(true);
    let answer = host.rewind_files(&key, FIRST, &consent).unwrap();
    let RewindAnswer::Unavailable { reason } = answer else {
        panic!("not unavailable: {answer:?}");
    };
    assert_eq!(
        reason.trim_end_matches('.'),
        "No files changed since this message"
    );
    assert!(consent.seen().is_empty());
    assert_eq!(calls(&events, &key, "session/rewindFiles").len(), 1);
    host.shutdown();
}

#[test]
fn dry_run_refusal_is_unavailable() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[("FAKE_REWIND", "refuse")]);
    let key = session(&host, work.path(), None);
    prompted(&host, &events, &key, FIRST);

    let consent = Recorder::new(true);
    let answer = host.rewind_files(&key, FIRST, &consent).unwrap();
    let RewindAnswer::Unavailable { reason } = answer else {
        panic!("not unavailable: {answer:?}");
    };
    assert!(reason.contains("no checkpoint"), "{reason:?}");
    assert!(!reason.contains('\u{1b}'), "{reason:?}");
    assert!(!reason.contains("[31m"), "{reason:?}");
    assert!(consent.seen().is_empty());
    let seen = calls(&events, &key, "session/rewindFiles");
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0]["dryRun"], true);
    host.shutdown();
}

#[test]
fn long_file_lists_are_cut() {
    assert_eq!(SHOWN_FILES, 15);
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[("FAKE_REWIND", "many")]);
    let key = session(&host, work.path(), None);
    prompted(&host, &events, &key, FIRST);

    let consent = Recorder::new(false);
    assert_eq!(
        host.rewind_files(&key, FIRST, &consent),
        Ok(RewindAnswer::Cancelled)
    );
    let seen = consent.seen();
    assert_eq!(seen.len(), 1);
    let (files, insertions, deletions) = rewind_files_of(&seen[0]);
    assert_eq!(files.len(), 40);
    assert_eq!(files[0], "src/file-01.ts");

    let (_, body, _) = consent_text(&seen[0]);
    let body = body.to_string();
    assert_eq!(
        body,
        rewind_body(&files, files.len(), insertions, deletions)
    );
    let lines: Vec<&str> = body.lines().collect();
    let shown: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| l.starts_with("src/file-"))
        .collect();
    assert_eq!(shown.len(), 15, "{body}");
    assert_eq!(shown[0], "src/file-01.ts");
    assert_eq!(shown[14], "src/file-15.ts");
    assert!(lines.contains(&"and 25 more"), "{body}");
    assert!(
        body.contains("40 files will change (+12 \u{2212}40):"),
        "{body}"
    );
    host.shutdown();
}

const SECOND: &str = "33333333-3333-4333-8333-333333333333";

#[test]
fn a_capped_file_list_still_counts_every_file() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host(&[("FAKE_REWIND", "capped")]);
    let key = session(&host, work.path(), None);
    prompted(&host, &events, &key, FIRST);

    let consent = Recorder::new(true);
    let done = host.rewind_files(&key, FIRST, &consent).unwrap();
    assert!(matches!(done, RewindAnswer::Rewound { .. }), "{done:?}");
    let seen = consent.seen();
    let ConsentRequest::RewindFiles { files, total, .. } = &seen[0] else {
        panic!("unexpected consent request: {seen:?}");
    };
    assert_eq!((files.len(), *total), (200, 350));
    let (_, body, _) = consent_text(&seen[0]);
    let body = body.to_string();
    assert!(body.contains(" 350 files will change "), "{body}");
    assert!(body.lines().any(|l| l == "and 335 more"), "{body}");
    assert_eq!(
        rewind_body(&files[..3], 2, 0, 0).lines().nth(4),
        Some("Files created after it are deleted. The conversation stays as it is.")
    );
    let want = "Files rewound: 350 files";
    assert!(
        notices(&events, &key).iter().any(|t| t == want),
        "{:?}",
        notices(&events, &key)
    );
    host.shutdown();
}

type Tried = (Result<(), String>, Result<RewindAnswer, String>);

// Tries a prompt and a second rewind while the consent dialog is open.
struct WhileAsked<'a> {
    host: &'a AgentHost,
    key: &'a str,
    answer: bool,
    tried: Mutex<Vec<Tried>>,
}

impl Consent for WhileAsked<'_> {
    fn confirm(&self, _: &ConsentRequest) -> bool {
        let prompt = self.host.prompt_with(
            self.key,
            PromptInput {
                text: "meanwhile".to_string(),
                uuid: Some(SECOND.to_string()),
                images: vec![],
            },
        );
        let again = self
            .host
            .rewind_files(self.key, FIRST, &Recorder::new(true));
        self.tried.lock().unwrap().push((prompt, again));
        self.answer
    }
}

#[test]
fn rewind_is_exclusive_until_it_ends() {
    let work = tempfile::tempdir().unwrap();
    with_alpha(work.path());
    let (host, events) = host(&[]);
    let key = session(&host, work.path(), None);
    prompted(&host, &events, &key, FIRST);

    for answer in [false, true] {
        let consent = WhileAsked {
            host: &host,
            key: &key,
            answer,
            tried: Mutex::new(Vec::new()),
        };
        let done = host.rewind_files(&key, FIRST, &consent).unwrap();
        assert_eq!(
            matches!(done, RewindAnswer::Rewound { .. }),
            answer,
            "{done:?}"
        );
        let tried = consent.tried.into_inner().unwrap();
        assert_eq!(tried.len(), 1);
        assert_eq!(
            tried[0].0,
            Err("Wait for the files to be rewound.".to_string())
        );
        assert_eq!(tried[0].1, unavailable("Stop the agent first"));
        assert_eq!(state(&host, &key), "ready");
    }
    let runs: Vec<Value> = calls(&events, &key, "session/rewindFiles")
        .iter()
        .map(|p| p["dryRun"].clone())
        .collect();
    assert_eq!(
        runs,
        [Value::Bool(true), Value::Bool(true), Value::Bool(false)]
    );

    prompted(&host, &events, &key, SECOND);
    host.shutdown();
}
