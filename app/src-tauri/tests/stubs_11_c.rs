// The MCP sign-in stubs P11-T02 leaves for the MCP lane, which deletes this file.
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use peroun_cli::run::{Output, RunError, RunSpec};
use peroun_lib::{
    Consent, ConsentRequest, CoreConfig, ExtEvent, ExtensionsCore, LoginOpened, LoginVia, Runner,
};
use peroun_secrets::SecretStore;
use serde_json::json;

struct NoRunner {
    calls: Mutex<usize>,
}

impl Runner for NoRunner {
    fn run(&self, _spec: &RunSpec) -> Result<Output, RunError> {
        *self.calls.lock().unwrap() += 1;
        Err(RunError::Spawn)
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

fn core(root: &tempfile::TempDir, runner: Arc<NoRunner>) -> (ExtensionsCore, PathBuf) {
    let dir = |name: &str| {
        let d = root.path().join(name);
        fs::create_dir_all(&d).unwrap();
        d
    };
    let home = dir("home");
    let work = dir("work");
    let bin = dir("bin");
    let agent = bin.join("agent");
    fs::write(&agent, "").unwrap();
    let events = Arc::new(Mutex::new(Vec::<ExtEvent>::new()));
    let known = vec![work.clone()];
    let core = ExtensionsCore::new(CoreConfig {
        program: Some(agent),
        home,
        env_extra: Vec::new(),
        runner,
        consent: Arc::new(NoConsent),
        known: Arc::new(move || known.clone()),
        emit: Arc::new(move |event: ExtEvent| events.lock().unwrap().push(event)),
        secrets: Arc::new(NoStore),
        mcp_helper: bin.join("peroun-mcp-env"),
        settings_file: root.path().join("extensions.json"),
        pick_program: Arc::new(|| None),
        clock: Arc::new(|| 1_767_000_000_000),
        sessions: Arc::new(Vec::<(String, PathBuf)>::new),
    });
    (core, work)
}

#[test]
fn a_login_goes_through_the_login_command() {
    let root = tempfile::tempdir().unwrap();
    let runner = Arc::new(NoRunner {
        calls: Mutex::new(0),
    });
    let (core, work) = core(&root, runner.clone());
    let folder = work.to_string_lossy().into_owned();
    for name in ["demo-oauth", "fake-server"] {
        let login = core
            .login_spec(name, Some(folder.as_str()), 100, 30)
            .unwrap();
        assert!(matches!(login.via, LoginVia::Login), "{name}");
        assert_eq!(login.spec.args, ["mcp", "login", name]);
        let everywhere = core.login_spec(name, None, 80, 24).unwrap();
        assert!(matches!(everywhere.via, LoginVia::Login), "{name}");
    }
    assert_eq!(*runner.calls.lock().unwrap(), 0, "the stub asks no help");
}

#[test]
#[allow(clippy::useless_conversion)]
fn the_answer_says_its_route() {
    for (via, word) in [(LoginVia::Login, "login"), (LoginVia::Agent, "agent")] {
        let opened = LoginOpened {
            pty_id: "pty-7".into(),
            hint: None,
            via: via.into(),
        };
        assert_eq!(
            serde_json::to_value(opened).unwrap(),
            json!({ "ptyId": "pty-7", "hint": null, "via": word })
        );
    }
}
