use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, SystemTime};

use peroun_cli::run::{Output, RunError, RunSpec};
use peroun_lib::{
    Consent, ConsentRequest, CoreConfig, ErrorCode, ExtEvent, ExtensionsCore, JobError,
    LoginOpened, LoginVia, PtySpec, Runner,
};
use peroun_secrets::SecretStore;
use serde_json::{Value, json};

const PLUGIN_SERVER: &str = "plugin:sample-plugin:remote";

fn fixture_help() -> String {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/release-1-1-1/mcp/help.txt");
    let text = fs::read_to_string(path).unwrap();
    let mut sections = text.split("$ claude ");
    sections.next();
    let first = sections.next().unwrap();
    let body = first.split_once('\n').unwrap().1;
    assert!(body.contains("login [options] <name>"), "{body}");
    body.to_string()
}

fn help_without_login() -> String {
    let mut out = String::new();
    let mut skipping = false;
    for line in fixture_help().lines() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        if trimmed.starts_with("login ") {
            skipping = true;
            continue;
        }
        if skipping && indent > 10 {
            continue;
        }
        skipping = false;
        out.push_str(line);
        out.push('\n');
    }
    assert!(!out.contains("login"), "{out}");
    assert!(out.contains("logout <name>"), "{out}");
    out
}

#[derive(Debug, Clone, Copy)]
enum HelpFailure {
    RunnerError,
    ExitOne,
}

struct HelpRunner {
    help: Mutex<String>,
    runs: Mutex<Vec<RunSpec>>,
    fail_once: Mutex<Option<HelpFailure>>,
}

impl HelpRunner {
    fn help_runs(&self) -> usize {
        self.runs.lock().unwrap().len()
    }
}

impl Runner for HelpRunner {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError> {
        self.runs.lock().unwrap().push(spec.clone());
        assert_eq!(spec.args, ["mcp", "--help"], "only the help runs");
        match self.fail_once.lock().unwrap().take() {
            Some(HelpFailure::RunnerError) => return Err(RunError::Spawn),
            Some(HelpFailure::ExitOne) => {
                return Ok(Output {
                    code: Some(1),
                    stdout: Vec::new(),
                    stderr: "fake-help-failure".into(),
                    stderr_truncated: false,
                });
            }
            None => {}
        }
        Ok(Output {
            code: Some(0),
            stdout: self.help.lock().unwrap().as_bytes().to_vec(),
            stderr: String::new(),
            stderr_truncated: false,
        })
    }
}

struct NoConsent;

impl Consent for NoConsent {
    fn confirm(&self, _request: &ConsentRequest) -> bool {
        false
    }
}

struct NoStore;

impl SecretStore for NoStore {
    fn get(&self, _id: &str) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn set(&self, _id: &str, _secret: &str) -> Result<(), String> {
        Err("not used".into())
    }

    fn delete(&self, _id: &str) -> Result<(), String> {
        Ok(())
    }
}

struct Harness {
    core: ExtensionsCore,
    _root: tempfile::TempDir,
    home: PathBuf,
    work: PathBuf,
    second: PathBuf,
    other: PathBuf,
    agent: PathBuf,
    runner: Arc<HelpRunner>,
    events: Arc<Mutex<Vec<ExtEvent>>>,
}

fn harness_with(help: String) -> Harness {
    let root = tempfile::tempdir().unwrap();
    let dir = |name: &str| {
        let d = root.path().join(name);
        fs::create_dir_all(&d).unwrap();
        d
    };
    let home = dir("home");
    let work = dir("work");
    let second = dir("second");
    let other = dir("other");
    let bin = dir("bin");
    let agent = bin.join("agent");
    fs::write(&agent, "").unwrap();
    let runner = Arc::new(HelpRunner {
        help: Mutex::new(help),
        runs: Mutex::new(Vec::new()),
        fail_once: Mutex::new(None),
    });
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let known = vec![work.clone(), second.clone()];
    let core = ExtensionsCore::new(CoreConfig {
        program: Some(agent.clone()),
        home: home.clone(),
        env_extra: Vec::new(),
        runner: runner.clone(),
        consent: Arc::new(NoConsent),
        known: Arc::new(move || known.clone()),
        emit: Arc::new(move |event: ExtEvent| sink.lock().unwrap().push(event)),
        secrets: Arc::new(NoStore),
        mcp_helper: bin.join("peroun-mcp-env"),
        settings_file: root.path().join("extensions.json"),
        pick_program: Arc::new(|| None),
        clock: Arc::new(|| 1_767_000_000_000),
        sessions: Arc::new(Vec::<(String, PathBuf)>::new),
    });
    Harness {
        core,
        _root: root,
        home,
        work,
        second,
        other,
        agent,
        runner,
        events,
    }
}

fn harness() -> Harness {
    harness_with(fixture_help())
}

fn folder(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn same_dir(a: &Path, b: &Path) -> bool {
    fs::canonicalize(a).unwrap() == fs::canonicalize(b).unwrap()
}

macro_rules! sign_in {
    ($h:expr, $name:expr, $agent:expr) => {{
        let work = folder(&$h.work);
        let name: &str = $name;
        $h.core
            .login_spec(name, Some(work.as_str()), 100, 30, $agent)
            .unwrap_or_else(|e| panic!("{name:?}: {e:?}"))
    }};
}

fn hint_for(name: &str) -> String {
    format!(
        "In the terminal, type /mcp, pick {name} and choose its sign-in. \
         Peroun reconnects it in your open sessions when you come back."
    )
}

macro_rules! assert_login {
    ($h:expr, $login:expr, $name:expr) => {{
        let (h, login, name): (&Harness, _, &str) = ($h, $login, $name);
        assert!(matches!(login.via, LoginVia::Login), "{name}: the login");
        assert_eq!(login.spec.program, h.agent);
        assert_eq!(login.spec.args, ["mcp", "login", name]);
        assert!(same_dir(&login.spec.cwd, &h.work));
        assert_eq!((login.spec.cols, login.spec.rows), (100, 30));
        assert_eq!(login.title, format!("Sign in: {name}"));
        assert!(login.hint.is_none(), "{name}: {:?}", login.hint);
    }};
}

macro_rules! assert_agent {
    ($h:expr, $login:expr, $name:expr) => {{
        let (h, login, name): (&Harness, _, &str) = ($h, $login, $name);
        assert!(matches!(login.via, LoginVia::Agent), "{name}: the agent");
        assert_eq!(login.spec.program, h.agent);
        assert!(login.spec.args.is_empty(), "{name}: {:?}", login.spec.args);
        assert!(same_dir(&login.spec.cwd, &h.work));
        assert_eq!((login.spec.cols, login.spec.rows), (100, 30));
        assert_eq!(login.title, format!("Sign in: {name}"));
        let hint = login
            .hint
            .as_deref()
            .unwrap_or_else(|| panic!("{name}: no hint"));
        assert_eq!(hint.replace('`', ""), hint_for(name));
    }};
}

#[test]
fn the_login_route_when_the_agent_has_it() {
    let h = harness();
    let login = sign_in!(&h, "demo-oauth", false);
    assert_login!(&h, &login, "demo-oauth");
    assert!(!login.spec.args.iter().any(|a| a == "--no-browser"));

    let runs = h.runner.runs.lock().unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].program, h.agent);
    assert_eq!(runs[0].timeout, Duration::from_secs(5));
    drop(runs);

    let opened = LoginOpened {
        pty_id: "pty-7".into(),
        hint: None,
        via: LoginVia::Login,
    };
    assert_eq!(
        serde_json::to_value(opened).unwrap(),
        json!({ "ptyId": "pty-7", "hint": null, "via": "login" })
    );
    assert!(h.events.lock().unwrap().is_empty());
}

#[test]
fn a_configured_server_runs_the_login() {
    let h = harness();
    for name in ["fakehttp", "sample-http", "sample.http_2"] {
        let login = sign_in!(&h, name, false);
        assert_login!(&h, &login, name);
    }
}

#[test]
fn plugin_names_follow_the_ruling() {
    let h = harness();
    for name in [PLUGIN_SERVER, "plugin:other.plugin:remote_2"] {
        let login = sign_in!(&h, name, false);
        assert_agent!(&h, &login, name);
        let forced = sign_in!(&h, name, true);
        assert_agent!(&h, &forced, name);
    }
}

#[test]
fn a_plugin_server_goes_to_the_agent() {
    let h = harness();
    let login = sign_in!(&h, PLUGIN_SERVER, false);
    assert_agent!(&h, &login, PLUGIN_SERVER);
    assert!(!login.spec.args.iter().any(|a| a == "login"));

    let opened = LoginOpened {
        pty_id: "pty-8".into(),
        hint: login.hint.clone(),
        via: login.via,
    };
    let value = serde_json::to_value(opened).unwrap();
    assert_eq!(value["via"], json!("agent"));
    assert_eq!(value["ptyId"], json!("pty-8"));
    assert!(value["hint"].as_str().unwrap().contains(PLUGIN_SERVER));
}

#[test]
fn stdio_servers_follow_the_ruling() {
    let h = harness();
    let login = sign_in!(&h, "localstdio", false);
    assert_login!(&h, &login, "localstdio");
    let forced = sign_in!(&h, "localstdio", true);
    assert_agent!(&h, &forced, "localstdio");
}

#[test]
fn no_mcp_login_opens_the_agent() {
    let h = harness_with(help_without_login());
    let login = sign_in!(&h, "demo-oauth", false);
    assert_agent!(&h, &login, "demo-oauth");
    assert_eq!(h.runner.help_runs(), 1);

    let opened = LoginOpened {
        pty_id: "pty-9".into(),
        hint: login.hint.clone(),
        via: LoginVia::Agent,
    };
    assert_eq!(serde_json::to_value(opened).unwrap()["via"], json!("agent"));
}

#[test]
fn a_help_without_login_goes_to_the_agent() {
    let h = harness_with(help_without_login());
    for name in ["fakehttp", "localstdio", PLUGIN_SERVER] {
        let login = sign_in!(&h, name, false);
        assert_agent!(&h, &login, name);
    }
}

#[test]
fn the_agent_route_has_the_slash_mcp_hint() {
    let h = harness_with(help_without_login());
    let login = sign_in!(&h, "sample-http", false);
    let hint = login.hint.clone().unwrap();
    assert_eq!(
        hint.replace('`', ""),
        "In the terminal, type /mcp, pick sample-http and choose its sign-in. \
         Peroun reconnects it in your open sessions when you come back."
    );
    assert!(hint.contains("sample-http"));
    assert!(!hint.contains("<name>"));

    let h = harness();
    let plugin = sign_in!(&h, PLUGIN_SERVER, false);
    assert_eq!(
        plugin.hint.unwrap().replace('`', ""),
        format!(
            "In the terminal, type /mcp, pick {PLUGIN_SERVER} and choose its sign-in. \
             Peroun reconnects it in your open sessions when you come back."
        )
    );
}

#[test]
fn the_tab_runs_in_the_session_folder() {
    let h = harness();
    let second = folder(&h.second);
    for (name, agent) in [
        ("demo-oauth", false),
        ("demo-oauth", true),
        (PLUGIN_SERVER, false),
    ] {
        let login = h
            .core
            .login_spec(name, Some(second.as_str()), 80, 24, agent)
            .unwrap();
        assert!(same_dir(&login.spec.cwd, &h.second), "{name} {agent}");
        assert_eq!(login.title, format!("Sign in: {name}"));
    }

    let everywhere = h
        .core
        .login_spec("demo-oauth", None, 80, 24, false)
        .unwrap();
    assert!(same_dir(&everywhere.spec.cwd, &h.home));

    let other = folder(&h.other);
    for (name, agent) in [
        ("demo-oauth", false),
        ("demo-oauth", true),
        (PLUGIN_SERVER, false),
    ] {
        let error = h
            .core
            .login_spec(name, Some(other.as_str()), 80, 24, agent)
            .err()
            .unwrap();
        assert_eq!(error.code, ErrorCode::UnknownFolder, "{name} {agent}");
    }
}

#[test]
fn names_are_still_checked() {
    let long = "a".repeat(129);
    let bad = [
        "a b",
        "demo\n",
        "demo\u{7}",
        "demo\u{202e}",
        "demo\u{200b}",
        "a/b",
        "a\\b",
        "-x",
        "--help",
        "",
        long.as_str(),
        "plugin:sample plugin:remote",
        "plugin:sample-plugin:re/mote",
        "plugin:sample-plugin:re\\mote",
        "plugin:sample-plugin:remote\u{7}",
    ];
    for help in [fixture_help(), help_without_login()] {
        let h = harness_with(help);
        let work = folder(&h.work);
        for agent in [false, true] {
            for name in bad {
                let error = h
                    .core
                    .login_spec(name, Some(work.as_str()), 80, 24, agent)
                    .err()
                    .unwrap_or_else(|| panic!("{name:?} accepted, agent: {agent}"));
                assert_eq!(error.code, ErrorCode::InvalidInput, "{name:?} {agent}");
            }
            let plugin = sign_in!(&h, PLUGIN_SERVER, agent);
            assert_agent!(&h, &plugin, PLUGIN_SERVER);
        }
    }

    let h = harness();
    let longest = "a".repeat(128);
    let login = sign_in!(&h, &longest, false);
    assert_login!(&h, &login, &longest);
}

#[test]
fn the_agent_route_on_request() {
    let h = harness();
    for name in ["demo-oauth", "fakehttp", "localstdio"] {
        let login = sign_in!(&h, name, true);
        assert_agent!(&h, &login, name);
    }
    let login = sign_in!(&h, "demo-oauth", false);
    assert_login!(&h, &login, "demo-oauth");
}

#[test]
fn the_help_is_asked_once() {
    let h = harness();
    assert_login!(&h, &sign_in!(&h, "demo-oauth", false), "demo-oauth");
    assert_login!(&h, &sign_in!(&h, "fakehttp", false), "fakehttp");
    assert_eq!(h.runner.help_runs(), 1);

    *h.runner.help.lock().unwrap() = help_without_login();
    let later = SystemTime::now() + Duration::from_secs(3_600);
    fs::File::options()
        .write(true)
        .open(&h.agent)
        .unwrap()
        .set_modified(later)
        .unwrap();

    let after = sign_in!(&h, "demo-oauth", false);
    assert_eq!(h.runner.help_runs(), 2);
    assert_agent!(&h, &after, "demo-oauth");
    sign_in!(&h, "fakehttp", false);
    assert_eq!(h.runner.help_runs(), 2);

    for run in h.runner.runs.lock().unwrap().iter() {
        assert_eq!(run.program, h.agent);
        assert_eq!(run.timeout, Duration::from_secs(5));
    }
}

#[test]
fn a_failed_help_is_asked_again() {
    for failure in [HelpFailure::RunnerError, HelpFailure::ExitOne] {
        let h = harness();
        *h.runner.fail_once.lock().unwrap() = Some(failure);
        let first = sign_in!(&h, "demo-oauth", false);
        assert!(
            matches!(first.via, LoginVia::Agent),
            "{failure:?}: a failed help never offers the login"
        );
        assert!(
            first.spec.args.is_empty(),
            "{failure:?}: {:?}",
            first.spec.args
        );
        let second = sign_in!(&h, "demo-oauth", false);
        assert_login!(&h, &second, "demo-oauth");
        assert_eq!(h.runner.help_runs(), 2, "{failure:?}: asked again");
    }
}

// The terminal opener: records each spec's arguments and title, answers a fake pty id.
struct Opener {
    delay: Duration,
    calls: Mutex<Vec<(Vec<String>, String)>>,
}

impl Opener {
    fn new(delay: Duration) -> Opener {
        Opener {
            delay,
            calls: Mutex::new(Vec::new()),
        }
    }

    fn open(&self, spec: PtySpec, title: String) -> Result<String, JobError> {
        std::thread::sleep(self.delay);
        let mut calls = self.calls.lock().unwrap();
        calls.push((spec.args.clone(), title));
        Ok(format!("pty-fake-mcp-{}", calls.len()))
    }

    fn calls(&self) -> Vec<(Vec<String>, String)> {
        self.calls.lock().unwrap().clone()
    }
}

fn open_login(h: &Harness, name: &str, at: &Path, opener: &Opener, live: bool) -> Value {
    let at = folder(at);
    let open = |spec: PtySpec, title: String| opener.open(spec, title);
    let live = move |_: &str| live;
    let opened = h
        .core
        .open_login(name, Some(at.as_str()), 100, 30, false, &open, &live)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    serde_json::to_value(opened).unwrap()
}

#[test]
fn a_second_server_sign_in_gets_the_live_tab() {
    let h = harness();
    let opener = Opener::new(Duration::ZERO);
    let first = open_login(&h, "demo-oauth", &h.work, &opener, true);
    assert_eq!(first["via"], json!("login"), "{first}");
    let again = open_login(&h, "demo-oauth", &h.work, &opener, true);
    assert_eq!(again, first, "the live login's answer");
    let calls = opener.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].0, ["mcp", "login", "demo-oauth"]);
    assert_eq!(calls[0].1, "Sign in: demo-oauth");

    let fresh = open_login(&h, "demo-oauth", &h.work, &opener, false);
    assert_eq!(opener.calls().len(), 2, "a login that ended opens again");
    assert_ne!(fresh["ptyId"], first["ptyId"]);
}

#[test]
fn two_server_sign_ins_at_once_open_one_tab() {
    let h = harness();
    let opener = Opener::new(Duration::from_millis(500));
    let gate = Barrier::new(2);
    let (h, opener, gate) = (&h, &opener, &gate);
    let ids: Vec<Value> = std::thread::scope(|s| {
        let calls: Vec<_> = (0..2)
            .map(|_| {
                s.spawn(move || {
                    gate.wait();
                    open_login(h, "demo-oauth", &h.work, opener, true)["ptyId"].clone()
                })
            })
            .collect();
        calls.into_iter().map(|c| c.join().unwrap()).collect()
    });
    assert_eq!(opener.calls().len(), 1, "one call to open");
    assert_eq!(ids[0], ids[1], "one ptyId");
}

#[test]
fn server_tabs_are_per_name_and_folder() {
    let h = harness();
    let opener = Opener::new(Duration::ZERO);
    let a = open_login(&h, "demo-oauth", &h.work, &opener, true);
    let b = open_login(&h, "fakehttp", &h.work, &opener, true);
    let c = open_login(&h, "demo-oauth", &h.second, &opener, true);
    assert_eq!(
        opener.calls().len(),
        3,
        "each name and folder opens its own"
    );
    assert_ne!(a["ptyId"], b["ptyId"]);
    assert_ne!(a["ptyId"], c["ptyId"]);
    assert_ne!(b["ptyId"], c["ptyId"]);

    assert_eq!(open_login(&h, "demo-oauth", &h.work, &opener, true), a);
    assert_eq!(open_login(&h, "fakehttp", &h.work, &opener, true), b);
    assert_eq!(open_login(&h, "demo-oauth", &h.second, &opener, true), c);
    assert_eq!(opener.calls().len(), 3);
}
