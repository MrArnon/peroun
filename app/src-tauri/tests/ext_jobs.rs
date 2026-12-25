#![allow(clippy::type_complexity)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use peroun_cli::command::Scope;
use peroun_cli::run::{Output, RunError, RunSpec};
use peroun_lib::{
    ChangedWhat, Consent, ConsentRequest, CoreConfig, ErrorCode, ExtEvent, ExtensionsCore,
    JobError, JobEvent, JobKind, JobState, MarketplaceAction, MarketplaceActionRequest,
    PluginAction, PluginActionRequest, Runner,
};
use serde_json::json;

const PROGRAM: &str = "/fake/bin/agent";

type Respond = dyn Fn(&RunSpec) -> Result<Output, RunError> + Send + Sync;

struct FakeRunner {
    calls: Mutex<Vec<RunSpec>>,
    respond: Box<Respond>,
}

impl Runner for FakeRunner {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError> {
        self.calls.lock().unwrap().push(spec.clone());
        (self.respond)(spec)
    }
}

struct FakeConsent {
    answer: bool,
    seen: Mutex<Vec<ConsentRequest>>,
}

impl Consent for FakeConsent {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        self.seen.lock().unwrap().push(request.clone());
        self.answer
    }
}

struct Options {
    program: Option<PathBuf>,
    consent: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            program: Some(PathBuf::from(PROGRAM)),
            consent: true,
        }
    }
}

struct Harness {
    core: ExtensionsCore,
    runner: Arc<FakeRunner>,
    events: Arc<Mutex<Vec<ExtEvent>>>,
    _home: tempfile::TempDir,
}

impl Harness {
    fn new(
        respond: impl Fn(&RunSpec) -> Result<Output, RunError> + Send + Sync + 'static,
    ) -> Harness {
        Harness::with(Options::default(), respond)
    }

    fn with(
        options: Options,
        respond: impl Fn(&RunSpec) -> Result<Output, RunError> + Send + Sync + 'static,
    ) -> Harness {
        let home = tempfile::tempdir().unwrap();
        let runner = Arc::new(FakeRunner {
            calls: Mutex::new(Vec::new()),
            respond: Box::new(respond),
        });
        let consent = Arc::new(FakeConsent {
            answer: options.consent,
            seen: Mutex::new(Vec::new()),
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let core = ExtensionsCore::new(CoreConfig {
            program: options.program,
            home: home.path().to_path_buf(),
            env_extra: vec![],
            runner: Arc::clone(&runner) as Arc<dyn Runner>,
            consent: consent as Arc<dyn Consent>,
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
            events,
            _home: home,
        }
    }

    fn calls(&self) -> Vec<Vec<String>> {
        let calls = self.runner.calls.lock().unwrap();
        calls.iter().map(|spec| spec.args.clone()).collect()
    }

    fn all(&self) -> Vec<ExtEvent> {
        self.events.lock().unwrap().clone()
    }

    fn job(&self, id: &str) -> Vec<JobEvent> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                ExtEvent::Job(job) if job.job_id == id => Some(job),
                _ => None,
            })
            .collect()
    }

    fn states(&self, id: &str) -> Vec<JobState> {
        self.job(id).into_iter().map(|job| job.state).collect()
    }

    fn last(&self, id: &str) -> JobEvent {
        self.job(id).pop().expect("no event for the job")
    }

    fn changed(&self) -> Vec<ChangedWhat> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                ExtEvent::Changed(changed) => Some(changed.what),
                _ => None,
            })
            .collect()
    }

    fn position(&self, id: &str, state: JobState) -> Option<usize> {
        self.all().iter().position(|event| match event {
            ExtEvent::Job(job) => job.job_id == id && job.state == state,
            _ => false,
        })
    }

    fn changed_positions(&self) -> Vec<usize> {
        self.all()
            .iter()
            .enumerate()
            .filter(|(_, event)| matches!(event, ExtEvent::Changed(_)))
            .map(|(at, _)| at)
            .collect()
    }
}

#[derive(Default)]
struct Gate {
    permits: Mutex<usize>,
    opened: Condvar,
}

impl Gate {
    fn pass(&self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut permits = self.permits.lock().unwrap();
        while *permits == 0 {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            permits = self.opened.wait_timeout(permits, left).unwrap().0;
        }
        *permits -= 1;
    }

    fn release(&self, n: usize) {
        *self.permits.lock().unwrap() += n;
        self.opened.notify_all();
    }
}

fn wait_until(what: &str, cond: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !cond() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn ok(stdout: &str) -> Result<Output, RunError> {
    exit(0, stdout, "")
}

fn exit(code: i32, stdout: &str, stderr: &str) -> Result<Output, RunError> {
    Ok(Output {
        code: Some(code),
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.to_string(),
        stderr_truncated: false,
    })
}

fn is_list(spec: &RunSpec) -> bool {
    spec.args == ["plugin", "list", "--json"]
}

fn add(source: &str) -> MarketplaceActionRequest {
    MarketplaceActionRequest {
        action: MarketplaceAction::Add,
        name: None,
        source: Some(source.to_string()),
    }
}

fn plugin_request(action: PluginAction, id: &str, scope: Option<Scope>) -> PluginActionRequest {
    PluginActionRequest {
        action,
        id: id.to_string(),
        scope,
        folder: None,
    }
}

fn no_brand(text: &str) {
    let lower = text.to_lowercase();
    for brand in ["claude", "anthropic"] {
        assert!(!lower.contains(brand), "brand name in {text:?}");
    }
}

#[test]
fn job_events_in_order() {
    let h = Harness::new(|_| ok("[]"));

    let first = h.core.plugins(None, false).unwrap();
    assert_eq!(first, "job-1");
    h.core.wait_idle();

    let events = h.job("job-1");
    assert_eq!(
        h.states("job-1"),
        vec![JobState::Queued, JobState::Running, JobState::Done]
    );
    assert!(events.iter().all(|job| job.kind == JobKind::Plugins));
    assert!(
        events[..2]
            .iter()
            .all(|job| job.result.is_none() && job.error.is_none())
    );
    let done = events.last().unwrap();
    assert!(done.result.is_some());
    assert_eq!(done.error, None);

    let wire = serde_json::to_value(done).unwrap();
    assert_eq!(wire["jobId"], "job-1");
    assert_eq!(wire["kind"], "plugins");
    assert_eq!(wire["state"], "done");

    let second = h.core.plugins(None, false).unwrap();
    assert_eq!(second, "job-2");
    h.core.wait_idle();
    assert_eq!(
        h.states("job-2"),
        vec![JobState::Queued, JobState::Running, JobState::Done]
    );
    assert!(h.changed().is_empty(), "a read reported a change");
}

#[test]
fn writes_run_one_at_a_time() {
    let gate = Arc::new(Gate::default());
    let entered = Arc::new(Mutex::new(Vec::<String>::new()));
    let in_flight = Arc::new(AtomicUsize::new(0));
    let most = Arc::new(AtomicUsize::new(0));

    let (g, e, f, m) = (
        Arc::clone(&gate),
        Arc::clone(&entered),
        Arc::clone(&in_flight),
        Arc::clone(&most),
    );
    let h = Harness::new(move |spec| {
        let now = f.fetch_add(1, Ordering::SeqCst) + 1;
        m.fetch_max(now, Ordering::SeqCst);
        e.lock().unwrap().push(spec.args.join(" "));
        g.pass();
        f.fetch_sub(1, Ordering::SeqCst);
        ok(r#"{"outcome":"ok","message":"Added"}"#)
    });

    let first = h.core.marketplace_action(add("./first")).unwrap();
    let second = h.core.marketplace_action(add("./second")).unwrap();

    wait_until("the first write to start", || {
        !entered.lock().unwrap().is_empty()
    });
    thread::sleep(Duration::from_millis(300));
    {
        let started = entered.lock().unwrap();
        assert_eq!(started.len(), 1, "two writes in the runner: {started:?}");
        assert!(started[0].contains("./first"), "{started:?}");
    }
    assert_eq!(h.position(&second, JobState::Running), None);

    gate.release(1);
    wait_until("the second write to start", || {
        entered.lock().unwrap().len() == 2
    });
    gate.release(8);
    h.core.wait_idle();

    assert_eq!(most.load(Ordering::SeqCst), 1);
    assert!(entered.lock().unwrap()[1].contains("./second"));
    let first_done = h
        .position(&first, JobState::Done)
        .expect("first never done");
    let second_running = h
        .position(&second, JobState::Running)
        .expect("second never ran");
    assert!(
        second_running > first_done,
        "second write ran before the first finished"
    );
    assert_eq!(h.last(&second).state, JobState::Done);
}

#[test]
fn reads_run_beside_a_write() {
    let gate = Arc::new(Gate::default());
    let g = Arc::clone(&gate);
    let h = Harness::new(move |spec| {
        if is_list(spec) {
            return ok("[]");
        }
        g.pass();
        ok(r#"{"outcome":"ok","message":"Added"}"#)
    });

    let write = h.core.marketplace_action(add("./slow")).unwrap();
    wait_until("the write to start", || {
        h.position(&write, JobState::Running).is_some()
    });

    let read = h.core.plugins(None, false).unwrap();
    wait_until("the read to finish beside the write", || {
        h.position(&read, JobState::Done).is_some()
    });
    assert_eq!(h.position(&write, JobState::Done), None);
    assert!(h.position(&read, JobState::Running).is_some());

    gate.release(8);
    h.core.wait_idle();
    assert_eq!(h.last(&write).state, JobState::Done);
}

#[test]
fn errors_use_fixed_phrases() {
    let cases: Vec<(Result<Output, RunError>, ErrorCode, &str)> = vec![
        (
            Err(RunError::NotFound),
            ErrorCode::NotFound,
            "The agent's command-line tool was not found",
        ),
        (
            Err(RunError::Timeout(Duration::from_secs(20))),
            ErrorCode::Timeout,
            "Timed out after 20 seconds",
        ),
        (
            Err(RunError::TooLarge),
            ErrorCode::TooLarge,
            "The output was too large",
        ),
        (
            Err(RunError::Spawn),
            ErrorCode::Spawn,
            "Could not start the agent's command-line tool",
        ),
        (
            exit(1, "", "boom\n"),
            ErrorCode::Failed,
            "The command failed: boom",
        ),
        (exit(1, "", ""), ErrorCode::Failed, "The command failed"),
    ];

    for (answer, code, message) in cases {
        let h = Harness::new(move |_| answer.clone());
        let id = h.core.plugins(None, false).unwrap();
        h.core.wait_idle();
        let last = h.last(&id);
        assert_eq!(last.state, JobState::Failed, "{message}");
        assert_eq!(
            last.error,
            Some(JobError {
                code,
                message: message.to_string(),
            })
        );
        assert_eq!(last.result, None);
        assert_eq!(
            h.states(&id)
                .iter()
                .filter(|s| matches!(s, JobState::Done | JobState::Failed))
                .count(),
            1
        );
        no_brand(message);
    }

    let h = Harness::with(
        Options {
            program: None,
            ..Options::default()
        },
        |_| ok("[]"),
    );
    let not_found = JobError {
        code: ErrorCode::NotFound,
        message: "The agent's command-line tool was not found".to_string(),
    };
    match h.core.plugins(None, false) {
        Ok(id) => {
            h.core.wait_idle();
            let last = h.last(&id);
            assert_eq!(last.state, JobState::Failed);
            assert_eq!(last.error, Some(not_found));
        }
        Err(err) => assert_eq!(err, not_found),
    }
    assert!(h.calls().is_empty(), "ran without a program");
}

#[test]
fn stderr_line_cleaned_in_error() {
    let h = Harness::new(|_| exit(1, "", "\x1b[31mbad\u{202e}\x1b[0m\nmore"));
    let id = h.core.plugins(None, false).unwrap();
    h.core.wait_idle();
    let error = h.last(&id).error.expect("no error");
    assert_eq!(error.code, ErrorCode::Failed);
    assert_eq!(error.message, "The command failed: bad");
}

#[test]
fn changed_event_after_write() {
    let lists = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&lists);
    let h = Harness::new(move |spec| {
        if is_list(spec) {
            let n = seen.fetch_add(1, Ordering::SeqCst);
            return ok(&json!([{"id": "a@m", "scope": "user", "enabled": n > 0}]).to_string());
        }
        ok(r#"{"command":"enable","outcome":"ok","message":"Enabled a"}"#)
    });
    let id = h
        .core
        .plugin_action(plugin_request(
            PluginAction::Enable,
            "a@m",
            Some(Scope::User),
        ))
        .unwrap();
    h.core.wait_idle();
    assert_eq!(h.last(&id).state, JobState::Done);
    assert_eq!(h.changed(), vec![ChangedWhat::Plugins]);
    let done_at = h.position(&id, JobState::Done).unwrap();
    assert!(h.changed_positions().iter().all(|&at| at > done_at));

    let h = Harness::new(|spec| {
        if is_list(spec) {
            return ok(&json!([{"id": "a@m", "scope": "user", "enabled": false}]).to_string());
        }
        exit(1, "", "✘ Failed to enable plugin \"a@m\": refused")
    });
    let id = h
        .core
        .plugin_action(plugin_request(
            PluginAction::Enable,
            "a@m",
            Some(Scope::User),
        ))
        .unwrap();
    h.core.wait_idle();
    assert_eq!(h.last(&id).state, JobState::Failed);
    assert!(h.changed().is_empty(), "a failed write reported a change");

    let h = Harness::new(|spec| {
        if is_list(spec) {
            return ok("[]");
        }
        ok(
            r#"{"command":"marketplace-remove","outcome":"ok","marketplace":"m","message":"Removed"}"#,
        )
    });
    let id = h
        .core
        .marketplace_action(MarketplaceActionRequest {
            action: MarketplaceAction::Remove,
            name: Some("m".to_string()),
            source: None,
        })
        .unwrap();
    h.core.wait_idle();
    assert_eq!(h.last(&id).state, JobState::Done);
    assert_eq!(
        h.changed(),
        vec![ChangedWhat::Marketplaces, ChangedWhat::Plugins]
    );
    let done_at = h.position(&id, JobState::Done).unwrap();
    assert!(h.changed_positions().iter().all(|&at| at > done_at));
}
