use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use peroun_cli::command::Scope;
use peroun_cli::run::{Output, RunError, RunSpec};
use peroun_lib::{
    Consent, ConsentRequest, CoreConfig, ErrorCode, ExtEvent, ExtensionsCore, JobError, Runner,
};
#[cfg(unix)]
use peroun_lib::{Emit, PtyHub, PtySpec, Runs};

const PROGRAM: &str = "/fake/bin/agent";

struct FakeRunner {
    calls: Mutex<Vec<RunSpec>>,
}

impl Runner for FakeRunner {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError> {
        self.calls.lock().unwrap().push(spec.clone());
        Err(RunError::Spawn)
    }
}

struct NoConsent;

impl Consent for NoConsent {
    fn confirm(&self, _request: &ConsentRequest) -> bool {
        false
    }
}

struct Harness {
    core: ExtensionsCore,
    runner: Arc<FakeRunner>,
    events: Arc<Mutex<Vec<ExtEvent>>>,
    home: tempfile::TempDir,
    _root: tempfile::TempDir,
    folder: PathBuf,
}

impl Harness {
    fn new() -> Harness {
        let home = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("project");
        fs::create_dir(&folder).unwrap();
        let runner = Arc::new(FakeRunner {
            calls: Mutex::new(Vec::new()),
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let known = vec![folder.clone()];
        let core = ExtensionsCore::new(CoreConfig {
            program: Some(PathBuf::from(PROGRAM)),
            home: home.path().to_path_buf(),
            env_extra: vec![],
            runner: Arc::clone(&runner) as Arc<dyn Runner>,
            consent: Arc::new(NoConsent) as Arc<dyn Consent>,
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
            events,
            home,
            _root: root,
            folder,
        }
    }

    fn folder_text(&self) -> String {
        self.folder.to_string_lossy().into_owned()
    }

    fn untouched(&self) {
        assert!(
            self.runner.calls.lock().unwrap().is_empty(),
            "the agent CLI ran"
        );
        assert!(self.events.lock().unwrap().is_empty(), "an event was sent");
    }
}

fn canon(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap()
}

#[test]
fn install_terminal_spec_args_and_title() {
    let h = Harness::new();
    let (spec, title) = h
        .core
        .install_terminal_spec("a@m", Scope::Local, Some(&h.folder_text()), 100, 30)
        .unwrap();
    assert_eq!(spec.program, PathBuf::from(PROGRAM));
    assert_eq!(
        spec.args,
        vec!["plugin", "install", "a@m", "--scope", "local"]
    );
    assert_eq!(canon(&spec.cwd), canon(&h.folder));
    assert_eq!((spec.cols, spec.rows), (100, 30));
    assert_eq!(title, "Install: a");

    let (spec, title) = h
        .core
        .install_terminal_spec("demo-tools@demo-market", Scope::User, None, 80, 24)
        .unwrap();
    assert_eq!(
        spec.args,
        vec![
            "plugin",
            "install",
            "demo-tools@demo-market",
            "--scope",
            "user"
        ]
    );
    assert_eq!(canon(&spec.cwd), canon(h.home.path()));
    assert_eq!(title, "Install: demo-tools");

    assert_eq!(
        h.core
            .install_terminal_spec("a@m", Scope::Project, None, 80, 24)
            .unwrap_err(),
        JobError {
            code: ErrorCode::InvalidInput,
            message: "Choose a folder for this scope".to_string(),
        }
    );
    let outside = tempfile::tempdir().unwrap();
    assert_eq!(
        h.core
            .install_terminal_spec(
                "a@m",
                Scope::Local,
                Some(&outside.path().to_string_lossy()),
                80,
                24,
            )
            .unwrap_err(),
        JobError {
            code: ErrorCode::UnknownFolder,
            message: "Not a folder Peroun knows".to_string(),
        }
    );
    assert_eq!(
        h.core
            .install_terminal_spec("-a@m", Scope::User, None, 80, 24)
            .unwrap_err(),
        JobError {
            code: ErrorCode::InvalidInput,
            message: "not a plugin id".to_string(),
        }
    );
    h.untouched();
}

#[test]
fn agent_terminal_spec_has_no_args() {
    let h = Harness::new();
    let (spec, title) = h
        .core
        .agent_terminal_spec(Some(&h.folder_text()), 120, 40)
        .unwrap();
    assert_eq!(spec.program, PathBuf::from(PROGRAM));
    assert!(spec.args.is_empty(), "{:?}", spec.args);
    assert_eq!(canon(&spec.cwd), canon(&h.folder));
    assert_eq!((spec.cols, spec.rows), (120, 40));
    assert_eq!(title, "Agent");

    let (spec, title) = h.core.agent_terminal_spec(None, 80, 24).unwrap();
    assert!(spec.args.is_empty());
    assert_eq!(canon(&spec.cwd), canon(h.home.path()));
    assert_eq!(title, "Agent");

    let outside = tempfile::tempdir().unwrap();
    assert_eq!(
        h.core
            .agent_terminal_spec(Some(&outside.path().to_string_lossy()), 80, 24)
            .unwrap_err()
            .code,
        ErrorCode::UnknownFolder
    );
    h.untouched();
}

#[cfg(unix)]
#[test]
fn pty_info_has_title() {
    let spec = || PtySpec {
        program: PathBuf::from("/bin/cat"),
        args: vec![],
        cwd: std::env::temp_dir(),
        env: vec![],
        cols: 80,
        rows: 24,
    };
    let hub = PtyHub::default();
    let command = hub
        .open_command(spec(), "Install: a".to_string(), Runs::Shell)
        .unwrap();
    let emit: Emit = Arc::new(|_| {});
    let resumed = hub
        .open_session("s-resume", spec(), emit, Runs::Agent)
        .unwrap();

    let listed = hub.list();
    let titled = listed
        .iter()
        .find(|info| info.id == command)
        .expect("command terminal not listed");
    assert_eq!(titled.title.as_deref(), Some("Install: a"));
    assert_eq!(titled.session_id, "");
    let wire = serde_json::to_value(titled).unwrap();
    assert_eq!(wire["title"], "Install: a");

    let plain = listed
        .iter()
        .find(|info| info.id == resumed)
        .expect("resumed terminal not listed");
    assert_eq!(plain.title, None);
    assert_eq!(plain.session_id, "s-resume");
    let wire = serde_json::to_value(plain).unwrap();
    assert!(!wire.as_object().unwrap().contains_key("title"), "{wire}");

    hub.close(&command);
    hub.close(&resumed);
}
