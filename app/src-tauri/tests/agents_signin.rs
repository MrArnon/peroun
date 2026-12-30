use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_agents::resolve::{Launch, Resolved, resolve};
use peroun_lib::agent::acp;
use peroun_lib::agent::commands::AgentState;
use peroun_lib::agents::consent::command_line;
use peroun_lib::agents::settings as cmd;
use peroun_lib::agents::signin::{
    AuthMethodRecord, auth_status_with, sign_in_terminal_described_with,
    sign_in_terminal_for_agent_with, sign_in_terminal_with, sign_in_with, sign_out_with,
    terminal_command,
};
use peroun_lib::agents::{AgentConsent, AgentsState};
use peroun_lib::config::confirm::confirm_fits;
use peroun_lib::editor::consent::EditConsent;
use peroun_lib::{AgentHost, PtyHub, SidecarSpec, StartRequest};
use peroun_paths::{Env, Os};
use serde_json::{Value, json};
use tauri::Manager;
use tauri::async_runtime::block_on;
use tauri::test::{mock_builder, mock_context, noop_assets};

type Events = Arc<Mutex<Vec<(String, Value)>>>;

const WAIT: Duration = Duration::from_secs(20);
const NOT_TERMINAL: &str = "This sign-in method does not run in a terminal";
const TOO_LONG: &str = "This sign-in command is too long to show";
const AGENT_ID: &str = "custom-1";

const SECTION_8: &[&str] = &[
    "PATH",
    "PATHEXT",
    "NODE_OPTIONS",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "NODE_EXTRA_CA_CERTS",
    "NODE_TLS_REJECT_UNAUTHORIZED",
    "GIT_SSL_NO_VERIFY",
    "DYLD_INSERT_LIBRARIES",
    "DYLD_FAKE_NAME",
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "LD_FAKE_NAME",
];

const A28: &[&str] = &[
    "NODE_PATH",
    "BASH_ENV",
    "ENV",
    "ZDOTDIR",
    "PYTHONPATH",
    "PYTHONSTARTUP",
    "PYTHONHOME",
    "RUBYOPT",
    "PERL5OPT",
    "JAVA_TOOL_OPTIONS",
    "_JAVA_OPTIONS",
    "ELECTRON_RUN_AS_NODE",
    "COMSPEC",
    "SystemRoot",
];

fn tests_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn host_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

// Windows keeps the path as given: its canonical form starts with `\\?\`, which is not plain.
fn plain(path: &Path) -> PathBuf {
    if cfg!(windows) {
        path.to_path_buf()
    } else {
        fs::canonicalize(path).unwrap()
    }
}

fn same_folder(a: &Path, b: &Path) -> bool {
    fs::canonicalize(a).unwrap() == fs::canonicalize(b).unwrap()
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

fn wait_for<T>(limit: Duration, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        if let Some(v) = f() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    f()
}

#[derive(Default)]
struct FakeConsent {
    yes: bool,
    asked: Mutex<Vec<(String, String)>>,
}

impl FakeConsent {
    fn answering(yes: bool) -> Self {
        FakeConsent {
            yes,
            asked: Mutex::default(),
        }
    }

    fn asked(&self) -> Vec<(String, String)> {
        self.asked.lock().unwrap().clone()
    }

    fn shown(&self) -> String {
        let asked = self.asked();
        assert_eq!(asked.len(), 1, "{asked:?}");
        format!("{}\n{}", asked[0].0, asked[0].1)
    }
}

impl EditConsent for FakeConsent {
    fn confirm_delete(&self, _name: &str, _folder_items: Option<(u32, bool)>) -> bool {
        panic!("a sign-in never asks to delete")
    }

    fn confirm_discard(&self, _names: &[String], _kept: &[String], _hunk: bool) -> bool {
        panic!("a sign-in never asks to discard")
    }

    fn confirm_run(&self, title: &str, text: &str) -> bool {
        self.asked
            .lock()
            .unwrap()
            .push((title.to_string(), text.to_string()));
        self.yes
    }
}

struct StartAll;

impl AgentConsent for StartAll {
    fn ask_start(&self, _command: &str, _program: &Path, _launch: &Path) -> bool {
        true
    }

    fn ask_add(&self, _command_line: &str, _editing: bool, _secret_warning: bool) -> bool {
        true
    }

    fn pick_program(&self) -> Option<PathBuf> {
        None
    }
}

fn agent_env(home: &Path) -> Env {
    let mut vars = HashMap::new();
    vars.insert("FAKE_AGENT_ONLY".to_string(), "from-agent".to_string());
    vars.insert("SAMPLE_LOGIN_MODE".to_string(), "agent".to_string());
    if cfg!(windows) {
        for name in ["SystemRoot", "SYSTEMROOT", "windir"] {
            if let Ok(value) = std::env::var(name) {
                vars.insert(name.to_string(), value);
            }
        }
    }
    Env {
        os: host_os(),
        home: home.to_path_buf(),
        vars,
        path: Vec::new(),
    }
}

fn sidecar(vars: Vec<(String, String)>) -> SidecarSpec {
    SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: tests_dir().join("fake-sidecar-signin.mjs"),
        env: vars,
    }
}

struct Lab {
    host: AgentHost,
    ptys: PtyHub,
    events: Events,
    log: PathBuf,
    out: PathBuf,
    vars: Vec<(String, String)>,
    dir: tempfile::TempDir,
}

type FromOut = Box<dyn Fn(&Path) -> Value>;

#[derive(Default)]
struct Setup {
    auth_events: Option<FromOut>,
    description: Option<FromOut>,
    auth_status: Option<Value>,
    logout: Option<Value>,
}

fn lab(setup: Setup) -> Lab {
    let dir = tempfile::tempdir().unwrap();
    let root = plain(dir.path());
    let log = root.join("requests.jsonl");
    let out = root.join("sign-in-out.json");
    let mut vars = vec![("FAKE_LOG".to_string(), log.to_string_lossy().into_owned())];
    if let Some(f) = &setup.auth_events {
        vars.push(("FAKE_AUTH_EVENTS".to_string(), f(&out).to_string()));
    }
    if let Some(f) = &setup.description {
        vars.push(("FAKE_DESCRIPTION".to_string(), f(&out).to_string()));
    }
    if let Some(v) = &setup.auth_status {
        vars.push(("FAKE_AUTH_STATUS".to_string(), v.to_string()));
    }
    if let Some(v) = &setup.logout {
        vars.push(("FAKE_LOGOUT".to_string(), v.to_string()));
    }
    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let home = root.join("home");
    fs::create_dir_all(&home).unwrap();
    let host = AgentHost::new(sidecar(vars.clone()), move |name, payload| {
        sink.lock().unwrap().push((name.to_string(), payload));
    })
    .with_request_timeout(Duration::from_secs(5))
    .with_env(agent_env(&home));
    Lab {
        host,
        ptys: PtyHub::default(),
        events,
        log,
        out,
        vars,
        dir,
    }
}

impl Lab {
    fn root(&self) -> PathBuf {
        plain(self.dir.path())
    }

    fn work(&self, name: &str) -> PathBuf {
        let path = self.root().join(name);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn home(&self) -> PathBuf {
        self.work("home")
    }

    fn sent(&self, method: &str) -> Vec<Value> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str::<Value>(l).unwrap())
            .filter(|e| e["kind"] == "request" && e["method"] == method)
            .map(|e| e["params"].clone())
            .collect()
    }

    // The session's own program: a placeholder the fake sidecar never runs.
    fn session_launch(&self) -> Launch {
        let bin = self.work("bin");
        let program = bin.join(if cfg!(windows) {
            "fake-agent.exe"
        } else {
            "fake-agent"
        });
        if !program.exists() {
            fs::write(&program, "#!/bin/sh\nexit 0\n").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        let args = strings(&["--fake-acp"]);
        Launch {
            agent_id: AGENT_ID.to_string(),
            name: command_line(&program, &args),
            program,
            args,
        }
    }

    fn start(&self, cwd: &Path) -> String {
        let req: StartRequest = serde_json::from_value(json!({
            "cwd": cwd.to_string_lossy(),
            "agentId": AGENT_ID,
        }))
        .unwrap();
        let key = self.host.start_agent(req, &self.session_launch()).unwrap();
        let seen = wait_for(WAIT, || {
            self.host
                .history(&key)
                .ok()?
                .iter()
                .any(|e| e["event"]["kind"] == "authRequired")
                .then_some(())
        });
        assert!(seen.is_some(), "no authRequired for {key}");
        key
    }

    fn emitted(&self, key: &str) -> Vec<Value> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter(|(name, p)| name == "agent-event" && p["sessionKey"] == key)
            .map(|(_, p)| p["event"].clone())
            .collect()
    }

    fn signed_in(&self, opened: &str) -> Value {
        let _ = self.ptys.resize(opened, 80, 24);
        let seen = wait_for(WAIT, || {
            let text = fs::read_to_string(&self.out).ok()?;
            serde_json::from_str::<Value>(&text).ok()
        });
        seen.expect("the sign-in program did not run")
    }
}

// The agent the sign-in runs: node with a script that records what it was given.
fn login_launch() -> Launch {
    let program = find_node();
    let args = vec![
        tests_dir()
            .join("fake-sign-in.mjs")
            .to_string_lossy()
            .into_owned(),
        "two words".to_string(),
    ];
    Launch {
        agent_id: AGENT_ID.to_string(),
        name: command_line(&program, &args),
        program,
        args,
    }
}

fn agent_method() -> Value {
    json!({
        "id": "fake-login",
        "name": "Fake login",
        "description": null,
        "terminal": false,
        "args": [],
        "env": {},
    })
}

fn terminal_method(out: &Path) -> Value {
    json!({
        "id": "fake-terminal",
        "name": "Fake terminal",
        "description": null,
        "terminal": true,
        "args": ["--fake-login", "--out", out.to_string_lossy()],
        "env": { "SAMPLE_LOGIN_MODE": "terminal" },
    })
}

fn record(method: Value) -> AuthMethodRecord {
    serde_json::from_value(method).unwrap()
}

fn record_with(args: &[&str], env: &[(&str, &str)]) -> AuthMethodRecord {
    let env: BTreeMap<&str, &str> = env.iter().copied().collect();
    record(json!({
        "id": "fake-terminal",
        "name": "Fake terminal",
        "description": null,
        "terminal": true,
        "args": args,
        "env": env,
    }))
}

fn one_event(out: &Path) -> Value {
    json!([[agent_method(), terminal_method(out)]])
}

fn signing_lab() -> Lab {
    lab(Setup {
        auth_events: Some(Box::new(one_event)),
        ..Setup::default()
    })
}

fn description(out: &Path) -> Value {
    json!({
        "protocolVersion": 1,
        "name": "fake-agent",
        "version": "0.0.0-fake",
        "loadSession": false,
        "listSessions": false,
        "resumeSession": false,
        "closeSession": false,
        "images": false,
        "authStatus": true,
        "logout": true,
        "authMethods": [agent_method(), terminal_method(out)],
    })
}

fn agent_json(launch: &Launch) -> Value {
    json!({
        "program": launch.program.to_string_lossy(),
        "args": launch.args,
        "name": launch.name,
    })
}

fn refused_naming(launch: &Launch, name: &str) {
    let method = record_with(&["--fake-login"], &[(name, "fake-value")]);
    let err = terminal_command(launch, &method, host_os())
        .err()
        .unwrap_or_else(|| panic!("{name} was not refused"));
    assert!(
        err.to_lowercase().contains(&name.to_lowercase()),
        "{name}: {err}"
    );
}

#[test]
fn terminal_sign_in_uses_the_recorded_method() {
    let lab = lab(Setup {
        auth_events: Some(Box::new(|out: &Path| {
            let old = json!({
                "id": "fake-old-terminal",
                "name": "Fake old terminal",
                "description": null,
                "terminal": true,
                "args": ["--old", "--out", out.to_string_lossy()],
                "env": {},
            });
            json!([[old], [agent_method(), terminal_method(out)]])
        })),
        ..Setup::default()
    });
    let cwd = lab.work("work");
    let key = lab.start(&cwd);
    // start() returns at the first event; the old method is stale only once the second is recorded.
    let both = wait_for(WAIT, || {
        let history = lab.host.history(&key).ok()?;
        let auth = history
            .iter()
            .filter(|e| e["event"]["kind"] == "authRequired");
        (auth.count() == 2).then_some(())
    });
    assert!(both.is_some(), "the second authRequired was not recorded");
    let resolver = |_: &str| Some(login_launch());

    let consent = FakeConsent::answering(true);
    let old = sign_in_terminal_with(
        &lab.host,
        &lab.ptys,
        &consent,
        &resolver,
        &key,
        "fake-old-terminal",
    );
    assert_eq!(old.err().as_deref(), Some(NOT_TERMINAL));
    assert!(consent.asked().is_empty());
    assert!(lab.ptys.list().is_empty());

    let opened = sign_in_terminal_with(
        &lab.host,
        &lab.ptys,
        &consent,
        &resolver,
        &key,
        "fake-terminal",
    )
    .unwrap()
    .expect("the terminal did not open");
    let seen = lab.signed_in(&opened.pty_id);
    assert_eq!(
        seen["args"],
        json!([
            "two words",
            "--fake-login",
            "--out",
            lab.out.to_string_lossy()
        ])
    );
    lab.ptys.close_all();
    lab.host.shutdown();
}

#[test]
fn a_method_not_in_the_event_is_refused() {
    let lab = signing_lab();
    let key = lab.start(&lab.work("work"));
    let resolver = |_: &str| Some(login_launch());
    let consent = FakeConsent::answering(true);
    for method in ["fake-missing", "fake-login", ""] {
        let got = sign_in_terminal_with(&lab.host, &lab.ptys, &consent, &resolver, &key, method);
        assert_eq!(got.err().as_deref(), Some(NOT_TERMINAL), "{method:?}");
    }
    let unknown = sign_in_terminal_with(
        &lab.host,
        &lab.ptys,
        &consent,
        &resolver,
        "fake-no-such-session",
        "fake-terminal",
    );
    assert!(unknown.is_err());
    assert!(consent.asked().is_empty());
    assert!(lab.ptys.list().is_empty());
    lab.host.shutdown();
}

#[test]
fn the_launch_is_resolved_again() {
    let lab = signing_lab();
    let key = lab.start(&lab.work("work"));
    let asked_for = Mutex::new(Vec::<String>::new());
    let resolver = |id: &str| {
        asked_for.lock().unwrap().push(id.to_string());
        Some(login_launch())
    };

    let consent = FakeConsent::answering(false);
    let none = sign_in_terminal_with(
        &lab.host,
        &lab.ptys,
        &consent,
        &resolver,
        &key,
        "fake-terminal",
    )
    .unwrap();
    assert!(none.is_none());
    assert_eq!(*asked_for.lock().unwrap(), vec![AGENT_ID.to_string()]);
    let shown = consent.shown();
    let launch = login_launch();
    assert!(
        shown.contains(&launch.program.to_string_lossy().into_owned()),
        "{shown}"
    );
    let session_program = lab.session_launch().program;
    assert!(
        !shown.contains(&session_program.to_string_lossy().into_owned()),
        "{shown}"
    );

    let gone = |_: &str| -> Option<Launch> { None };
    let consent = FakeConsent::answering(true);
    let refused =
        sign_in_terminal_with(&lab.host, &lab.ptys, &consent, &gone, &key, "fake-terminal");
    assert!(refused.is_err());
    assert!(consent.asked().is_empty());
    assert!(lab.ptys.list().is_empty());
    lab.host.shutdown();
}

#[test]
fn method_args_follow_the_launch() {
    let launch = login_launch();
    let method = record_with(
        &["--fake-login", "two more", ""],
        &[("SAMPLE_LOGIN_MODE", "terminal"), ("FAKE_ENV_NOTE", "x")],
    );
    let parts = terminal_command(&launch, &method, host_os()).unwrap();
    assert_eq!(Path::new(&parts.program), launch.program.as_path());
    let mut want = launch.args.clone();
    want.extend(strings(&["--fake-login", "two more", ""]));
    assert_eq!(parts.args, want);
    let env: BTreeMap<String, String> = parts
        .env
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    assert_eq!(
        env,
        BTreeMap::from([
            ("FAKE_ENV_NOTE".to_string(), "x".to_string()),
            ("SAMPLE_LOGIN_MODE".to_string(), "terminal".to_string()),
        ])
    );

    let bare = record_with(&[], &[]);
    let parts = terminal_command(&launch, &bare, host_os()).unwrap();
    assert_eq!(parts.args, launch.args);
    assert!(parts.env.is_empty());
}

#[test]
fn trust_variables_refuse_the_method() {
    let launch = login_launch();
    for name in SECTION_8 {
        refused_naming(&launch, name);
        refused_naming(&launch, &name.to_lowercase());
    }
    refused_naming(&launch, "Path");
    refused_naming(&launch, "dyld_fake_name");
    refused_naming(&launch, "ld_fake_name");
    for innocent in ["SAMPLE_LOGIN_MODE", "FAKE_PATH_NOTE", "FAKE_LD_NOTE"] {
        let method = record_with(&["--fake-login"], &[(innocent, "fake-value")]);
        assert!(
            terminal_command(&launch, &method, host_os()).is_ok(),
            "{innocent} was refused"
        );
    }
}

#[test]
fn more_variables_refuse_the_method() {
    let launch = login_launch();
    for name in A28 {
        refused_naming(&launch, name);
        refused_naming(&launch, &name.to_lowercase());
        refused_naming(&launch, &name.to_uppercase());
    }
    for innocent in ["FAKE_ENV_NOTE", "ENVIRONMENT_FAKE", "FAKE_COMSPEC_NOTE"] {
        let method = record_with(&["--fake-login"], &[(innocent, "fake-value")]);
        assert!(
            terminal_command(&launch, &method, host_os()).is_ok(),
            "{innocent} was refused"
        );
    }
}

#[test]
fn hidden_characters_refuse_the_method() {
    let launch = login_launch();
    for arg in [
        "fake\u{202E}gnp",
        "fake\u{E0041}",
        "fake\u{200B}x",
        "fake\u{7}",
        "fake\u{1b}[31m",
        "fake\nline",
    ] {
        let method = record_with(&["--fake-login", arg], &[]);
        assert!(
            terminal_command(&launch, &method, host_os()).is_err(),
            "{arg:?} was not refused"
        );
    }
    for (name, value) in [
        ("FAKE_LOGIN_MODE", "fake\u{202E}"),
        ("FAKE_LOGIN_MODE", "fake\u{0}"),
        ("FAKE\u{202E}MODE", "x"),
        ("FAKE\u{E0041}MODE", "x"),
    ] {
        let method = record_with(&["--fake-login"], &[(name, value)]);
        assert!(
            terminal_command(&launch, &method, host_os()).is_err(),
            "{name:?}={value:?} was not refused"
        );
    }
    let mut hidden_launch = login_launch();
    hidden_launch.args.push("fake\u{202E}".to_string());
    let method = record_with(&["--fake-login"], &[]);
    assert!(terminal_command(&hidden_launch, &method, host_os()).is_err());
}

#[test]
fn the_question_shows_the_command_word_for_word() {
    let lab = signing_lab();
    let key = lab.start(&lab.work("work"));
    let resolver = |_: &str| Some(login_launch());
    let consent = FakeConsent::answering(false);
    let got = sign_in_terminal_with(
        &lab.host,
        &lab.ptys,
        &consent,
        &resolver,
        &key,
        "fake-terminal",
    )
    .unwrap();
    assert!(got.is_none());

    let launch = login_launch();
    let mut words = launch.args.clone();
    words.extend(strings(&["--fake-login", "--out"]));
    words.push(lab.out.to_string_lossy().into_owned());
    let line = command_line(&launch.program, &words);
    let shown = consent.shown();
    assert!(
        shown.contains(&format!("Sign in to {} in a terminal tab:", launch.name)),
        "{shown}"
    );
    assert!(shown.contains(&line), "{shown}\n---\n{line}");
    assert!(shown.contains("\"two words\""), "{shown}");
    assert!(shown.contains("SAMPLE_LOGIN_MODE=terminal"), "{shown}");
    assert!(shown.contains("It runs as you."), "{shown}");

    let long = "a".repeat(4_000);
    let many: Vec<&str> = std::iter::repeat_n(long.as_str(), 32).collect();
    let huge = record_with(&many, &[]);
    assert!(!confirm_fits(&command_line(
        &launch.program,
        &strings(&many)
    )));
    let consent = FakeConsent::answering(true);
    let err = sign_in_terminal_for_agent_with(
        &lab.host,
        &lab.ptys,
        &consent,
        &launch,
        &huge,
        &lab.home(),
    )
    .unwrap_err();
    assert_eq!(err, TOO_LONG);
    assert!(consent.asked().is_empty());
    assert!(lab.ptys.list().is_empty());
    lab.host.shutdown();
}

#[test]
fn cancel_starts_nothing() {
    let lab = signing_lab();
    let key = lab.start(&lab.work("work"));
    let resolver = |_: &str| Some(login_launch());
    let consent = FakeConsent::answering(false);
    let got = sign_in_terminal_with(
        &lab.host,
        &lab.ptys,
        &consent,
        &resolver,
        &key,
        "fake-terminal",
    )
    .unwrap();
    assert!(got.is_none());
    assert_eq!(consent.asked().len(), 1);

    let home = sign_in_terminal_for_agent_with(
        &lab.host,
        &lab.ptys,
        &consent,
        &login_launch(),
        &record(terminal_method(&lab.out)),
        &lab.home(),
    )
    .unwrap();
    assert!(home.is_none());
    assert_eq!(consent.asked().len(), 2);

    std::thread::sleep(Duration::from_millis(1_500));
    assert!(lab.ptys.list().is_empty());
    assert!(!lab.out.exists());
    lab.host.shutdown();
}

#[test]
fn run_opens_a_titled_terminal_in_the_session_folder() {
    let lab = signing_lab();
    let cwd = lab.work("work");
    let key = lab.start(&cwd);
    let resolver = |_: &str| Some(login_launch());
    let consent = FakeConsent::answering(true);
    let opened = sign_in_terminal_with(
        &lab.host,
        &lab.ptys,
        &consent,
        &resolver,
        &key,
        "fake-terminal",
    )
    .unwrap()
    .expect("the terminal did not open");

    let title = format!("Sign in: {}", login_launch().name);
    assert_eq!(opened.title, title);
    assert_eq!(
        serde_json::to_value(&opened).unwrap(),
        json!({ "ptyId": opened.pty_id, "title": title })
    );
    let listed = lab.ptys.list();
    let info = listed
        .iter()
        .find(|i| i.id == opened.pty_id)
        .expect("the terminal is not listed");
    assert_eq!(info.title.as_deref(), Some(title.as_str()));

    let seen = lab.signed_in(&opened.pty_id);
    assert!(
        same_folder(Path::new(seen["cwd"].as_str().unwrap()), &cwd),
        "{seen}"
    );
    assert_eq!(seen["env"]["FAKE_AGENT_ONLY"], "from-agent");
    assert_eq!(seen["env"]["SAMPLE_LOGIN_MODE"], "terminal");
    assert!(lab.sent("session/authenticate").is_empty());
    lab.ptys.close_all();
    lab.host.shutdown();
}

#[test]
fn settings_sign_in_runs_in_the_home_folder() {
    let lab = signing_lab();
    let home = lab.home();
    let launch = login_launch();
    let consent = FakeConsent::answering(true);
    let opened = sign_in_terminal_for_agent_with(
        &lab.host,
        &lab.ptys,
        &consent,
        &launch,
        &record(terminal_method(&lab.out)),
        &home,
    )
    .unwrap()
    .expect("the terminal did not open");
    assert_eq!(opened.title, format!("Sign in: {}", launch.name));
    let seen = lab.signed_in(&opened.pty_id);
    assert!(
        same_folder(Path::new(seen["cwd"].as_str().unwrap()), &home),
        "{seen}"
    );
    assert_eq!(seen["env"]["SAMPLE_LOGIN_MODE"], "terminal");
    lab.ptys.close_all();

    sign_in_with(&lab.host, &launch, "fake-login", &home).unwrap();
    assert_eq!(
        lab.sent("agent/signIn"),
        vec![json!({
            "agent": agent_json(&launch),
            "cwd": home.to_string_lossy(),
            "methodId": "fake-login",
        })]
    );
    lab.host.shutdown();
}

#[test]
fn settings_terminal_sign_in_uses_the_core_s_description() {
    let lab = lab(Setup {
        description: Some(Box::new(description)),
        ..Setup::default()
    });
    let home = lab.home();
    let launch = login_launch();
    let consent = FakeConsent::answering(true);
    let opened = sign_in_terminal_described_with(
        &lab.host,
        &lab.ptys,
        &consent,
        &launch,
        "fake-terminal",
        &home,
    )
    .unwrap()
    .expect("the terminal did not open");
    let seen = lab.signed_in(&opened.pty_id);
    assert_eq!(
        seen["args"],
        json!([
            "two words",
            "--fake-login",
            "--out",
            lab.out.to_string_lossy()
        ])
    );
    assert_eq!(
        lab.sent("agent/describe"),
        vec![json!({ "agent": agent_json(&launch), "cwd": home.to_string_lossy() })]
    );
    lab.ptys.close_all();

    let declined = FakeConsent::answering(false);
    let again = sign_in_terminal_described_with(
        &lab.host,
        &lab.ptys,
        &declined,
        &launch,
        "fake-terminal",
        &home,
    )
    .unwrap();
    assert!(again.is_none());
    assert_eq!(lab.sent("agent/describe").len(), 1, "described again");

    for method in ["fake-login", "fake-missing"] {
        let got = sign_in_terminal_described_with(
            &lab.host, &lab.ptys, &declined, &launch, method, &home,
        );
        assert_eq!(got.err().as_deref(), Some(NOT_TERMINAL), "{method}");
    }
    assert_eq!(declined.asked().len(), 1);
    lab.host.shutdown();
}

fn without_args_and_env(methods: &Value) {
    let methods = methods.as_array().expect("no method list");
    assert!(!methods.is_empty());
    for m in methods {
        let fields = m.as_object().unwrap();
        assert!(!fields.contains_key("args"), "{m}");
        assert!(!fields.contains_key("env"), "{m}");
        for kept in ["id", "name", "description", "terminal"] {
            assert!(fields.contains_key(kept), "{kept} missing: {m}");
        }
    }
}

#[test]
fn args_and_env_never_reach_the_page() {
    let lab = lab(Setup {
        auth_events: Some(Box::new(one_event)),
        description: Some(Box::new(description)),
        ..Setup::default()
    });
    let key = lab.start(&lab.work("work"));
    let shown = wait_for(WAIT, || {
        lab.emitted(&key)
            .into_iter()
            .find(|e| e["kind"] == "authRequired")
    })
    .expect("no authRequired reached the page");
    without_args_and_env(&shown["methods"]);
    for (_, payload) in lab.events.lock().unwrap().iter() {
        let text = payload.to_string();
        assert!(!text.contains("--fake-login"), "{text}");
        assert!(!text.contains("SAMPLE_LOGIN_MODE"), "{text}");
    }
    let kept = lab
        .host
        .history(&key)
        .unwrap()
        .into_iter()
        .map(|e| e["event"].clone())
        .find(|e| e["kind"] == "authRequired")
        .unwrap();
    assert_eq!(kept["methods"][1]["args"][0], "--fake-login");
    assert_eq!(kept["methods"][1]["env"]["SAMPLE_LOGIN_MODE"], "terminal");

    let config = lab.work("config");
    let agents = AgentsState::load(config);
    let program = lab.session_launch().program;
    let id = {
        let mut s = agents.settings.lock().unwrap();
        peroun_agents::custom::add_custom(&mut s, "Fake agent", program, vec![]).unwrap()
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    let resolved = resolve(&agents.settings.lock().unwrap(), &id, &path, None);
    let launch = match resolved {
        Resolved::Ready(launch) | Resolved::NeedsConsent(launch) => launch,
        other => panic!("{other:?}"),
    };
    cmd::ensure_consent(&agents, &launch, &StartAll).unwrap();

    let app = mock_builder().build(mock_context(noop_assets())).unwrap();
    app.manage(agents);
    let (vars, home) = (lab.vars.clone(), lab.home());
    app.manage(AgentState::new(move || {
        let host = AgentHost::new(sidecar(vars.clone()), |_, _| {})
            .with_request_timeout(Duration::from_secs(5))
            .with_env(agent_env(&home));
        (host, None)
    }));
    let answer = block_on(acp::agents_describe(app.handle().clone(), id)).unwrap();
    let answer = serde_json::to_value(answer).unwrap();
    without_args_and_env(&answer["authMethods"]);
    assert!(!answer.to_string().contains("--fake-login"), "{answer}");
    lab.host.shutdown();
}

#[test]
fn sign_out_asks_natively() {
    let lab = lab(Setup {
        logout: Some(json!({ "supported": true })),
        ..Setup::default()
    });
    let home = lab.home();
    let launch = login_launch();

    let cancel = FakeConsent::answering(false);
    let answer = sign_out_with(&lab.host, &cancel, &launch, &home).unwrap();
    assert_eq!(
        serde_json::to_value(answer).unwrap(),
        json!({ "supported": true, "done": false })
    );
    assert!(lab.sent("agent/logout").is_empty());
    let shown = cancel.shown();
    assert!(
        shown.contains(&format!("Sign out of {}?", launch.name)),
        "{shown}"
    );
    assert!(
        shown.contains("Its open sessions may stop working until you sign in again."),
        "{shown}"
    );

    let run = FakeConsent::answering(true);
    let answer = sign_out_with(&lab.host, &run, &launch, &home).unwrap();
    assert_eq!(
        serde_json::to_value(answer).unwrap(),
        json!({ "supported": true, "done": true })
    );
    assert_eq!(run.asked().len(), 1);
    assert_eq!(
        lab.sent("agent/logout"),
        vec![json!({ "agent": agent_json(&launch), "cwd": home.to_string_lossy() })]
    );
    lab.host.shutdown();
}

#[test]
fn status_is_not_asked_for_undescribed_agents() {
    let lab = lab(Setup {
        description: Some(Box::new(description)),
        auth_status: Some(json!({ "state": "authenticated", "account": "Fake account" })),
        ..Setup::default()
    });
    let home = lab.home();
    let launch = login_launch();

    let answer = auth_status_with(&lab.host, &launch, &home, false).unwrap();
    let answer = serde_json::to_value(answer).unwrap();
    assert_eq!(answer["state"], "notChecked", "{answer}");
    assert!(lab.sent("agent/authStatus").is_empty());

    let checked = auth_status_with(&lab.host, &launch, &home, true).unwrap();
    assert_eq!(
        serde_json::to_value(checked).unwrap(),
        json!({ "state": "authenticated", "account": "Fake account" })
    );
    assert_eq!(
        lab.sent("agent/authStatus"),
        vec![json!({ "agent": agent_json(&launch), "cwd": home.to_string_lossy() })]
    );

    let mut other = login_launch();
    other.args.push("--fake-other".to_string());
    other.name = command_line(&other.program, &other.args);
    let before = auth_status_with(&lab.host, &other, &home, false).unwrap();
    assert_eq!(serde_json::to_value(before).unwrap()["state"], "notChecked");
    assert_eq!(lab.sent("agent/authStatus").len(), 1);
    lab.host.describe_agent(&other, &home).unwrap();
    let after = auth_status_with(&lab.host, &other, &home, false).unwrap();
    assert_eq!(
        serde_json::to_value(after).unwrap()["state"],
        "authenticated"
    );
    assert_eq!(lab.sent("agent/authStatus").len(), 2);
    lab.host.shutdown();
}

#[test]
fn methods_with_bad_names_or_too_much_are_refused() {
    const BAD_NAME: &str = "This sign-in method sets a variable with an invalid name";
    const TOO_MANY: &str = "This sign-in method has too many or too long arguments or variables";
    const WINDOWS_UNSAFE: &str =
        "This agent's command cannot be run safely on Windows; choose its .exe instead";
    let launch = login_launch();
    let refused = |method: &AuthMethodRecord| terminal_command(&launch, method, host_os());

    for name in ["", "FAKE=NAME"] {
        let method = record_with(&[], &[(name, "fake value")]);
        assert_eq!(refused(&method), Err(BAD_NAME.to_string()), "{name:?}");
    }
    let many: Vec<String> = (0..33).map(|i| format!("--fake-{i}")).collect();
    let words: Vec<&str> = many.iter().map(String::as_str).collect();
    let long = "x".repeat(4_097);
    let names: Vec<String> = (0..65).map(|i| format!("FAKE_VAR_{i}")).collect();
    let vars: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "v")).collect();
    for method in [
        record_with(&words, &[]),
        record_with(&[long.as_str()], &[]),
        record_with(&[], &[("FAKE_LONG", long.as_str())]),
        record_with(&[], &vars),
    ] {
        assert_eq!(refused(&method), Err(TOO_MANY.to_string()));
    }

    let method = record_with(&["--fake-login"], &[]);
    let on_windows = |program: &str| {
        let launch = Launch {
            program: PathBuf::from(program),
            ..launch.clone()
        };
        terminal_command(&launch, &method, Os::Windows).map(|parts| parts.program)
    };
    for program in [
        r"\\fake-server\share\fake-agent.exe",
        "//fake-server/share/fake-agent.exe",
        r"C:\fake\bin\fake-agent.ps1",
        r"C:\fake\bin\fake-agent",
    ] {
        assert_eq!(
            on_windows(program),
            Err(WINDOWS_UNSAFE.to_string()),
            "{program}"
        );
    }
    let exe = r"C:\fake\bin\FAKE-AGENT.EXE";
    assert_eq!(on_windows(exe), Ok(PathBuf::from(exe)));
}

#[test]
fn a_windows_shim_runs_through_cmd_with_its_words_kept() {
    const WINDOWS_UNSAFE: &str =
        "This agent's command cannot be run safely on Windows; choose its .exe instead";
    let method = record_with(&["--fake-login"], &[]);
    let run = |program: &str, args: &[&str]| {
        let launch = Launch {
            agent_id: AGENT_ID.to_string(),
            name: "fake agent".to_string(),
            program: PathBuf::from(program),
            args: strings(args),
        };
        terminal_command(&launch, &method, Os::Windows)
            .map(|parts| (parts.program.to_string_lossy().into_owned(), parts.args))
    };

    let (program, args) = run(r"C:\fake\bin\fake-agent.cmd", &["--fake-acp"]).unwrap();
    assert!(
        program.to_ascii_lowercase().ends_with(r"\system32\cmd.exe"),
        "{program}"
    );
    let root = &program[..program.len() - r"\System32\cmd.exe".len()];
    assert!(
        root.len() >= 3 && root.as_bytes()[1] == b':' && root.as_bytes()[2] == b'\\',
        "{program}"
    );
    assert_eq!(
        args,
        strings(&[
            "/d",
            "/s",
            "/c",
            r"C:\fake\bin\fake-agent.cmd",
            "--fake-acp",
            "--fake-login"
        ])
    );

    let (_, args) = run(r"C:\fake tools\fake-agent.BAT", &[]).unwrap();
    assert_eq!(
        args,
        strings(&[
            "/d",
            "/s",
            "/c",
            "call",
            r"C:\fake tools\fake-agent.BAT",
            "--fake-login"
        ])
    );

    for (program, words) in [
        (r"C:\fake\bin\fake&agent.cmd", &[][..]),
        (r"C:\fake\bin\fake-agent.cmd", &["a|b"][..]),
        (r"C:\fake\bin\fake-agent.cmd", &["100%"][..]),
        (r"C:\fake\bin\fake-agent.cmd", &["trailing\\"][..]),
    ] {
        assert_eq!(
            run(program, words),
            Err(WINDOWS_UNSAFE.to_string()),
            "{program} {words:?}"
        );
    }
}

#[cfg(windows)]
#[test]
fn cmd_shims_follow_the_character_rule() {
    let dir = tempfile::tempdir().unwrap();
    let shim = dir.path().join("fake-agent.cmd");
    fs::write(&shim, "@echo off\r\nexit /b 0\r\n").unwrap();
    let args = strings(&["--fake-acp"]);
    let launch = Launch {
        agent_id: AGENT_ID.to_string(),
        name: command_line(&shim, &args),
        program: shim.clone(),
        args,
    };
    let method = record_with(&["--fake-login", "two words"], &[]);
    let parts = terminal_command(&launch, &method, Os::Windows).unwrap();
    let program = Path::new(&parts.program);
    assert!(
        program
            .file_name()
            .unwrap()
            .to_string_lossy()
            .eq_ignore_ascii_case("cmd.exe"),
        "{}",
        program.display()
    );
    assert!(
        program
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .eq_ignore_ascii_case("System32"),
        "{}",
        program.display()
    );
    let lower: Vec<String> = parts.args.iter().map(|a| a.to_lowercase()).collect();
    assert_eq!(&lower[..3], &["/d", "/s", "/c"], "{:?}", parts.args);
    let rest = parts.args[3..].join(" ");
    assert!(
        rest.contains(&shim.to_string_lossy().into_owned()),
        "{rest}"
    );
    assert!(rest.contains("--fake-login"), "{rest}");

    let amp = record_with(&["--fake-login", "a&b"], &[]);
    assert!(terminal_command(&launch, &amp, Os::Windows).is_err());

    for name in ["fake-agent.ps1", "fake-agent.vbs"] {
        let other = dir.path().join(name);
        fs::write(&other, "fake").unwrap();
        let refused = Launch {
            program: other,
            ..launch.clone()
        };
        assert!(
            terminal_command(&refused, &method, Os::Windows).is_err(),
            "{name}"
        );
    }

    let exe = dir.path().join("fake-agent.exe");
    fs::write(&exe, "fake").unwrap();
    let plain = Launch {
        program: exe.clone(),
        ..launch.clone()
    };
    let parts = terminal_command(&plain, &method, Os::Windows).unwrap();
    assert_eq!(Path::new(&parts.program), exe.as_path());
}
