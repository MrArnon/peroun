use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use peroun_cli::command::Scope;
use peroun_cli::run::{Output, RunError, RunSpec};
use peroun_lib::{
    Consent, ConsentRequest, CoreConfig, ErrorCode, ExtEvent, ExtensionsCore, JobError, JobEvent,
    JobState, MarketplaceAction, MarketplaceActionRequest, PluginAction, PluginActionRequest,
    Runner,
};
use serde_json::json;

type Respond = dyn Fn(&RunSpec) -> Result<Output, RunError> + Send + Sync;

struct FakeRunner {
    calls: Mutex<Vec<Vec<String>>>,
    respond: Box<Respond>,
}

impl Runner for FakeRunner {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError> {
        self.calls.lock().unwrap().push(spec.args.clone());
        (self.respond)(spec)
    }
}

struct Yes(Mutex<Vec<ConsentRequest>>);

impl Consent for Yes {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        self.0.lock().unwrap().push(request.clone());
        true
    }
}

struct Harness {
    core: ExtensionsCore,
    runner: Arc<FakeRunner>,
    consent: Arc<Yes>,
    events: Arc<Mutex<Vec<ExtEvent>>>,
    _home: tempfile::TempDir,
}

fn harness(
    program: Option<PathBuf>,
    respond: impl Fn(&RunSpec) -> Result<Output, RunError> + Send + Sync + 'static,
) -> Harness {
    let home = tempfile::tempdir().unwrap();
    let runner = Arc::new(FakeRunner {
        calls: Mutex::new(Vec::new()),
        respond: Box::new(respond),
    });
    let consent = Arc::new(Yes(Mutex::new(Vec::new())));
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let core = ExtensionsCore::new(CoreConfig {
        program,
        home: home.path().to_path_buf(),
        env_extra: vec![],
        runner: Arc::clone(&runner) as Arc<dyn Runner>,
        consent: Arc::clone(&consent) as Arc<dyn Consent>,
        known: Arc::new(Vec::new),
        emit: Arc::new(move |event: ExtEvent| sink.lock().unwrap().push(event)),
        secrets: Arc::new(peroun_secrets::MemoryStore::new()),
        mcp_helper: PathBuf::new(),
        settings_file: PathBuf::new(),
        pick_program: Arc::new(|| None),
        clock: Arc::new(|| 0),
        sessions: Arc::new(Vec::new),
    });
    Harness {
        core,
        runner,
        consent,
        events,
        _home: home,
    }
}

fn agent() -> Option<PathBuf> {
    Some(PathBuf::from("/fake/bin/agent"))
}

fn ok(stdout: &str) -> Result<Output, RunError> {
    Ok(Output {
        code: Some(0),
        stdout: stdout.as_bytes().to_vec(),
        stderr: String::new(),
        stderr_truncated: false,
    })
}

impl Harness {
    fn last(&self, id: &str) -> JobEvent {
        self.core.wait_idle();
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                ExtEvent::Job(job) if job.job_id == id => Some(job.clone()),
                _ => None,
            })
            .next_back()
            .expect("no event")
    }
}

fn request(action: PluginAction, scope: Option<Scope>) -> PluginActionRequest {
    PluginActionRequest {
        action,
        id: "a@m".into(),
        scope,
        folder: None,
    }
}

#[test]
fn at_most_four_reads_at_once() {
    let now = Arc::new(AtomicUsize::new(0));
    let most = Arc::new(AtomicUsize::new(0));
    let (n, m) = (Arc::clone(&now), Arc::clone(&most));
    let h = harness(agent(), move |_| {
        m.fetch_max(n.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(60));
        n.fetch_sub(1, Ordering::SeqCst);
        ok("[]")
    });
    let ids: Vec<String> = (0..9)
        .map(|_| h.core.plugins(None, false).unwrap())
        .collect();
    h.core.wait_idle();
    assert_eq!(most.load(Ordering::SeqCst), 4);
    for id in ids {
        assert_eq!(h.last(&id).state, JobState::Done);
    }
}

#[test]
fn a_panicking_runner_fails_the_job() {
    let h = harness(agent(), |_| panic!("runner broke"));
    let id = h.core.plugins(None, false).unwrap();
    let last = h.last(&id);
    assert_eq!(last.state, JobState::Failed);
    assert_eq!(last.error.unwrap().code, ErrorCode::Failed);
    let next = h.core.marketplaces().unwrap();
    assert_eq!(h.last(&next).state, JobState::Failed);
}

#[test]
fn install_and_uninstall_need_a_scope() {
    let h = harness(agent(), |_| ok("{}"));
    for action in [PluginAction::Install, PluginAction::Uninstall] {
        assert_eq!(
            h.core
                .plugin_action(request(action, None))
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
    }
    let missing = h.core.marketplace_action(MarketplaceActionRequest {
        action: MarketplaceAction::Remove,
        name: None,
        source: None,
    });
    assert_eq!(missing.unwrap_err().code, ErrorCode::InvalidInput);
    assert!(h.runner.calls.lock().unwrap().is_empty());
}

#[test]
fn unparsable_list_is_a_parse_error() {
    let h = harness(agent(), |_| ok("not json"));
    let id = h.core.plugins(None, false).unwrap();
    assert_eq!(
        h.last(&id).error,
        Some(JobError {
            code: ErrorCode::Parse,
            message: "Could not read the agent's answer".into(),
        })
    );
}

#[test]
fn json_line_without_message_is_shown_whole_and_empty_output_is_empty() {
    let h = harness(agent(), |spec| {
        if spec.args.contains(&"uninstall".to_string()) {
            return ok("");
        }
        ok(r#"{"outcome":"ok"}"#)
    });
    let id = h
        .core
        .plugin_action(request(PluginAction::Update, None))
        .unwrap();
    assert_eq!(
        h.last(&id).result,
        Some(json!({"message": r#"{"outcome":"ok"}"#}))
    );
    let id = h
        .core
        .plugin_action(request(PluginAction::Uninstall, Some(Scope::User)))
        .unwrap();
    assert_eq!(h.last(&id).result, Some(json!({"message": ""})));
}

#[test]
fn descriptions_errors_and_sources_redacted() {
    let h = harness(agent(), |spec| {
        if spec.args[1] == "marketplace" {
            return ok(&json!([{
                "name": "m",
                "source": "git",
                "url": "https://u:fake-pass@h.invalid/m.git?token=fake-tok"
            }])
            .to_string());
        }
        ok(&json!([{
            "id": "a@m",
            "scope": "user",
            "enabled": true,
            "description": "line one\nsee https://u:fake-pass@h.invalid/x",
            "errors": ["Bearer fake-bearer-value"]
        }])
        .to_string())
    });
    let id = h.core.plugins(None, false).unwrap();
    let wire = serde_json::to_string(&h.last(&id)).unwrap();
    for secret in ["fake-pass", "fake-bearer-value"] {
        assert!(!wire.contains(secret), "{wire}");
    }
    assert!(
        wire.contains("line one\\nsee https://•••@h.invalid/x"),
        "{wire}"
    );
    let id = h.core.marketplaces().unwrap();
    let wire = serde_json::to_string(&h.last(&id)).unwrap();
    assert!(
        !wire.contains("fake-pass") && !wire.contains("fake-tok"),
        "{wire}"
    );
}

#[test]
fn no_program_fails_jobs_and_terminals() {
    let h = harness(None, |_| ok("[]"));
    let id = h.core.marketplaces().unwrap();
    assert_eq!(h.last(&id).error.unwrap().code, ErrorCode::NotFound);
    assert_eq!(
        h.core.agent_terminal_spec(None, 80, 24).unwrap_err().code,
        ErrorCode::NotFound
    );
    assert!(h.consent.0.lock().unwrap().is_empty());
}

#[test]
fn managed_rows_named_in_the_remove_list() {
    let h = harness(agent(), |spec| {
        if spec.args == ["plugin", "list", "--json"] {
            return ok(&json!([{"id": "a@m", "scope": "managed", "enabled": true}]).to_string());
        }
        ok(r#"{"message":"Removed"}"#)
    });
    let id = h
        .core
        .marketplace_action(MarketplaceActionRequest {
            action: MarketplaceAction::Remove,
            name: Some("m".into()),
            source: None,
        })
        .unwrap();
    assert_eq!(h.last(&id).state, JobState::Done);
    assert_eq!(
        h.consent.0.lock().unwrap().clone(),
        vec![ConsentRequest::RemoveMarketplace {
            name: "m".into(),
            plugins: vec!["a@m: managed settings".into()],
        }]
    );
}
