use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};

use peroun_cli::command::{CliCommand, Scope};
use peroun_cli::run::{Output, RunError, RunSpec, spec_for};
use peroun_lib::config::consent::plugin_on_change;
use peroun_lib::{
    ChangedWhat, Consent, ConsentRequest, CoreConfig, ErrorCode, ExtEvent, ExtensionsCore,
    JobError, JobEvent, JobState, MarketplaceAction, MarketplaceActionRequest, PluginAction,
    PluginActionRequest, Runner, consent_text, needs_terminal,
};
use serde_json::{Value, json};

const PROGRAM: &str = "/fake/bin/agent";
const LIST: [&str; 3] = ["plugin", "list", "--json"];

type Respond = dyn Fn(&RunSpec) -> Result<Output, RunError> + Send + Sync;
type Log = Arc<Mutex<Vec<String>>>;

struct FakeRunner {
    calls: Mutex<Vec<RunSpec>>,
    log: Log,
    respond: Box<Respond>,
}

impl Runner for FakeRunner {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError> {
        self.calls.lock().unwrap().push(spec.clone());
        self.log
            .lock()
            .unwrap()
            .push(format!("run {}", spec.args.join(" ")));
        (self.respond)(spec)
    }
}

struct FakeConsent {
    answer: bool,
    log: Log,
    seen: Mutex<Vec<ConsentRequest>>,
    threads: Mutex<Vec<ThreadId>>,
}

impl Consent for FakeConsent {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        self.seen.lock().unwrap().push(request.clone());
        self.threads.lock().unwrap().push(thread::current().id());
        self.log.lock().unwrap().push("consent".to_string());
        self.answer
    }
}

struct Options {
    consent: bool,
    known: Vec<PathBuf>,
    env_extra: Vec<(String, String)>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            consent: true,
            known: vec![],
            env_extra: vec![],
        }
    }
}

struct Harness {
    core: ExtensionsCore,
    runner: Arc<FakeRunner>,
    consent: Arc<FakeConsent>,
    events: Arc<Mutex<Vec<ExtEvent>>>,
    log: Log,
    home: tempfile::TempDir,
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
        let log: Log = Arc::new(Mutex::new(Vec::new()));
        let runner = Arc::new(FakeRunner {
            calls: Mutex::new(Vec::new()),
            log: Arc::clone(&log),
            respond: Box::new(respond),
        });
        let consent = Arc::new(FakeConsent {
            answer: options.consent,
            log: Arc::clone(&log),
            seen: Mutex::new(Vec::new()),
            threads: Mutex::new(Vec::new()),
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let known = options.known;
        let core = ExtensionsCore::new(CoreConfig {
            program: Some(PathBuf::from(PROGRAM)),
            home: home.path().to_path_buf(),
            env_extra: options.env_extra,
            runner: Arc::clone(&runner) as Arc<dyn Runner>,
            consent: Arc::clone(&consent) as Arc<dyn Consent>,
            known: Arc::new(move || known.clone()),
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
            log,
            home,
        }
    }

    fn specs(&self) -> Vec<RunSpec> {
        self.runner.calls.lock().unwrap().clone()
    }

    fn calls(&self) -> Vec<Vec<String>> {
        self.specs().into_iter().map(|spec| spec.args).collect()
    }

    fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    fn seen(&self) -> Vec<ConsentRequest> {
        self.consent.seen.lock().unwrap().clone()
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

    fn last(&self, id: &str) -> JobEvent {
        self.job(id).pop().expect("no event for the job")
    }

    fn finish(&self, id: &str) -> JobEvent {
        self.core.wait_idle();
        let events = self.job(id);
        assert_eq!(
            events.first().map(|job| job.state.clone()),
            Some(JobState::Queued)
        );
        let ends = events
            .iter()
            .filter(|job| matches!(job.state, JobState::Done | JobState::Failed))
            .count();
        assert_eq!(ends, 1, "{events:?}");
        self.last(id)
    }

    fn result(&self, id: &str) -> Value {
        let last = self.finish(id);
        assert_eq!(last.state, JobState::Done, "{:?}", last.error);
        last.result.expect("done without a result")
    }

    fn error(&self, id: &str) -> JobError {
        let last = self.finish(id);
        assert_eq!(last.state, JobState::Failed, "{:?}", last.result);
        last.error.expect("failed without an error")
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

    fn wire(&self) -> String {
        let events = self.all();
        let json: Vec<String> = events
            .iter()
            .map(|event| serde_json::to_string(event).unwrap())
            .collect();
        format!("{events:?}\n{}", json.join("\n"))
    }
}

fn output(code: i32, stdout: &[u8], stderr: &str) -> Output {
    Output {
        code: Some(code),
        stdout: stdout.to_vec(),
        stderr: stderr.to_string(),
        stderr_truncated: false,
    }
}

fn ok(stdout: &str) -> Result<Output, RunError> {
    Ok(output(0, stdout.as_bytes(), ""))
}

fn exit(code: i32, stdout: &str, stderr: &str) -> Result<Output, RunError> {
    Ok(output(code, stdout.as_bytes(), stderr))
}

fn rows(value: Value) -> Result<Output, RunError> {
    ok(&value.to_string())
}

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/cli")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn canon(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn is_list(spec: &RunSpec) -> bool {
    spec.args == LIST
}

fn list_args() -> Vec<String> {
    LIST.iter().map(|s| s.to_string()).collect()
}

fn args(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

fn request(
    action: PluginAction,
    id: &str,
    scope: Option<Scope>,
    folder: Option<&Path>,
) -> PluginActionRequest {
    PluginActionRequest {
        action,
        id: id.to_string(),
        scope,
        folder: folder.map(text),
    }
}

fn market(
    action: MarketplaceAction,
    name: Option<&str>,
    source: Option<&str>,
) -> MarketplaceActionRequest {
    MarketplaceActionRequest {
        action,
        name: name.map(str::to_string),
        source: source.map(str::to_string),
    }
}

fn installed(result: &Value) -> Vec<(String, String)> {
    result["installed"]
        .as_array()
        .expect("no installed list")
        .iter()
        .map(|row| {
            (
                row["id"].as_str().unwrap().to_string(),
                row["scope"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn pair(id: &str, scope: &str) -> (String, String) {
    (id.to_string(), scope.to_string())
}

fn no_brand(text: &str) {
    let lower = text.to_lowercase();
    for brand in ["claude", "anthropic"] {
        assert!(!lower.contains(brand), "brand name in {text:?}");
    }
}

fn invalid(message: &str) -> JobError {
    JobError {
        code: ErrorCode::InvalidInput,
        message: message.to_string(),
    }
}

struct Folder {
    _root: tempfile::TempDir,
    path: PathBuf,
    other: PathBuf,
}

fn folder() -> Folder {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("project");
    let other = root.path().join("other");
    fs::create_dir(&path).unwrap();
    fs::create_dir(&other).unwrap();
    let path = canon(&path);
    let other = canon(&other);
    Folder {
        _root: root,
        path,
        other,
    }
}

fn known(folder: &Folder) -> Options {
    Options {
        known: vec![folder.path.clone()],
        ..Options::default()
    }
}

fn counted_lists(
    before: Value,
    after: Value,
    write: Result<Output, RunError>,
) -> impl Fn(&RunSpec) -> Result<Output, RunError> + Send + Sync + 'static {
    let lists = AtomicUsize::new(0);
    move |spec: &RunSpec| {
        if is_list(spec) {
            let n = lists.fetch_add(1, Ordering::SeqCst);
            return rows(if n == 0 {
                before.clone()
            } else {
                after.clone()
            });
        }
        write.clone()
    }
}

#[test]
fn plugins_list_runs_list_json() {
    let stdout = fixture("plugin-list-installed.json");
    let h = Harness::new(move |_| ok(&stdout));
    let id = h.core.plugins(None, false).unwrap();
    let result = h.result(&id);

    assert_eq!(h.calls(), vec![list_args()]);
    assert_eq!(
        installed(&result),
        vec![
            pair("demo-tools@demo-market", "user"),
            pair("demo-helper@builtin", "user"),
            pair("demo-quiet@builtin", "user"),
        ]
    );
    for row in result["installed"].as_array().unwrap() {
        assert!(row["projectPath"].is_null(), "{row}");
    }
    assert!(!h.wire().contains("fake-token-1234"));
}

#[test]
fn plugins_filtered_by_folder() {
    let f = folder();
    let gone = f.other.join("gone");

    #[cfg(unix)]
    let local_path = {
        let link = f.other.join("link-to-project");
        std::os::unix::fs::symlink(&f.path, &link).unwrap();
        text(&link)
    };
    #[cfg(not(unix))]
    let local_path = text(&f.path);

    let list = json!([
        {"id": "u@m", "scope": "user", "enabled": true},
        {"id": "l@m", "scope": "local", "enabled": true, "projectPath": local_path},
        {"id": "p@m", "scope": "project", "enabled": true, "projectPath": text(&f.other)},
        {"id": "g@m", "scope": "project", "enabled": true, "projectPath": text(&gone)},
    ]);
    let h = Harness::with(known(&f), move |_| rows(list.clone()));

    let id = h.core.plugins(Some(&text(&f.path)), false).unwrap();
    let result = h.result(&id);
    assert_eq!(
        installed(&result),
        vec![pair("u@m", "user"), pair("l@m", "local")]
    );
    assert_eq!(canon(&h.specs()[0].cwd), f.path);

    let id = h.core.plugins(None, false).unwrap();
    let result = h.result(&id);
    assert_eq!(installed(&result), vec![pair("u@m", "user")]);
    assert_eq!(canon(&h.specs()[1].cwd), canon(h.home.path()));
}

#[test]
fn update_passes_row_scope() {
    let f = folder();
    let h = Harness::with(known(&f), |_| {
        ok(r#"{"command":"update","outcome":"ok","message":"Updated"}"#)
    });

    let id = h
        .core
        .plugin_action(request(
            PluginAction::Update,
            "a@m",
            Some(Scope::Project),
            Some(&f.path),
        ))
        .unwrap();
    h.result(&id);
    let id = h
        .core
        .plugin_action(request(PluginAction::Update, "a@m", None, None))
        .unwrap();
    h.result(&id);

    assert_eq!(
        h.calls(),
        vec![
            args(&["plugin", "update", "a@m", "--json", "--scope", "project"]),
            args(&["plugin", "update", "a@m", "--json"]),
        ]
    );
    assert_eq!(canon(&h.specs()[0].cwd), f.path);
    assert!(h.seen().is_empty(), "update asked for consent");
}

#[test]
fn action_message_from_json_line() {
    let h = Harness::new(|_| ok("notice\n{\"outcome\":\"ok\",\"message\":\"Done \\u001b[1mx\"}"));
    let id = h
        .core
        .plugin_action(request(PluginAction::Update, "a@m", None, None))
        .unwrap();
    assert_eq!(h.result(&id), json!({"message": "Done x"}));

    let h = Harness::new(|_| ok("skipped one\n✔ Updated 1 marketplace\n"));
    let id = h
        .core
        .marketplace_action(market(MarketplaceAction::Update, None, None))
        .unwrap();
    assert_eq!(h.result(&id), json!({"message": "✔ Updated 1 marketplace"}));
    assert_eq!(h.calls(), vec![args(&["plugin", "marketplace", "update"])]);
}

#[test]
fn error_and_message_redacted() {
    let h = Harness::new(|_| exit(1, "", "bad https://u:p@h.invalid/?token=abc"));
    let id = h
        .core
        .plugin_action(request(PluginAction::Update, "a@m", None, None))
        .unwrap();
    let error = h.error(&id);
    assert_eq!(error.code, ErrorCode::Failed);
    assert_eq!(
        error.message,
        "The command failed: bad https://•••@h.invalid/?token=•••"
    );
    let wire = h.wire();
    assert!(!wire.contains("u:p"), "{wire}");
    assert!(!wire.contains("abc"), "{wire}");

    let h = Harness::new(|_| ok(r#"{"outcome":"ok","message":"Sent with Bearer abc"}"#));
    let id = h
        .core
        .plugin_action(request(PluginAction::Update, "a@m", None, None))
        .unwrap();
    assert_eq!(h.result(&id), json!({"message": "Sent with Bearer •••"}));
    assert!(!h.wire().contains("abc"));
}

#[test]
fn error_redacted_before_cut() {
    let line = format!(
        "{} postgresql://admin:fake-pass-long-enough@h.invalid/db",
        "x".repeat(268)
    );
    assert_eq!(line.find("postgresql://"), Some(269));
    let prefix = "The command failed: ";

    let stderr = line.clone();
    let h = Harness::new(move |_| exit(1, "", &stderr));
    let id = h
        .core
        .plugin_action(request(PluginAction::Update, "a@m", None, None))
        .unwrap();
    let error = h.error(&id);
    assert_eq!(error.code, ErrorCode::Failed);
    assert!(error.message.starts_with(prefix), "{}", error.message);
    assert!(
        error.message.contains("postgresql://•••@"),
        "{}",
        error.message
    );
    assert!(error.message.len() <= prefix.len() + 300 + "…".len());
    for fragment in ["fake", "admin", "pass-lo", "-long-enough"] {
        assert!(!error.message.contains(fragment), "{}", error.message);
        assert!(!h.wire().contains(fragment), "{fragment} reached an event");
    }

    let body = json!({"outcome": "ok", "message": line}).to_string();
    let h = Harness::new(move |_| ok(&body));
    let id = h
        .core
        .plugin_action(request(PluginAction::Update, "a@m", None, None))
        .unwrap();
    let message = h.result(&id)["message"].as_str().unwrap().to_string();
    assert!(message.contains("postgresql://•••@"), "{message}");
    assert!(message.len() <= 300 + "…".len());
    for fragment in ["fake", "admin", "pass-lo"] {
        assert!(!h.wire().contains(fragment), "{fragment} reached an event");
    }
}

#[test]
fn turn_off_for_me_disables_project_plugin_locally() {
    let f = folder();
    let row = |enabled: bool| {
        json!([{
            "id": "a@m",
            "scope": "project",
            "enabled": enabled,
            "projectPath": text(&f.path),
        }])
    };
    let h = Harness::with(
        known(&f),
        counted_lists(
            row(true),
            row(false),
            ok(r#"{"command":"disable","outcome":"ok","message":"Disabled a"}"#),
        ),
    );

    let id = h
        .core
        .plugin_action(request(
            PluginAction::Disable,
            "a@m",
            Some(Scope::Local),
            Some(&f.path),
        ))
        .unwrap();
    h.result(&id);

    assert_eq!(
        h.calls(),
        vec![
            list_args(),
            args(&["plugin", "disable", "a@m", "--json", "--scope", "local"]),
            list_args(),
        ]
    );
    for spec in h.specs() {
        assert_eq!(canon(&spec.cwd), f.path, "{:?}", spec.args);
    }
    assert_eq!(h.changed(), vec![ChangedWhat::Plugins]);
}

#[test]
fn enable_unknown_plugin_refused() {
    let f = folder();
    let list = json!([
        {"id": "b@m", "scope": "user", "enabled": false},
        {"id": "a@m", "scope": "project", "enabled": false, "projectPath": text(&f.other)},
    ]);
    let h = Harness::with(known(&f), move |spec| {
        if is_list(spec) {
            return rows(list.clone());
        }
        ok(r#"{"command":"enable","outcome":"ok","message":"Enabled"}"#)
    });

    let id = h
        .core
        .plugin_action(request(
            PluginAction::Enable,
            "a@m",
            Some(Scope::User),
            None,
        ))
        .unwrap();
    assert_eq!(h.error(&id), invalid("This plugin is not installed here"));

    let id = h
        .core
        .plugin_action(request(
            PluginAction::Enable,
            "a@m",
            Some(Scope::Project),
            Some(&f.path),
        ))
        .unwrap();
    assert_eq!(h.error(&id), invalid("This plugin is not installed here"));

    assert_eq!(h.calls(), vec![list_args(), list_args()]);
    assert!(h.changed().is_empty());
}

#[test]
fn enable_checked_by_relisting() {
    let row = |enabled: bool| json!([{"id": "a@m", "scope": "user", "enabled": enabled}]);
    let enabled_ok = || ok(r#"{"command":"enable","outcome":"ok","message":"Enabled a"}"#);
    let enable = || request(PluginAction::Enable, "a@m", Some(Scope::User), None);

    let h = Harness::new(counted_lists(row(false), row(false), enabled_ok()));
    let id = h.core.plugin_action(enable()).unwrap();
    assert_eq!(
        h.error(&id),
        JobError {
            code: ErrorCode::Failed,
            message: "The agent did not change the plugin".to_string(),
        }
    );
    assert_eq!(
        h.calls(),
        vec![
            list_args(),
            args(&["plugin", "enable", "a@m", "--json", "--scope", "user"]),
            list_args(),
        ]
    );
    assert!(h.changed().is_empty());

    let h = Harness::new(counted_lists(row(false), row(true), enabled_ok()));
    let id = h.core.plugin_action(enable()).unwrap();
    assert_eq!(h.result(&id), json!({"message": "Enabled a"}));
    assert_eq!(h.calls().len(), 3);
    assert_eq!(h.seen(), vec![turn_on("a@m", Some(Scope::User))]);
}

#[test]
fn marketplace_remove_lists_every_scope() {
    let list = json!([
        {"id": "one@m", "scope": "user", "enabled": true},
        {"id": "two@m", "scope": "project", "enabled": true,
            "projectPath": "/home/demo/work/api-service"},
        {"id": "three@m", "scope": "local", "enabled": false,
            "projectPath": "/home/demo/work/web"},
        {"id": "four@other", "scope": "user", "enabled": true},
        {"id": "five@mm", "scope": "user", "enabled": true},
    ]);
    let h = Harness::new(move |spec| {
        if is_list(spec) {
            return rows(list.clone());
        }
        ok(
            r#"{"command":"marketplace-remove","outcome":"ok","marketplace":"m","message":"Removed m"}"#,
        )
    });

    let id = h
        .core
        .marketplace_action(market(MarketplaceAction::Remove, Some("m"), None))
        .unwrap();
    assert_eq!(h.result(&id), json!({"message": "Removed m"}));

    let lines = vec![
        "one@m: you, everywhere".to_string(),
        "two@m: everyone in this folder (/home/demo/work/api-service)".to_string(),
        "three@m: you, in this folder (/home/demo/work/web)".to_string(),
    ];
    let expected = ConsentRequest::RemoveMarketplace {
        name: "m".to_string(),
        plugins: lines.clone(),
    };
    assert_eq!(h.seen(), vec![expected.clone()]);
    assert_eq!(
        h.log(),
        vec![
            "run plugin list --json".to_string(),
            "consent".to_string(),
            "run plugin marketplace remove m --json".to_string(),
        ]
    );
    assert_eq!(canon(&h.specs()[0].cwd), canon(h.home.path()));

    let (title, body, ok_label) = consent_text(&expected);
    assert_eq!(title, "Remove marketplace?");
    assert!(
        body.starts_with(
            "Remove m? The agent will also uninstall these plugins and delete their saved data:"
        ),
        "{body}"
    );
    for line in &lines {
        assert!(body.contains(line.as_str()), "{body}");
    }
    assert_eq!(ok_label, "Remove");

    let (_, empty, _) = consent_text(&ConsentRequest::RemoveMarketplace {
        name: "m".to_string(),
        plugins: vec![],
    });
    assert!(
        empty.contains("No installed plugin comes from it."),
        "{empty}"
    );
    for shown in [title, body, ok_label, empty] {
        no_brand(&shown);
    }
}

#[test]
fn declined_marketplace_remove_runs_nothing() {
    let h = Harness::with(
        Options {
            consent: false,
            ..Options::default()
        },
        |spec| {
            if is_list(spec) {
                return rows(json!([{"id": "one@m", "scope": "user", "enabled": true}]));
            }
            ok(r#"{"outcome":"ok","message":"Removed"}"#)
        },
    );
    let id = h
        .core
        .marketplace_action(market(MarketplaceAction::Remove, Some("m"), None))
        .unwrap();
    assert_eq!(
        h.error(&id),
        JobError {
            code: ErrorCode::Declined,
            message: "Cancelled".to_string(),
        }
    );
    assert_eq!(h.calls(), vec![list_args()]);
    assert_eq!(h.seen().len(), 1);
    assert!(h.changed().is_empty());
}

#[test]
fn available_adds_flag() {
    let stdout = fixture("plugin-list-available.json");
    let h = Harness::new(move |_| ok(&stdout));
    let id = h.core.plugins(None, true).unwrap();
    let result = h.result(&id);
    assert_eq!(
        h.calls(),
        vec![args(&["plugin", "list", "--json", "--available"])]
    );
    let available = result["available"].as_array().expect("no available list");
    assert_eq!(available.len(), 4);
    assert_eq!(available[0]["id"], "demo-extra@demo-market");
    assert_eq!(available[3]["id"], "demo-remote@demo-url-market");
}

#[test]
fn spec_env_has_extra_and_traffic_flag() {
    let extra = vec![
        ("PATH".to_string(), "/fake/login/bin:/usr/bin".to_string()),
        ("FAKE_AGENT_SETTING".to_string(), "1".to_string()),
    ];
    let h = Harness::with(
        Options {
            env_extra: extra.clone(),
            ..Options::default()
        },
        |spec| {
            if is_list(spec) {
                return ok("[]");
            }
            ok(r#"{"outcome":"ok","message":"Installed"}"#)
        },
    );
    let id = h.core.plugins(None, false).unwrap();
    h.result(&id);
    let id = h
        .core
        .plugin_action(request(
            PluginAction::Install,
            "a@m",
            Some(Scope::User),
            None,
        ))
        .unwrap();
    h.result(&id);

    let specs = h.specs();
    assert_eq!(specs.len(), 2);
    let standard = vec![
        (
            "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC".to_string(),
            "1".to_string(),
        ),
        ("NO_COLOR".to_string(), "1".to_string()),
        ("TERM".to_string(), "dumb".to_string()),
    ];
    for spec in &specs {
        assert_eq!(spec.env_set[..3].to_vec(), standard, "{:?}", spec.args);
        assert_eq!(spec.env_set[3..].to_vec(), extra, "{:?}", spec.args);
    }

    let mut expected = spec_for(
        &CliCommand::PluginList { available: false },
        Path::new(PROGRAM),
        &specs[0].cwd,
    );
    expected.env_set.extend(extra.clone());
    assert_eq!(specs[0], expected);
}

#[test]
fn install_asks_consent_first() {
    let h = Harness::new(|_| {
        ok(
            r#"{"command":"install","outcome":"ok","message":"Successfully installed plugin: a@m (scope: user)"}"#,
        )
    });
    let id = h
        .core
        .plugin_action(request(
            PluginAction::Install,
            "a@m",
            Some(Scope::User),
            None,
        ))
        .unwrap();
    assert_eq!(
        h.result(&id),
        json!({"message": "Successfully installed plugin: a@m (scope: user)"})
    );

    let expected = ConsentRequest::InstallPlugin {
        id: "a@m".to_string(),
        scope: Scope::User,
    };
    assert_eq!(h.seen(), vec![expected.clone()]);
    assert_eq!(
        h.log(),
        vec![
            "consent".to_string(),
            "run plugin install a@m --json --scope user".to_string(),
        ]
    );
    let threads = h.consent.threads.lock().unwrap().clone();
    assert_ne!(
        threads[0],
        thread::current().id(),
        "consent ran on the caller's thread"
    );
    assert_eq!(h.changed(), vec![ChangedWhat::Plugins]);

    let (title, body, ok_label) = consent_text(&expected);
    assert_eq!(title, "Install plugin?");
    assert_eq!(
        body,
        "Install a@m for you, everywhere? Plugins can run commands and programs on this computer."
    );
    assert_eq!(ok_label, "Install");
    for shown in [&title, &body, &ok_label] {
        no_brand(shown);
    }

    for (scope, phrase) in [
        (Scope::Project, "everyone in this folder"),
        (Scope::Local, "you, in this folder"),
    ] {
        let (_, body, _) = consent_text(&ConsentRequest::InstallPlugin {
            id: "a@m".to_string(),
            scope,
        });
        assert_eq!(
            body,
            format!(
                "Install a@m for {phrase}? Plugins can run commands and programs on this computer."
            )
        );
    }
}

#[test]
fn declined_install_runs_nothing() {
    let h = Harness::with(
        Options {
            consent: false,
            ..Options::default()
        },
        |_| ok(r#"{"outcome":"ok","message":"Installed"}"#),
    );
    let id = h
        .core
        .plugin_action(request(
            PluginAction::Install,
            "a@m",
            Some(Scope::User),
            None,
        ))
        .unwrap();
    assert_eq!(
        h.error(&id),
        JobError {
            code: ErrorCode::Declined,
            message: "Cancelled".to_string(),
        }
    );
    assert!(h.calls().is_empty(), "ran after a decline: {:?}", h.calls());
    assert_eq!(h.seen().len(), 1);
    assert!(h.changed().is_empty());
}

#[test]
fn needs_terminal_install_detected() {
    let stderr = fixture("errors/install-needs-confirmation.txt");
    let stdout = fixture("errors/install-needs-confirmation.stdout.txt");
    let refused = output(1, stdout.as_bytes(), &stderr);
    assert!(needs_terminal(&refused));
    assert!(!needs_terminal(&output(0, stdout.as_bytes(), &stderr)));
    assert!(!needs_terminal(&output(
        1,
        fixture("errors/unknown-plugin.stdout.txt").as_bytes(),
        &fixture("errors/unknown-plugin.txt"),
    )));
    assert!(needs_terminal(&output(1, b"", "Pass --YES to accept")));
    assert!(needs_terminal(&output(1, b"COMMAND_SOURCE_REFUSED", "")));

    let f = folder();
    let answer = refused.clone();
    let h = Harness::with(known(&f), move |_| Ok(answer.clone()));
    let id = h
        .core
        .plugin_action(request(
            PluginAction::Install,
            "demo-cmd@demo-market",
            Some(Scope::Local),
            Some(&f.path),
        ))
        .unwrap();
    assert_eq!(
        h.error(&id),
        JobError {
            code: ErrorCode::NeedsTerminal,
            message: "This plugin runs an install command. Install it in a terminal to review \
                      that command first."
                .to_string(),
        }
    );
    assert!(h.changed().is_empty());
}

#[test]
fn marketplace_add_validates_source() {
    let h = Harness::new(|_| ok(r#"{"outcome":"ok","message":"Added"}"#));
    assert_eq!(
        h.core
            .marketplace_action(market(MarketplaceAction::Add, None, Some("-x"))),
        Err(invalid("not a valid source"))
    );
    assert_eq!(
        h.core
            .marketplace_action(market(MarketplaceAction::Add, None, Some("x\ny"))),
        Err(invalid("not a valid source"))
    );
    let missing = h
        .core
        .marketplace_action(market(MarketplaceAction::Add, None, None))
        .unwrap_err();
    assert_eq!(missing.code, ErrorCode::InvalidInput);
    assert_eq!(
        h.core
            .marketplace_action(market(MarketplaceAction::Remove, Some("-m"), None)),
        Err(invalid("not a valid name"))
    );
    assert!(h.calls().is_empty());
    assert!(h.all().is_empty());
}

#[test]
fn plugin_id_validated_before_queue() {
    let h = Harness::new(|_| ok(r#"{"outcome":"ok","message":"Installed"}"#));
    for id in ["a", "-a@m", "a@m\n", "a@b@c"] {
        assert_eq!(
            h.core
                .plugin_action(request(PluginAction::Install, id, Some(Scope::User), None,)),
            Err(invalid("not a plugin id")),
            "{id:?}"
        );
        assert_eq!(
            h.core.plugin_details(id, None),
            Err(invalid("not a plugin id")),
            "{id:?}"
        );
    }
    assert!(h.calls().is_empty());
    assert!(h.seen().is_empty());
    assert!(h.all().is_empty());
}

fn turn_on(id: &str, scope: Option<Scope>) -> ConsentRequest {
    ConsentRequest::TurnOnPlugin {
        id: id.to_string(),
        scope,
    }
}

fn declined() -> JobError {
    JobError {
        code: ErrorCode::Declined,
        message: "Cancelled".to_string(),
    }
}

#[test]
fn turning_a_plugin_on_asks_first() {
    let row = |enabled: bool| json!([{"id": "a@m", "scope": "user", "enabled": enabled}]);
    let enabled_ok = || ok(r#"{"command":"enable","outcome":"ok","message":"Enabled a"}"#);
    let enable = || request(PluginAction::Enable, "a@m", Some(Scope::User), None);
    let enable_args = args(&["plugin", "enable", "a@m", "--json", "--scope", "user"]);

    let h = Harness::new(counted_lists(row(false), row(true), enabled_ok()));
    let id = h.core.plugin_action(enable()).unwrap();
    assert_eq!(h.result(&id), json!({"message": "Enabled a"}));
    assert_eq!(h.seen(), vec![turn_on("a@m", Some(Scope::User))]);
    assert_eq!(
        h.log(),
        vec![
            "run plugin list --json".to_string(),
            "consent".to_string(),
            "run plugin enable a@m --json --scope user".to_string(),
            "run plugin list --json".to_string(),
        ]
    );
    assert_eq!(
        h.calls(),
        vec![list_args(), enable_args.clone(), list_args()]
    );
    assert_eq!(h.changed(), vec![ChangedWhat::Plugins]);

    let h = Harness::with(
        Options {
            consent: false,
            ..Options::default()
        },
        counted_lists(row(false), row(true), enabled_ok()),
    );
    let id = h.core.plugin_action(enable()).unwrap();
    assert_eq!(h.error(&id), declined());
    assert_eq!(h.calls(), vec![list_args()]);
    assert_eq!(h.seen(), vec![turn_on("a@m", Some(Scope::User))]);
    assert!(h.changed().is_empty());

    let h = Harness::new(counted_lists(
        row(true),
        row(false),
        ok(r#"{"command":"disable","outcome":"ok","message":"Disabled a"}"#),
    ));
    let id = h
        .core
        .plugin_action(request(
            PluginAction::Disable,
            "a@m",
            Some(Scope::User),
            None,
        ))
        .unwrap();
    h.result(&id);
    assert!(h.seen().is_empty(), "turning off asked: {:?}", h.seen());

    let h = Harness::new(|_| ok(r#"{"command":"install","outcome":"ok","message":"Installed"}"#));
    let id = h
        .core
        .plugin_action(request(
            PluginAction::Install,
            "a@m",
            Some(Scope::User),
            None,
        ))
        .unwrap();
    h.result(&id);
    assert_eq!(
        h.seen(),
        vec![ConsentRequest::InstallPlugin {
            id: "a@m".to_string(),
            scope: Scope::User,
        }]
    );

    let h = Harness::new(|spec| if is_list(spec) { ok("[]") } else { ok("{}") });
    let id = h.core.plugin_action(enable()).unwrap();
    assert_eq!(h.error(&id), invalid("This plugin is not installed here"));
    assert_eq!(h.calls(), vec![list_args()]);
    assert!(h.seen().is_empty(), "a plugin not installed here asked");
}

#[test]
fn plugin_on_change_names_the_entry() {
    let text = r#""enabledPlugins": { "a@m": true }"#;
    for (scope, place) in [
        (Some(Scope::User), "A plugin turned on at User level"),
        (Some(Scope::Project), "A plugin turned on at Project level"),
        (Some(Scope::Local), "A plugin turned on at Local level"),
        (None, "A plugin turned on where it is installed"),
    ] {
        let change = plugin_on_change("a@m", scope);
        assert_eq!(change.place, place);
        assert_eq!(change.text, text);
        let (title, body, button) = consent_text(&turn_on("a@m", scope));
        assert_eq!(title, "Save a code change?");
        assert!(body.contains(place) && body.contains(text), "{body}");
        assert_eq!(button, "Turn on");
        for shown in [&title, &body, &button] {
            no_brand(shown);
        }
    }
}
