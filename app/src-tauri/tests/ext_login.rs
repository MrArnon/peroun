use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use peroun_cli::run::{Output, RunError, RunSpec};
use peroun_lib::{
    Consent, ConsentRequest, CoreConfig, ErrorCode, ExtEvent, ExtensionsCore, LoginOpened,
    LoginVia, Runner,
};
use peroun_secrets::SecretStore;
use serde_json::json;

fn mcp_help() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/release-1-1-1/mcp/help.txt");
    let text = fs::read_to_string(path).unwrap();
    let start = text.find("Usage:").unwrap();
    let end = text.find("$ claude mcp login").unwrap();
    text[start..end].to_string()
}

struct NoRunner {
    calls: Mutex<usize>,
}

impl Runner for NoRunner {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError> {
        *self.calls.lock().unwrap() += 1;
        if spec.args != ["mcp", "--help"] {
            return Err(RunError::Spawn);
        }
        Ok(Output {
            code: Some(0),
            stdout: mcp_help().into_bytes(),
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
    other: PathBuf,
    agent: PathBuf,
    runner: Arc<NoRunner>,
    events: Arc<Mutex<Vec<ExtEvent>>>,
}

fn harness() -> Harness {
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
    let agent = bin.join("agent");
    fs::write(&agent, "").unwrap();
    let runner = Arc::new(NoRunner {
        calls: Mutex::new(0),
    });
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let known = vec![work.clone()];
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
        other,
        agent,
        runner,
        events,
    }
}

#[test]
fn login_spec_args_and_title() {
    let h = harness();
    let folder = h.work.to_string_lossy().into_owned();

    let login = h
        .core
        .login_spec("demo-oauth", Some(folder.as_str()), 100, 30, false)
        .unwrap();
    assert_eq!(login.spec.program, h.agent);
    assert_eq!(login.spec.args, ["mcp", "login", "demo-oauth"]);
    assert!(!login.spec.args.iter().any(|a| a == "--no-browser"));
    assert_eq!(
        fs::canonicalize(&login.spec.cwd).unwrap(),
        fs::canonicalize(&h.work).unwrap()
    );
    assert_eq!((login.spec.cols, login.spec.rows), (100, 30));
    assert_eq!(login.title, "Sign in: demo-oauth");
    assert!(login.hint.is_none());
    assert!(matches!(login.via, LoginVia::Login));

    let everywhere = h
        .core
        .login_spec("demo-oauth", None, 80, 24, false)
        .unwrap();
    assert_eq!(
        fs::canonicalize(&everywhere.spec.cwd).unwrap(),
        fs::canonicalize(&h.home).unwrap()
    );
    assert_eq!(everywhere.title, "Sign in: demo-oauth");

    for bad in ["-x", "a b", "demo\n", "", "demo\u{202e}"] {
        let error = h.core.login_spec(bad, None, 80, 24, false).err().unwrap();
        assert_eq!(error.code, ErrorCode::InvalidInput, "{bad:?}");
    }
    let unknown = h
        .core
        .login_spec(
            "demo-oauth",
            Some(h.other.to_string_lossy().as_ref()),
            80,
            24,
            false,
        )
        .err()
        .unwrap();
    assert_eq!(unknown.code, ErrorCode::UnknownFolder);

    assert_eq!(*h.runner.calls.lock().unwrap(), 1);
    assert!(h.events.lock().unwrap().is_empty());

    let opened = LoginOpened {
        pty_id: "pty-7".into(),
        hint: None,
        via: LoginVia::Login,
    };
    assert_eq!(
        serde_json::to_value(opened).unwrap(),
        json!({ "ptyId": "pty-7", "hint": null, "via": "login" })
    );
}
