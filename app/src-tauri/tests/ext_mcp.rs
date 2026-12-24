use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use peroun_cli::command::Scope;
use peroun_cli::mcp::{MASK, redact_args};
use peroun_cli::run::{Output, RunError, RunSpec};
use peroun_lib::{
    ChangedWhat, Consent, ConsentRequest, CoreConfig, ErrorCode, ExtEvent, ExtensionsCore,
    JobError, JobKind, JobState, McpAddRequest, McpAddServer, Runner, SecretPair,
};
use peroun_secrets::{McpSecrets, SecretStore};
use serde_json::{Value, json};

const SECRET: &str = "fake-token-1234";
const CLOCK: u64 = 1_767_000_000_000;
const WRAPPER_ENTRY: &str = "mcp-0123456789abcdef01234567";
const HELPER_ENTRY: &str = "mcp-89abcdef0123456789abcdef";
const LONG_TOKEN: &str = "abcdefghijklmnop0123456789ABCDEFGH";
const NO_RECORD: &str =
    "Peroun has no record of this server's saved values, so they were left in the keychain.";

type Answer = Arc<dyn Fn(&[String]) -> Result<Output, RunError> + Send + Sync>;
type Log = Arc<Mutex<Vec<String>>>;

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/cli")
        .join(name);
    fs::read_to_string(path).unwrap()
}

fn out(code: i32, stdout: &str, stderr: &str) -> Output {
    Output {
        code: Some(code),
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.to_string(),
        stderr_truncated: false,
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

fn pairs(items: &[(&str, &str)]) -> Vec<SecretPair> {
    items
        .iter()
        .map(|(name, value)| SecretPair {
            name: (*name).to_string(),
            value: (*value).to_string(),
        })
        .collect()
}

fn default_reply(args: &[String]) -> Result<Output, RunError> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["mcp", "add-json", "--scope", scope, name, "-"] => Ok(out(
            0,
            &format!("Added stdio MCP server {name} to {scope} config\n"),
            "",
        )),
        ["mcp", "remove", "--scope", scope, name] => Ok(out(
            0,
            &format!(
                "Removed MCP server {name} from {scope} config\nFile modified: /home/demo/.claude.json\n"
            ),
            "",
        )),
        ["mcp", "list"] => Ok(out(0, &fixture("mcp-list-empty.txt"), "")),
        ["mcp", "get", "demo-wrapper"] => Ok(out(0, &fixture("mcp-get-wrapper.txt"), "")),
        ["mcp", "get", "demo-helper"] => Ok(out(0, &fixture("mcp-get-helper.txt"), "")),
        _ => Ok(out(1, "", "unexpected command")),
    }
}

fn reply_add_json(code: i32, stderr: &'static str) -> Answer {
    Arc::new(move |args: &[String]| {
        if args.get(1).map(String::as_str) == Some("add-json") {
            Ok(out(code, "", stderr))
        } else {
            default_reply(args)
        }
    })
}

struct FakeRunner {
    answer: Answer,
    specs: Mutex<Vec<RunSpec>>,
    log: Log,
}

impl Runner for FakeRunner {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError> {
        self.log
            .lock()
            .unwrap()
            .push(format!("run {}", spec.args.join(" ")));
        self.specs.lock().unwrap().push(spec.clone());
        (self.answer)(&spec.args)
    }
}

struct FakeConsent {
    answer: bool,
    requests: Mutex<Vec<ConsentRequest>>,
    log: Log,
}

impl Consent for FakeConsent {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        let label = match request {
            ConsentRequest::StoreInClear { .. } => "consent storeInClear",
            ConsentRequest::AddProgramServer { .. } => "consent addProgramServer",
            _ => "consent other",
        };
        self.log.lock().unwrap().push(label.to_string());
        self.requests.lock().unwrap().push(request.clone());
        self.answer
    }
}

struct FakeStore {
    map: Mutex<BTreeMap<String, String>>,
    reads: AtomicUsize,
    threads: Mutex<Vec<ThreadId>>,
    log: Log,
}

impl FakeStore {
    fn touch(&self, what: &str) {
        self.log.lock().unwrap().push(format!("store {what}"));
        self.threads
            .lock()
            .unwrap()
            .push(std::thread::current().id());
    }

    fn keys(&self) -> Vec<String> {
        self.map.lock().unwrap().keys().cloned().collect()
    }

    fn secrets(&self, id: &str) -> McpSecrets {
        let raw = self.map.lock().unwrap().get(id).cloned().unwrap();
        serde_json::from_str(&raw).unwrap()
    }
}

impl SecretStore for FakeStore {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        self.touch("get");
        self.reads.fetch_add(1, Ordering::SeqCst);
        Ok(self.map.lock().unwrap().get(id).cloned())
    }

    fn set(&self, id: &str, secret: &str) -> Result<(), String> {
        self.touch("set");
        self.map
            .lock()
            .unwrap()
            .insert(id.to_string(), secret.to_string());
        Ok(())
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        self.touch("delete");
        self.map.lock().unwrap().remove(id);
        Ok(())
    }
}

fn saved(env: &[(&str, &str)], headers: &[(&str, &str)]) -> McpSecrets {
    let map = |items: &[(&str, &str)]| {
        items
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect::<BTreeMap<String, String>>()
    };
    McpSecrets {
        env: map(env),
        headers: map(headers),
    }
}

fn record(
    server: &str,
    scope: &str,
    folder: Option<&str>,
    entry: &str,
    env: &[&str],
    headers: &[&str],
) -> Value {
    json!({
        "server": server,
        "scope": scope,
        "folder": folder,
        "entry": entry,
        "envNames": env,
        "headerNames": headers,
    })
}

struct Setup {
    consent: bool,
    answer: Answer,
    records: fn(&str) -> Vec<Value>,
    entries: Vec<&'static str>,
    sessions: Vec<(&'static str, &'static str)>,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            consent: true,
            answer: Arc::new(default_reply),
            records: |_| Vec::new(),
            entries: Vec::new(),
            sessions: Vec::new(),
        }
    }
}

struct Parts {
    root: tempfile::TempDir,
    home: PathBuf,
    work: PathBuf,
    other: PathBuf,
    program: PathBuf,
    helper: PathBuf,
    settings: PathBuf,
    runner: Arc<FakeRunner>,
    consent: Arc<FakeConsent>,
    store: Arc<FakeStore>,
    events: Arc<Mutex<Vec<ExtEvent>>>,
    log: Log,
    sessions: Vec<(&'static str, &'static str)>,
}

impl Parts {
    fn config(&self) -> CoreConfig {
        let events = Arc::clone(&self.events);
        let known = vec![self.work.clone()];
        let root = self.root.path().to_path_buf();
        let sessions = self.sessions.clone();
        CoreConfig {
            program: Some(self.program.clone()),
            home: self.home.clone(),
            env_extra: Vec::new(),
            runner: self.runner.clone(),
            consent: self.consent.clone(),
            known: Arc::new(move || known.clone()),
            emit: Arc::new(move |event: ExtEvent| events.lock().unwrap().push(event)),
            secrets: self.store.clone(),
            mcp_helper: self.helper.clone(),
            settings_file: self.settings.clone(),
            pick_program: Arc::new(|| None),
            clock: Arc::new(|| CLOCK),
            sessions: Arc::new(move || {
                sessions
                    .iter()
                    .map(|(key, rel)| ((*key).to_string(), root.join(rel)))
                    .collect()
            }),
        }
    }
}

struct Harness {
    core: ExtensionsCore,
    p: Parts,
}

impl Harness {
    fn new(setup: Setup) -> Harness {
        let root = tempfile::tempdir().unwrap();
        let dir = |name: &str| {
            let d = root.path().join(name);
            fs::create_dir_all(&d).unwrap();
            d
        };
        let home = dir("home");
        let work = dir("work");
        let other = dir("other");
        let bin = dir("bin");
        let data = dir("data");
        let program = bin.join("agent");
        fs::write(&program, "").unwrap();
        let helper = bin.join("peroun-mcp-env");
        fs::write(&helper, "").unwrap();
        let log: Log = Arc::new(Mutex::new(Vec::new()));
        let store = Arc::new(FakeStore {
            map: Mutex::new(BTreeMap::new()),
            reads: AtomicUsize::new(0),
            threads: Mutex::new(Vec::new()),
            log: Arc::clone(&log),
        });
        for entry in &setup.entries {
            let value = serde_json::to_string(&saved(&[("FAKE_SECRET", SECRET)], &[])).unwrap();
            store
                .map
                .lock()
                .unwrap()
                .insert((*entry).to_string(), value);
        }
        let p = Parts {
            home,
            work,
            other,
            program,
            helper,
            settings: data.join("extensions.json"),
            runner: Arc::new(FakeRunner {
                answer: setup.answer,
                specs: Mutex::new(Vec::new()),
                log: Arc::clone(&log),
            }),
            consent: Arc::new(FakeConsent {
                answer: setup.consent,
                requests: Mutex::new(Vec::new()),
                log: Arc::clone(&log),
            }),
            store,
            events: Arc::new(Mutex::new(Vec::new())),
            log,
            sessions: setup.sessions,
            root,
        };
        let canon = ExtensionsCore::new(p.config())
            .folders()
            .first()
            .cloned()
            .expect("the known folder is listed");
        let records = (setup.records)(&canon);
        if !records.is_empty() {
            let file = json!({
                "version": 1,
                "intervalMinutes": 0,
                "healthCommands": {},
                "keychainEntries": records,
            });
            fs::write(&p.settings, serde_json::to_string(&file).unwrap()).unwrap();
        }
        let core = ExtensionsCore::new(p.config());
        Harness { core, p }
    }

    fn work(&self) -> String {
        self.p.work.to_string_lossy().into_owned()
    }

    fn wait(&self) {
        self.core.wait_idle();
    }

    fn finished(&self, id: &str) -> Result<Value, JobError> {
        let events = self.p.events.lock().unwrap();
        for event in events.iter().rev() {
            if let ExtEvent::Job(job) = event
                && job.job_id == id
            {
                match job.state {
                    JobState::Done => return Ok(job.result.clone().unwrap_or(Value::Null)),
                    JobState::Failed => return Err(job.error.clone().expect("failed has error")),
                    _ => {}
                }
            }
        }
        panic!("job {id} did not finish");
    }

    fn states(&self, id: &str) -> Vec<&'static str> {
        let events = self.p.events.lock().unwrap();
        events
            .iter()
            .filter_map(|event| match event {
                ExtEvent::Job(job) if job.job_id == id => Some(match job.state {
                    JobState::Queued => "queued",
                    JobState::Running => "running",
                    JobState::Done => "done",
                    JobState::Failed => "failed",
                }),
                _ => None,
            })
            .collect()
    }

    fn is_kind(&self, id: &str, want: fn(&JobKind) -> bool) -> bool {
        let events = self.p.events.lock().unwrap();
        events
            .iter()
            .any(|event| matches!(event, ExtEvent::Job(job) if job.job_id == id && want(&job.kind)))
    }

    fn event_count(&self) -> usize {
        self.p.events.lock().unwrap().len()
    }

    fn mcp_changed_after_done(&self, id: &str) -> bool {
        let events = self.p.events.lock().unwrap();
        let done = events.iter().position(|event| {
            matches!(event, ExtEvent::Job(job) if job.job_id == id && matches!(job.state, JobState::Done))
        });
        match done {
            Some(at) => events[at + 1..].iter().any(
                |event| matches!(event, ExtEvent::Changed(c) if matches!(c.what, ChangedWhat::Mcp)),
            ),
            None => false,
        }
    }

    fn any_changed(&self) -> bool {
        let events = self.p.events.lock().unwrap();
        events
            .iter()
            .any(|event| matches!(event, ExtEvent::Changed(_)))
    }

    fn runs(&self) -> Vec<Vec<String>> {
        let specs = self.p.runner.specs.lock().unwrap();
        specs.iter().map(|s| s.args.clone()).collect()
    }

    fn last_spec(&self) -> RunSpec {
        let specs = self.p.runner.specs.lock().unwrap();
        specs.last().cloned().expect("the runner was called")
    }

    fn stdin_json(&self) -> Value {
        let stdin = self
            .last_spec()
            .stdin
            .expect("add-json gets its JSON on stdin");
        serde_json::from_slice(&stdin).unwrap()
    }

    fn requests(&self) -> Vec<ConsentRequest> {
        self.p.consent.requests.lock().unwrap().clone()
    }

    fn log(&self) -> Vec<String> {
        self.p.log.lock().unwrap().clone()
    }

    fn records(&self) -> Vec<Value> {
        match fs::read_to_string(&self.p.settings) {
            Ok(text) => {
                let file: Value = serde_json::from_str(&text).unwrap();
                file["keychainEntries"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
            }
            Err(_) => Vec::new(),
        }
    }

    fn helper(&self) -> String {
        self.p.helper.to_string_lossy().into_owned()
    }

    fn texts(&self) -> Vec<String> {
        let mut texts = Vec::new();
        for event in self.p.events.lock().unwrap().iter() {
            texts.push(serde_json::to_string(event).unwrap());
            texts.push(format!("{event:?}"));
        }
        for request in self.p.consent.requests.lock().unwrap().iter() {
            texts.push(format!("{request:?}"));
        }
        for spec in self.p.runner.specs.lock().unwrap().iter() {
            texts.push(spec.args.join(" "));
            texts.push(format!("{:?}", spec.env_set));
            if let Some(stdin) = &spec.stdin {
                texts.push(String::from_utf8_lossy(stdin).into_owned());
            }
        }
        if let Ok(text) = fs::read_to_string(&self.p.settings) {
            texts.push(text);
        }
        texts
    }

    fn assert_no_secret(&self) {
        for text in self.texts() {
            assert!(!text.contains(SECRET), "a value leaked: {text}");
            assert!(
                !text.contains("fake-token"),
                "a value fragment leaked: {text}"
            );
        }
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.assert_no_secret();
        }
    }
}

fn stdio(name: &str, command: &str, args: &[&str], env: &[(&str, &str)]) -> McpAddRequest {
    McpAddRequest {
        name: name.to_string(),
        scope: Scope::User,
        folder: None,
        server: McpAddServer::Stdio {
            command: command.to_string(),
            args: strings(args),
            env: pairs(env),
        },
    }
}

fn http(name: &str, url: &str, headers: &[(&str, &str)]) -> McpAddRequest {
    McpAddRequest {
        name: name.to_string(),
        scope: Scope::User,
        folder: None,
        server: McpAddServer::Http {
            url: url.to_string(),
            headers: pairs(headers),
        },
    }
}

fn index_of(log: &[String], prefix: &str) -> Option<usize> {
    log.iter().position(|line| line.starts_with(prefix))
}

fn wait_for(what: &str, ok: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !ok() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn mcp_list_coalesced() {
    let (entered_tx, entered_rx) = channel::<()>();
    let (release_tx, release_rx) = channel::<()>();
    let entered = Mutex::new(entered_tx);
    let release = Mutex::new(release_rx);
    let list = fixture("mcp-list.txt");
    let h = Harness::new(Setup {
        answer: Arc::new(move |args: &[String]| {
            if args == ["mcp", "list"] {
                entered.lock().unwrap().send(()).unwrap();
                release
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(10))
                    .unwrap();
            }
            Ok(out(0, &list, ""))
        }),
        ..Setup::default()
    });
    let folder = h.work();

    let first = h.core.mcp_list(Some(folder.as_str())).unwrap();
    entered_rx.recv_timeout(Duration::from_secs(10)).unwrap();
    wait_for("the running event", || {
        h.states(&first).contains(&"running")
    });
    let before = h.event_count();

    let second = h.core.mcp_list(Some(folder.as_str())).unwrap();
    assert_eq!(second, first);
    assert_eq!(
        h.event_count(),
        before,
        "a coalesced call emits nothing new"
    );

    release_tx.send(()).unwrap();
    h.wait();
    assert_eq!(h.runs(), vec![strings(&["mcp", "list"])]);
    assert_eq!(h.states(&first), ["queued", "running", "done"]);
    assert!(h.is_kind(&first, |k| matches!(k, JobKind::McpList)));
    let result = h.finished(&first).unwrap();
    assert_eq!(result["servers"].as_array().unwrap().len(), 11);
    assert_eq!(result["checkedAtMs"], json!(CLOCK));
    let cwd = h.last_spec().cwd;
    assert_eq!(
        fs::canonicalize(cwd).unwrap(),
        fs::canonicalize(&h.p.work).unwrap()
    );

    release_tx.send(()).unwrap();
    let third = h.core.mcp_list(Some(folder.as_str())).unwrap();
    h.wait();
    assert_ne!(third, first, "a finished list is not reused");
    assert_eq!(h.runs().len(), 2);
}

#[test]
fn add_saves_secret_then_adds_json() {
    let h = Harness::new(Setup::default());

    let invalid = h
        .core
        .mcp_add(stdio("-bad", "node", &["server.mjs"], &[("TOKEN", SECRET)]))
        .unwrap_err();
    assert_eq!(invalid.code, ErrorCode::InvalidInput);
    assert_eq!(h.event_count(), 0);
    assert!(h.runs().is_empty());
    assert!(h.p.store.keys().is_empty());

    let id = h
        .core
        .mcp_add(stdio(
            "demo-add",
            "node",
            &["server.mjs"],
            &[("TOKEN", SECRET)],
        ))
        .unwrap();
    h.wait();
    let result = h.finished(&id).unwrap();
    assert!(result.get("message").is_some_and(Value::is_string));
    assert!(h.is_kind(&id, |k| matches!(k, JobKind::McpAdd)));

    let keys = h.p.store.keys();
    assert_eq!(keys.len(), 1);
    let entry = keys[0].clone();
    assert!(entry.starts_with("mcp-"));
    assert!(peroun_secrets::is_mcp_entry_id(&entry));
    assert_eq!(h.p.store.secrets(&entry), saved(&[("TOKEN", SECRET)], &[]));

    assert_eq!(
        h.records(),
        vec![record("demo-add", "user", None, &entry, &["TOKEN"], &[])]
    );
    let file = fs::read_to_string(&h.p.settings).unwrap();
    assert!(!file.contains(SECRET));

    let spec = h.last_spec();
    assert_eq!(
        spec.args,
        strings(&["mcp", "add-json", "--scope", "user", "demo-add", "-"])
    );
    assert_eq!(
        fs::canonicalize(&spec.cwd).unwrap(),
        fs::canonicalize(&h.p.home).unwrap()
    );
    let stdin = String::from_utf8(spec.stdin.clone().unwrap()).unwrap();
    assert!(!stdin.contains(SECRET));
    assert_eq!(
        h.stdin_json(),
        json!({
            "type": "stdio",
            "command": h.helper(),
            "args": ["run", entry, "--", "node", "server.mjs"],
        })
    );

    let log = h.log();
    let consent = index_of(&log, "consent addProgramServer").unwrap();
    let set = index_of(&log, "store set").unwrap();
    let run = index_of(&log, "run mcp add-json").unwrap();
    assert!(consent < set && set < run, "{log:?}");

    let test_thread = std::thread::current().id();
    assert!(
        h.p.store
            .threads
            .lock()
            .unwrap()
            .iter()
            .all(|t| *t != test_thread),
        "the store is reached only from job threads"
    );
    assert!(h.mcp_changed_after_done(&id));
}

#[test]
fn add_secret_url_needs_consent() {
    let url = "https://h.invalid/mcp?token=abc";

    let declined = Harness::new(Setup {
        consent: false,
        ..Setup::default()
    });
    let id = declined.core.mcp_add(http("demo-url", url, &[])).unwrap();
    declined.wait();
    assert_eq!(
        declined.requests(),
        vec![ConsentRequest::StoreInClear {
            name: "demo-url".into()
        }]
    );
    let error = declined.finished(&id).unwrap_err();
    assert_eq!(error.code, ErrorCode::Declined);
    assert!(declined.runs().is_empty());
    assert!(declined.p.store.keys().is_empty());
    assert!(declined.records().is_empty());
    assert!(!declined.any_changed());

    let accepted = Harness::new(Setup::default());
    let id = accepted.core.mcp_add(http("demo-url", url, &[])).unwrap();
    accepted.wait();
    assert_eq!(
        accepted.requests(),
        vec![ConsentRequest::StoreInClear {
            name: "demo-url".into()
        }]
    );
    accepted.finished(&id).unwrap();
    assert_eq!(
        accepted.last_spec().args,
        strings(&["mcp", "add-json", "--scope", "user", "demo-url", "-"])
    );
    assert_eq!(accepted.stdin_json()["url"], json!(url));
    let log = accepted.log();
    assert!(index_of(&log, "consent storeInClear").unwrap() < index_of(&log, "run").unwrap());
}

#[test]
fn add_secret_args_need_consent() {
    let cases: [&[&str]; 3] = [
        &["--api-key", "x"],
        &["db.mjs", "postgresql://u:p@h.invalid/db"],
        &["GITHUB_TOKEN=x"],
    ];
    for args in cases {
        let h = Harness::new(Setup::default());
        let id = h
            .core
            .mcp_add(stdio("demo-args", "node", args, &[]))
            .unwrap();
        h.wait();
        h.finished(&id).unwrap();
        let requests = h.requests();
        assert_eq!(requests.len(), 2, "{args:?}: {requests:?}");
        assert_eq!(
            requests[0],
            ConsentRequest::StoreInClear {
                name: "demo-args".into()
            },
            "{args:?}"
        );
        assert_eq!(
            requests[1],
            ConsentRequest::AddProgramServer {
                name: "demo-args".into(),
                command: "node".into(),
                args: redact_args(&strings(args)),
            },
            "{args:?}"
        );
        if let ConsentRequest::AddProgramServer { args: shown, .. } = &requests[1] {
            let line = shown.join(" ");
            assert!(!line.contains("u:p@"), "{line}");
            assert!(!line.contains("=x"), "{line}");
            assert!(line.contains(MASK), "{line}");
        }
        let log = h.log();
        let clear = index_of(&log, "consent storeInClear").unwrap();
        let program = index_of(&log, "consent addProgramServer").unwrap();
        let run = index_of(&log, "run mcp add-json").unwrap();
        assert!(clear < program && program < run, "{log:?}");
    }

    let declined = Harness::new(Setup {
        consent: false,
        ..Setup::default()
    });
    let id = declined
        .core
        .mcp_add(stdio("demo-args", "node", &["--api-key", "x"], &[]))
        .unwrap();
    declined.wait();
    assert_eq!(
        declined.finished(&id).unwrap_err().code,
        ErrorCode::Declined
    );
    assert_eq!(
        declined.requests(),
        vec![ConsentRequest::StoreInClear {
            name: "demo-args".into()
        }]
    );
    assert!(declined.runs().is_empty());
}

#[test]
fn add_plain_query_needs_no_consent() {
    let url = "https://h.invalid/mcp?page=2#top";
    let h = Harness::new(Setup {
        consent: false,
        ..Setup::default()
    });
    let id = h.core.mcp_add(http("demo-plain", url, &[])).unwrap();
    h.wait();
    h.finished(&id).unwrap();
    assert!(h.requests().is_empty());
    assert_eq!(
        h.last_spec().args,
        strings(&["mcp", "add-json", "--scope", "user", "demo-plain", "-"])
    );
    assert_eq!(h.stdin_json(), json!({ "type": "http", "url": url }));
}

#[test]
fn add_error_redacted() {
    let h = Harness::new(Setup {
        answer: reply_add_json(1, "invalid url https://h.invalid/?token=fake-token-1234"),
        ..Setup::default()
    });
    let id = h
        .core
        .mcp_add(http("demo-web", "https://h.invalid/mcp", &[]))
        .unwrap();
    h.wait();
    let error = h.finished(&id).unwrap_err();
    assert_eq!(error.code, ErrorCode::Failed);
    assert_eq!(
        error.message,
        "The command failed: invalid url https://h.invalid/?token=•••"
    );
    assert!(!error.message.contains(SECRET));
    assert!(!format!("{error:?}").contains("fake"));
    assert!(!h.any_changed());
}

#[test]
fn add_failure_deletes_entry() {
    let h = Harness::new(Setup {
        answer: reply_add_json(1, "MCP server demo-add already exists in user config"),
        ..Setup::default()
    });
    let id = h
        .core
        .mcp_add(stdio(
            "demo-add",
            "node",
            &["server.mjs"],
            &[("TOKEN", SECRET)],
        ))
        .unwrap();
    h.wait();
    assert_eq!(h.finished(&id).unwrap_err().code, ErrorCode::Failed);
    let log = h.log();
    assert!(index_of(&log, "store set").is_some(), "{log:?}");
    assert!(index_of(&log, "store delete").is_some(), "{log:?}");
    assert!(h.p.store.keys().is_empty());
    assert!(h.records().is_empty());
    assert!(!h.any_changed());
}

#[test]
fn get_lists_keychain_names_for_wrapper() {
    let h = Harness::new(Setup {
        records: |canon| {
            vec![record(
                "demo-wrapper",
                "local",
                Some(canon),
                WRAPPER_ENTRY,
                &["FAKE_SECRET"],
                &[],
            )]
        },
        entries: vec![WRAPPER_ENTRY],
        ..Setup::default()
    });
    let id = h
        .core
        .mcp_get("demo-wrapper", Some(h.work().as_str()))
        .unwrap();
    h.wait();
    let result = h.finished(&id).unwrap();
    assert!(h.is_kind(&id, |k| matches!(k, JobKind::McpGet)));
    assert_eq!(result["name"], json!("demo-wrapper"));
    assert_eq!(result["command"], json!("node"));
    assert_eq!(result["envNames"], json!(["FAKE_SECRET"]));
    assert_eq!(result["inKeychain"], json!(true));
    let text = result.to_string();
    assert!(!text.contains(WRAPPER_ENTRY), "{text}");
    assert!(!text.contains("mcp-0123"), "{text}");
    assert!(!text.contains(SECRET), "{text}");
    assert_eq!(
        h.p.store.reads.load(Ordering::SeqCst),
        0,
        "the store is never read"
    );
    assert_eq!(h.runs(), vec![strings(&["mcp", "get", "demo-wrapper"])]);

    let unrecorded = Harness::new(Setup::default());
    let id = unrecorded
        .core
        .mcp_get("demo-wrapper", Some(unrecorded.work().as_str()))
        .unwrap();
    unrecorded.wait();
    let result = unrecorded.finished(&id).unwrap();
    assert_eq!(result["envNames"], json!([]));
    assert_eq!(result["inKeychain"], json!(true));
    assert!(!result.to_string().contains(WRAPPER_ENTRY));
}

#[test]
fn get_marks_web_server_from_record() {
    let h = Harness::new(Setup {
        records: |_| {
            vec![record(
                "demo-helper",
                "user",
                None,
                HELPER_ENTRY,
                &[],
                &["Authorization"],
            )]
        },
        entries: vec![HELPER_ENTRY],
        ..Setup::default()
    });
    let folder = h.work();
    for chosen in [None, Some(folder.as_str())] {
        let id = h.core.mcp_get("demo-helper", chosen).unwrap();
        h.wait();
        let result = h.finished(&id).unwrap();
        assert_eq!(
            result["headerNames"],
            json!(["Authorization"]),
            "{chosen:?}"
        );
        assert_eq!(result["inKeychain"], json!(true), "{chosen:?}");
        assert_eq!(result["url"], json!("http://127.0.0.1:47001/helper"));
        assert!(!result.to_string().contains(HELPER_ENTRY));
    }
    assert_eq!(h.p.store.reads.load(Ordering::SeqCst), 0);
}

#[test]
fn remove_deletes_entry() {
    let h = Harness::new(Setup {
        records: |canon| {
            vec![record(
                "demo-wrapper",
                "local",
                Some(canon),
                WRAPPER_ENTRY,
                &["FAKE_SECRET"],
                &[],
            )]
        },
        entries: vec![WRAPPER_ENTRY],
        ..Setup::default()
    });
    let id = h
        .core
        .mcp_remove("demo-wrapper", Scope::Local, Some(h.work().as_str()), true)
        .unwrap();
    h.wait();
    h.finished(&id).unwrap();
    assert!(h.is_kind(&id, |k| matches!(k, JobKind::McpRemove)));
    assert_eq!(
        h.runs(),
        vec![strings(&[
            "mcp",
            "remove",
            "--scope",
            "local",
            "demo-wrapper"
        ])]
    );
    assert!(!h.p.store.keys().contains(&WRAPPER_ENTRY.to_string()));
    assert!(
        h.records()
            .iter()
            .all(|r| r["server"] != json!("demo-wrapper"))
    );
    let test_thread = std::thread::current().id();
    assert!(
        h.p.store
            .threads
            .lock()
            .unwrap()
            .iter()
            .all(|t| *t != test_thread)
    );
    assert!(h.mcp_changed_after_done(&id));
}

#[test]
fn remove_web_server_uses_record() {
    let h = Harness::new(Setup {
        records: |_| {
            vec![record(
                "demo-helper",
                "user",
                None,
                HELPER_ENTRY,
                &[],
                &["Authorization"],
            )]
        },
        entries: vec![HELPER_ENTRY],
        ..Setup::default()
    });
    let id = h
        .core
        .mcp_remove("demo-helper", Scope::User, None, false)
        .unwrap();
    h.wait();
    h.finished(&id).unwrap();
    assert!(h.p.store.keys().is_empty());
    assert!(h.records().is_empty());
    assert_eq!(
        h.runs(),
        vec![strings(&[
            "mcp",
            "remove",
            "--scope",
            "user",
            "demo-helper"
        ])]
    );
    assert!(h.runs().iter().all(|args| !args.iter().any(|a| a == "get")));
}

#[test]
fn remove_user_server_with_folder_selected() {
    let h = Harness::new(Setup {
        records: |_| {
            vec![record(
                "demo-helper",
                "user",
                None,
                HELPER_ENTRY,
                &[],
                &["Authorization"],
            )]
        },
        entries: vec![HELPER_ENTRY],
        ..Setup::default()
    });
    let id = h
        .core
        .mcp_remove("demo-helper", Scope::User, Some(h.work().as_str()), true)
        .unwrap();
    h.wait();
    let result = h.finished(&id).unwrap();
    assert!(h.p.store.keys().is_empty());
    assert!(h.records().is_empty());
    assert!(!result.to_string().contains("left in the keychain"));
    assert_eq!(
        h.runs(),
        vec![strings(&[
            "mcp",
            "remove",
            "--scope",
            "user",
            "demo-helper"
        ])]
    );
}

#[test]
fn remove_without_record_reports_and_keeps() {
    let h = Harness::new(Setup {
        entries: vec![WRAPPER_ENTRY],
        ..Setup::default()
    });
    let id = h
        .core
        .mcp_remove("demo-wrapper", Scope::Local, Some(h.work().as_str()), true)
        .unwrap();
    h.wait();
    let result = h.finished(&id).unwrap();
    let message = result["message"].as_str().unwrap();
    assert!(message.contains(NO_RECORD), "{message}");
    assert_eq!(h.p.store.keys(), vec![WRAPPER_ENTRY.to_string()]);
    assert!(index_of(&h.log(), "store delete").is_none());
    assert_eq!(
        h.runs(),
        vec![strings(&[
            "mcp",
            "remove",
            "--scope",
            "local",
            "demo-wrapper"
        ])]
    );

    let plain = Harness::new(Setup {
        entries: vec![WRAPPER_ENTRY],
        ..Setup::default()
    });
    let id = plain
        .core
        .mcp_remove("demo-stdio", Scope::User, None, false)
        .unwrap();
    plain.wait();
    let result = plain.finished(&id).unwrap();
    assert!(!result.to_string().contains("left in the keychain"));
    assert_eq!(plain.p.store.keys(), vec![WRAPPER_ENTRY.to_string()]);
    assert!(
        plain
            .runs()
            .iter()
            .all(|args| !args.iter().any(|a| a == "get"))
    );
}

#[test]
fn sessions_in_folder_canonical() {
    let h = Harness::new(Setup {
        sessions: vec![("a", "work"), ("b", "link"), ("c", "other"), ("d", "gone")],
        ..Setup::default()
    });
    #[cfg(unix)]
    std::os::unix::fs::symlink(&h.p.work, h.p.root.path().join("link")).unwrap();

    let keys = h.core.sessions_in_folder(&h.work()).unwrap();
    if cfg!(unix) {
        assert_eq!(keys, strings(&["a", "b"]));
    } else {
        assert_eq!(keys, strings(&["a"]));
    }

    let unknown = h
        .core
        .sessions_in_folder(&h.p.other.to_string_lossy())
        .unwrap_err();
    assert_eq!(unknown.code, ErrorCode::UnknownFolder);
}

#[test]
fn stdio_add_asks_consent() {
    let args = ["server.mjs", LONG_TOKEN];
    let expected = ConsentRequest::AddProgramServer {
        name: "demo-prog".into(),
        command: "node".into(),
        args: strings(&["server.mjs", MASK]),
    };

    let accepted = Harness::new(Setup::default());
    let id = accepted
        .core
        .mcp_add(stdio("demo-prog", "node", &args, &[("TOKEN", SECRET)]))
        .unwrap();
    accepted.wait();
    accepted.finished(&id).unwrap();
    assert_eq!(accepted.requests(), vec![expected.clone()]);
    assert!(!format!("{:?}", accepted.requests()).contains(LONG_TOKEN));
    let log = accepted.log();
    let consent = index_of(&log, "consent addProgramServer").unwrap();
    assert!(consent < index_of(&log, "store set").unwrap(), "{log:?}");
    assert!(consent < index_of(&log, "run").unwrap(), "{log:?}");

    let declined = Harness::new(Setup {
        consent: false,
        ..Setup::default()
    });
    let id = declined
        .core
        .mcp_add(stdio("demo-prog", "node", &args, &[("TOKEN", SECRET)]))
        .unwrap();
    declined.wait();
    let error = declined.finished(&id).unwrap_err();
    assert_eq!(error.code, ErrorCode::Declined);
    assert_eq!(error.message, "Cancelled");
    assert_eq!(declined.requests(), vec![expected]);
    assert!(declined.runs().is_empty());
    assert!(declined.p.store.keys().is_empty());
    assert!(index_of(&declined.log(), "store").is_none());
    assert!(declined.records().is_empty());
    assert!(!declined.any_changed());
}

#[test]
fn http_add_needs_no_consent() {
    let h = Harness::new(Setup {
        consent: false,
        ..Setup::default()
    });
    let id = h
        .core
        .mcp_add(http(
            "demo-web",
            "https://h.invalid/mcp",
            &[("Authorization", "Bearer fake-token-1234")],
        ))
        .unwrap();
    h.wait();
    h.finished(&id).unwrap();
    assert!(h.requests().is_empty());

    let keys = h.p.store.keys();
    assert_eq!(keys.len(), 1);
    let entry = keys[0].clone();
    assert_eq!(
        h.p.store.secrets(&entry),
        saved(&[], &[("Authorization", "Bearer fake-token-1234")])
    );
    assert_eq!(
        h.records(),
        vec![record(
            "demo-web",
            "user",
            None,
            &entry,
            &[],
            &["Authorization"]
        )]
    );
    assert_eq!(
        h.last_spec().args,
        strings(&["mcp", "add-json", "--scope", "user", "demo-web", "-"])
    );
    let sent = h.stdin_json();
    assert_eq!(
        sent,
        json!({
            "type": "http",
            "url": "https://h.invalid/mcp",
            "headersHelper": format!("\"{}\" headers {}", h.helper(), entry),
        })
    );
    assert!(sent.get("headers").is_none());
}

#[test]
fn paste_json_adds_like_the_form() {
    let form = Harness::new(Setup::default());
    let pasted = Harness::new(Setup::default());

    let form_id = form
        .core
        .mcp_add(stdio(
            "demo-paste",
            "node",
            &["server.mjs"],
            &[("TOKEN", SECRET)],
        ))
        .unwrap();
    let pasted_id = pasted
        .core
        .mcp_add(McpAddRequest {
            name: "demo-paste".into(),
            scope: Scope::User,
            folder: None,
            server: McpAddServer::Json {
                json: r#"{"type":"stdio","command":"node","args":["server.mjs"],"env":{"TOKEN":"fake-token-1234"}}"#.into(),
            },
        })
        .unwrap();
    form.wait();
    pasted.wait();
    form.finished(&form_id).unwrap();
    pasted.finished(&pasted_id).unwrap();

    let normalised = |h: &Harness| {
        let keys = h.p.store.keys();
        assert_eq!(keys.len(), 1);
        let entry = keys[0].clone();
        let mut sent = h.stdin_json();
        assert_eq!(sent["command"], json!(h.helper()));
        sent["command"] = json!("<helper>");
        assert_eq!(sent["args"][1], json!(entry));
        sent["args"][1] = json!("<entry>");
        let mut records = h.records();
        for r in &mut records {
            assert_eq!(r["entry"], json!(entry));
            r["entry"] = json!("<entry>");
        }
        (
            h.p.store.secrets(&entry),
            h.last_spec().args,
            sent,
            records,
            h.requests(),
        )
    };
    let a = normalised(&form);
    let b = normalised(&pasted);
    assert_eq!(a.0, saved(&[("TOKEN", SECRET)], &[]));
    assert_eq!(a, b);
}

#[test]
fn values_never_in_job_events() {
    let requests = [
        stdio("demo-add", "node", &["server.mjs"], &[("TOKEN", SECRET)]),
        http(
            "demo-web",
            "https://h.invalid/mcp",
            &[("Authorization", "Bearer fake-token-1234")],
        ),
        McpAddRequest {
            name: "demo-paste".into(),
            scope: Scope::User,
            folder: None,
            server: McpAddServer::Json {
                json: r#"{"command":"node","env":{"TOKEN":"fake-token-1234"}}"#.into(),
            },
        },
    ];
    for request in &requests {
        let shown = format!("{request:?}");
        assert!(!shown.contains("fake-token"), "{shown}");
        assert!(!shown.contains("1234"), "{shown}");
    }
    let pair = SecretPair {
        name: "TOKEN".into(),
        value: SECRET.into(),
    };
    let shown = format!("{pair:?}");
    assert!(shown.contains("TOKEN") && shown.contains(MASK), "{shown}");
    assert!(!shown.contains("fake-token"), "{shown}");

    let answers = [
        Setup::default().answer,
        reply_add_json(1, "MCP server demo-add already exists in user config"),
        reply_add_json(1, "invalid url https://h.invalid/?token=fake-token-1234"),
    ];
    for answer in answers {
        let h = Harness::new(Setup {
            answer,
            ..Setup::default()
        });
        for request in requests.iter().map(clone_request) {
            h.core.mcp_add(request).unwrap();
        }
        h.wait();
        let get = h
            .core
            .mcp_get("demo-wrapper", Some(h.work().as_str()))
            .unwrap();
        h.wait();
        let _ = h.finished(&get);
        assert!(h.event_count() > 0);
        h.assert_no_secret();
        for text in h.texts() {
            assert!(!text.contains(WRAPPER_ENTRY), "{text}");
        }
    }
}

fn clone_request(request: &McpAddRequest) -> McpAddRequest {
    let server = match &request.server {
        McpAddServer::Stdio { command, args, env } => McpAddServer::Stdio {
            command: command.clone(),
            args: args.clone(),
            env: env
                .iter()
                .map(|p| SecretPair {
                    name: p.name.clone(),
                    value: p.value.clone(),
                })
                .collect(),
        },
        McpAddServer::Http { url, headers } => McpAddServer::Http {
            url: url.clone(),
            headers: headers
                .iter()
                .map(|p| SecretPair {
                    name: p.name.clone(),
                    value: p.value.clone(),
                })
                .collect(),
        },
        McpAddServer::Sse { url, headers } => McpAddServer::Sse {
            url: url.clone(),
            headers: headers
                .iter()
                .map(|p| SecretPair {
                    name: p.name.clone(),
                    value: p.value.clone(),
                })
                .collect(),
        },
        McpAddServer::Json { json } => McpAddServer::Json { json: json.clone() },
    };
    McpAddRequest {
        name: request.name.clone(),
        scope: request.scope,
        folder: request.folder.clone(),
        server,
    }
}
