use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use peroun_cli::command::Scope;
use peroun_cli::run::{Output, RunError, RunSpec};
use peroun_lib::{
    Consent, ConsentRequest, CoreConfig, ErrorCode, ExtEvent, ExtensionsCore, JobError, JobEvent,
    JobState, PluginAction, PluginActionRequest, Runner,
};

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
    seen: Mutex<Vec<ConsentRequest>>,
}

impl Consent for FakeConsent {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        self.seen.lock().unwrap().push(request.clone());
        true
    }
}

struct Harness {
    core: ExtensionsCore,
    runner: Arc<FakeRunner>,
    consent: Arc<FakeConsent>,
    events: Arc<Mutex<Vec<ExtEvent>>>,
    home: tempfile::TempDir,
}

impl Harness {
    fn new(known: Vec<PathBuf>) -> Harness {
        let home = tempfile::tempdir().unwrap();
        let runner = Arc::new(FakeRunner {
            calls: Mutex::new(Vec::new()),
            respond: Box::new(|spec: &RunSpec| {
                let stdout = if spec.args == ["plugin", "list", "--json"] {
                    "[]"
                } else {
                    r#"{"outcome":"ok","message":"Done"}"#
                };
                Ok(Output {
                    code: Some(0),
                    stdout: stdout.as_bytes().to_vec(),
                    stderr: String::new(),
                    stderr_truncated: false,
                })
            }),
        });
        let consent = Arc::new(FakeConsent {
            seen: Mutex::new(Vec::new()),
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let core = ExtensionsCore::new(CoreConfig {
            program: Some(PathBuf::from(PROGRAM)),
            home: home.path().to_path_buf(),
            env_extra: vec![],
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
            home,
        }
    }

    fn specs(&self) -> Vec<RunSpec> {
        self.runner.calls.lock().unwrap().clone()
    }

    fn job(&self, id: &str) -> Vec<JobEvent> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|event| match event {
                ExtEvent::Job(job) if job.job_id == id => Some(job.clone()),
                _ => None,
            })
            .collect()
    }

    fn untouched(&self) {
        assert!(self.events.lock().unwrap().is_empty(), "an event was sent");
        assert!(self.specs().is_empty(), "the agent CLI ran");
        assert!(
            self.consent.seen.lock().unwrap().is_empty(),
            "consent was asked"
        );
    }
}

fn canon(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn request(
    action: PluginAction,
    scope: Option<Scope>,
    folder: Option<&Path>,
) -> PluginActionRequest {
    PluginActionRequest {
        action,
        id: "a@m".to_string(),
        scope,
        folder: folder.map(text),
    }
}

fn unknown_folder() -> JobError {
    JobError {
        code: ErrorCode::UnknownFolder,
        message: "Not a folder Peroun knows".to_string(),
    }
}

#[test]
fn user_scope_runs_in_home() {
    let h = Harness::new(vec![]);

    h.core.plugins(None, false).unwrap();
    h.core.wait_idle();
    let id = h
        .core
        .plugin_action(request(PluginAction::Install, Some(Scope::User), None))
        .unwrap();
    h.core.wait_idle();
    assert_eq!(h.job(&id).last().unwrap().state, JobState::Done);

    let specs = h.specs();
    assert_eq!(specs.len(), 2);
    for spec in specs {
        assert_eq!(canon(&spec.cwd), canon(h.home.path()), "{:?}", spec.args);
    }
}

#[test]
fn project_scope_needs_known_folder() {
    let known = tempfile::tempdir().unwrap();
    let h = Harness::new(vec![known.path().to_path_buf()]);
    let needs_folder = JobError {
        code: ErrorCode::InvalidInput,
        message: "Choose a folder for this scope".to_string(),
    };

    let cases = [
        (PluginAction::Install, Scope::Project),
        (PluginAction::Install, Scope::Local),
        (PluginAction::Uninstall, Scope::Project),
        (PluginAction::Uninstall, Scope::Local),
        (PluginAction::Enable, Scope::Local),
        (PluginAction::Disable, Scope::Project),
        (PluginAction::Update, Scope::Project),
    ];
    for (action, scope) in cases {
        let result = h.core.plugin_action(request(action, Some(scope), None));
        assert_eq!(result, Err(needs_folder.clone()), "{action:?} {scope:?}");
    }
    h.untouched();
}

#[test]
fn folder_outside_known_refused() {
    let known = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let h = Harness::new(vec![known.path().to_path_buf()]);
    let missing = known.path().join("gone");

    for folder in [outside.path(), missing.as_path()] {
        assert_eq!(
            h.core.plugins(Some(&text(folder)), false),
            Err(unknown_folder())
        );
        assert_eq!(
            h.core.plugin_details("a@m", Some(&text(folder))),
            Err(unknown_folder())
        );
        assert_eq!(
            h.core.plugin_action(request(
                PluginAction::Install,
                Some(Scope::Project),
                Some(folder),
            )),
            Err(unknown_folder())
        );
        assert_eq!(
            h.core.plugin_action(request(
                PluginAction::Disable,
                Some(Scope::Local),
                Some(folder),
            )),
            Err(unknown_folder())
        );
    }
    h.untouched();
}

#[cfg(unix)]
#[test]
fn symlink_out_of_known_refused() {
    use std::os::unix::fs::symlink;

    let root = tempfile::tempdir().unwrap();
    let known = root.path().join("known");
    let outside = root.path().join("outside");
    fs::create_dir(&known).unwrap();
    fs::create_dir(&outside).unwrap();
    let link = known.join("link");
    symlink(&outside, &link).unwrap();
    let alias = root.path().join("alias");
    symlink(&known, &alias).unwrap();
    let dotdot = known.join("..").join("outside");

    let h = Harness::new(vec![known.clone()]);
    for folder in [&link, &dotdot] {
        assert_eq!(
            h.core.plugins(Some(&text(folder)), false),
            Err(unknown_folder()),
            "{folder:?}"
        );
        assert_eq!(
            h.core.plugin_action(request(
                PluginAction::Install,
                Some(Scope::Project),
                Some(folder),
            )),
            Err(unknown_folder()),
            "{folder:?}"
        );
    }
    h.untouched();

    let id = h.core.plugins(Some(&text(&alias)), false).unwrap();
    h.core.wait_idle();
    assert_eq!(h.job(&id).last().unwrap().state, JobState::Done);
    let specs = h.specs();
    assert_eq!(specs.len(), 1);
    assert_eq!(canon(&specs[0].cwd), canon(&known));
}

#[test]
fn folders_listed_canonical_and_deduped() {
    let root = tempfile::tempdir().unwrap();
    let a = root.path().join("a");
    fs::create_dir(&a).unwrap();

    let h = Harness::new(vec![
        a.clone(),
        root.path().join(".").join("a").join("."),
        root.path().join("missing"),
    ]);
    let listed = h.core.folders();
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(canon(Path::new(&listed[0])), canon(&a));
    #[cfg(unix)]
    assert_eq!(listed[0], text(&canon(&a)));

    let z = root.path().join("z");
    fs::create_dir(&z).unwrap();
    let h = Harness::new(vec![z.clone(), a.clone(), z.clone()]);
    let listed = h.core.folders();
    assert_eq!(listed.len(), 2, "{listed:?}");
    assert_eq!(canon(Path::new(&listed[0])), canon(&a));
    assert_eq!(canon(Path::new(&listed[1])), canon(&z));
}
