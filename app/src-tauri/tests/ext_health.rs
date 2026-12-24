use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_cli::run::{Output, RunError, RunSpec};
use peroun_lib::{
    Consent, ConsentRequest, CoreConfig, ErrorCode, ExtEvent, ExtensionsCore, HealthCommand,
    HealthSettings, JobError, JobKind, JobState, Runner,
};
use peroun_secrets::SecretStore;
use serde_json::{Value, json};

const T0: u64 = 1_767_000_000_000;
const MINUTE: u64 = 60_000;

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/cli")
        .join(name);
    fs::read_to_string(path).unwrap()
}

#[cfg(unix)]
fn shell(script: &str) -> Value {
    json!({ "program": "/bin/sh", "args": ["-c", script] })
}

#[cfg(windows)]
fn shell(script: &str) -> Value {
    json!({ "program": "C:\\Windows\\System32\\cmd.exe", "args": ["/C", script] })
}

#[cfg(unix)]
fn print_lines(lines: &[&str]) -> Value {
    shell(&format!(
        "printf '%s\\n' {}",
        lines
            .iter()
            .map(|l| format!("'{l}'"))
            .collect::<Vec<_>>()
            .join(" ")
    ))
}

#[cfg(windows)]
fn print_lines(lines: &[&str]) -> Value {
    let echoes: Vec<String> = lines.iter().map(|l| format!("echo {l}")).collect();
    shell(&echoes.join("&"))
}

struct FakeRunner {
    agent: PathBuf,
    specs: Mutex<Vec<RunSpec>>,
}

impl Runner for FakeRunner {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError> {
        self.specs.lock().unwrap().push(spec.clone());
        if spec.program == self.agent {
            Ok(Output {
                code: Some(0),
                stdout: fixture("mcp-list-empty.txt").into_bytes(),
                stderr: String::new(),
                stderr_truncated: false,
            })
        } else {
            peroun_cli::run::run(spec)
        }
    }
}

struct FakeConsent {
    answer: bool,
    requests: Mutex<Vec<ConsentRequest>>,
}

impl Consent for FakeConsent {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        self.requests.lock().unwrap().push(request.clone());
        self.answer
    }
}

struct UnusedStore;

impl SecretStore for UnusedStore {
    fn get(&self, _id: &str) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn set(&self, _id: &str, _secret: &str) -> Result<(), String> {
        Ok(())
    }

    fn delete(&self, _id: &str) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Default)]
struct Setup {
    refuse: bool,
    settings: Option<String>,
}

struct Harness {
    core: ExtensionsCore,
    _root: tempfile::TempDir,
    work: PathBuf,
    bin: PathBuf,
    agent: PathBuf,
    settings: PathBuf,
    runner: Arc<FakeRunner>,
    consent: Arc<FakeConsent>,
    events: Arc<Mutex<Vec<ExtEvent>>>,
    now: Arc<AtomicU64>,
    picked: Arc<Mutex<Option<PathBuf>>>,
    picks: Arc<AtomicUsize>,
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
        let bin = dir("bin");
        let data = dir("data");
        let agent = bin.join("agent");
        fs::write(&agent, "").unwrap();
        let settings = data.join("extensions.json");
        if let Some(text) = &setup.settings {
            fs::write(&settings, text).unwrap();
        }
        let runner = Arc::new(FakeRunner {
            agent: agent.clone(),
            specs: Mutex::new(Vec::new()),
        });
        let consent = Arc::new(FakeConsent {
            answer: !setup.refuse,
            requests: Mutex::new(Vec::new()),
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        let now = Arc::new(AtomicU64::new(T0));
        let picked = Arc::new(Mutex::new(None));
        let picks = Arc::new(AtomicUsize::new(0));

        let sink = Arc::clone(&events);
        let known = vec![work.clone()];
        let clock = Arc::clone(&now);
        let pick = Arc::clone(&picked);
        let pick_count = Arc::clone(&picks);
        let core = ExtensionsCore::new(CoreConfig {
            program: Some(agent.clone()),
            home,
            env_extra: Vec::new(),
            runner: runner.clone(),
            consent: consent.clone(),
            known: Arc::new(move || known.clone()),
            emit: Arc::new(move |event: ExtEvent| sink.lock().unwrap().push(event)),
            secrets: Arc::new(UnusedStore),
            mcp_helper: bin.join("peroun-mcp-env"),
            settings_file: settings.clone(),
            pick_program: Arc::new(move || {
                pick_count.fetch_add(1, Ordering::SeqCst);
                pick.lock().unwrap().clone()
            }),
            clock: Arc::new(move || clock.load(Ordering::SeqCst)),
            sessions: Arc::new(Vec::<(String, PathBuf)>::new),
        });
        Harness {
            core,
            _root: root,
            work,
            bin,
            agent,
            settings,
            runner,
            consent,
            events,
            now,
            picked,
            picks,
        }
    }

    fn folder(&self) -> String {
        self.work.to_string_lossy().into_owned()
    }

    fn at(&self, minutes: u64) {
        self.now.store(T0 + minutes * MINUTE, Ordering::SeqCst);
    }

    fn tick(&self) {
        self.core.tick();
        self.core.wait_idle();
    }

    fn lists(&self) -> usize {
        let specs = self.runner.specs.lock().unwrap();
        specs
            .iter()
            .filter(|s| s.program == self.agent && s.args == ["mcp", "list"])
            .count()
    }

    fn other_runs(&self) -> usize {
        let specs = self.runner.specs.lock().unwrap();
        specs.iter().filter(|s| s.program != self.agent).count()
    }

    fn finished(&self, id: &str) -> Result<Value, JobError> {
        let events = self.events.lock().unwrap();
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

    fn requests(&self) -> Vec<ConsentRequest> {
        self.consent.requests.lock().unwrap().clone()
    }

    fn file(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(&self.settings).unwrap()).unwrap()
    }

    fn tool(&self, name: &str) -> String {
        let path = self.bin.join(name);
        fs::write(&path, "").unwrap();
        *self.picked.lock().unwrap() = Some(path.clone());
        path.to_string_lossy().into_owned()
    }
}

fn settings_with(commands: Value) -> String {
    json!({
        "version": 1,
        "intervalMinutes": 0,
        "healthCommands": commands,
        "keychainEntries": [],
    })
    .to_string()
}

fn defaults() -> HealthSettings {
    HealthSettings {
        interval_minutes: 0,
        commands: BTreeMap::new(),
    }
}

#[test]
fn interval_runs_only_while_watched() {
    let h = Harness::new(Setup::default());
    let folder = h.folder();
    h.core.health_set_interval(5).unwrap();

    h.at(6);
    h.tick();
    assert_eq!(h.lists(), 0, "nothing runs while no folder is watched");

    h.core.health_watch(true, Some(folder.as_str())).unwrap();
    h.tick();
    assert_eq!(h.lists(), 1);
    let cwd = h.runner.specs.lock().unwrap().last().unwrap().cwd.clone();
    assert_eq!(
        fs::canonicalize(cwd).unwrap(),
        fs::canonicalize(&h.work).unwrap()
    );

    h.at(7);
    h.tick();
    assert_eq!(h.lists(), 1);

    h.at(11);
    h.tick();
    assert_eq!(h.lists(), 2);

    h.core.health_watch(false, None).unwrap();
    h.at(30);
    h.tick();
    assert_eq!(h.lists(), 2, "unwatching stops the timed checks");
    assert_eq!(h.other_runs(), 0);
}

#[test]
fn no_check_without_consent() {
    let h = Harness::new(Setup::default());
    assert!(!h.settings.exists());
    assert_eq!(h.core.health_settings(), defaults());

    h.core
        .health_watch(true, Some(h.folder().as_str()))
        .unwrap();
    for minutes in [6, 60, 600] {
        h.at(minutes);
        h.tick();
    }
    assert_eq!(h.lists(), 0);
    assert!(h.events.lock().unwrap().is_empty(), "no job was submitted");

    h.core.health_set_interval(5).unwrap();
    h.core.wait_idle();
    assert_eq!(h.lists(), 0, "setting the interval runs nothing by itself");

    h.at(606);
    h.tick();
    assert_eq!(h.lists(), 1);
}

#[test]
fn unsupported_interval_refused() {
    let h = Harness::new(Setup::default());
    for minutes in [7, 1, 30, 61, 120] {
        let error = h.core.health_set_interval(minutes).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput, "{minutes}");
        assert_eq!(error.message, "not a supported interval");
    }
    assert_eq!(h.core.health_settings().interval_minutes, 0);
    for minutes in [5, 15, 60, 0] {
        h.core.health_set_interval(minutes).unwrap();
        assert_eq!(h.core.health_settings().interval_minutes, minutes);
    }
}

#[test]
fn health_command_runs_with_limit() {
    let missing = std::env::temp_dir().join("peroun-no-such-health-program");
    let mut commands = json!({
        "fine": print_lines(&["ok", "more"]),
        "missing": { "program": missing.to_string_lossy(), "args": [] },
    });
    if cfg!(unix) {
        commands["slow"] = shell("exec sleep 30");
        commands["where"] = shell("pwd -P");
    }
    let h = Harness::new(Setup {
        settings: Some(settings_with(commands)),
        ..Setup::default()
    });
    h.at(3);

    let started = Instant::now();
    let id = h.core.health_run(Some(h.folder().as_str())).unwrap();
    h.core.wait_idle();
    assert!(started.elapsed() < Duration::from_secs(15));

    let events = h.events.lock().unwrap();
    assert!(events.iter().any(
        |e| matches!(e, ExtEvent::Job(j) if j.job_id == id && matches!(j.kind, JobKind::HealthRun))
    ));
    drop(events);

    let result = h.finished(&id).unwrap();
    let rows = result.as_array().unwrap();
    let servers: Vec<&str> = rows.iter().map(|r| r["server"].as_str().unwrap()).collect();
    if cfg!(unix) {
        assert_eq!(servers, ["fine", "missing", "slow", "where"]);
    } else {
        assert_eq!(servers, ["fine", "missing"]);
    }
    let row = |name: &str| rows.iter().find(|r| r["server"] == json!(name)).unwrap();

    assert_eq!(
        row("fine"),
        &json!({ "server": "fine", "healthy": true, "line": "ok", "ranAtMs": T0 + 3 * MINUTE })
    );
    assert_eq!(row("missing")["healthy"], json!(false));
    assert_eq!(row("missing")["line"], json!("program not found"));
    if cfg!(unix) {
        assert_eq!(row("slow")["healthy"], json!(false));
        assert_eq!(row("slow")["line"], json!("timed out"));
        let real = fs::canonicalize(&h.work).unwrap();
        assert_eq!(row("where")["line"], json!(real.to_string_lossy()));
    }
}

#[test]
fn health_line_redacted_before_cut() {
    let prefix = "x".repeat(172);
    let text = format!("{prefix} postgresql://u:fake-pass-long-enough@h.invalid/db");
    assert_eq!(text.find("postgresql").unwrap(), 173);
    let h = Harness::new(Setup {
        settings: Some(settings_with(
            json!({ "demo-db": print_lines(&[text.as_str()]) }),
        )),
        ..Setup::default()
    });
    let id = h.core.health_run(Some(h.folder().as_str())).unwrap();
    h.core.wait_idle();
    let result = h.finished(&id).unwrap();
    let line = result[0]["line"].as_str().unwrap();
    assert_eq!(result[0]["healthy"], json!(true));
    assert!(line.starts_with(&prefix), "{line}");
    assert!(line.contains("postgresql://•••@"), "{line}");
    assert!(!line.contains("fake"), "{line}");
    assert!(!line.contains("u:f"), "{line}");
    assert!(line.len() <= 200 + "…".len(), "{line}");
}

#[test]
fn health_program_from_core_dialog() {
    let h = Harness::new(Setup::default());

    let error = h.core.health_pick("-bad").unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidInput);
    assert_eq!(h.picks.load(Ordering::SeqCst), 0);

    assert!(h.core.health_pick("demo-http").unwrap().is_none());
    assert_eq!(h.picks.load(Ordering::SeqCst), 1);
    assert!(h.requests().is_empty(), "no program, no question");

    let program = h.tool("check-tool");
    let command = h.core.health_pick("demo-http").unwrap();
    let expected = HealthCommand {
        program: program.clone(),
        args: Vec::new(),
    };
    assert_eq!(command, Some(expected.clone()));
    assert_eq!(
        h.requests(),
        vec![ConsentRequest::HealthCommand {
            server: "demo-http".into(),
            program: program.clone(),
            args: Vec::new(),
        }]
    );
    assert_eq!(
        h.core.health_settings().commands.get("demo-http"),
        Some(&expected)
    );

    h.core
        .health_set_args("demo-http", vec!["--quick".into()])
        .unwrap();
    assert_eq!(
        h.requests().last(),
        Some(&ConsentRequest::HealthCommand {
            server: "demo-http".into(),
            program: program.clone(),
            args: vec!["--quick".into()],
        })
    );
    let with_args = HealthCommand {
        program: program.clone(),
        args: vec!["--quick".into()],
    };
    assert_eq!(
        h.core.health_settings().commands.get("demo-http"),
        Some(&with_args)
    );

    let asked = h.requests().len();
    let too_many: Vec<String> = (0..33).map(|i| format!("a{i}")).collect();
    let too_long = vec!["a".repeat(1025)];
    let with_nul = vec!["a\0b".to_string()];
    for args in [too_many, too_long, with_nul] {
        let error = h.core.health_set_args("demo-http", args).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput);
    }
    assert_eq!(h.requests().len(), asked, "refused arguments ask nothing");
    assert_eq!(
        h.core.health_settings().commands.get("demo-http"),
        Some(&with_args)
    );

    let again = h.core.health_pick("demo-http").unwrap();
    assert_eq!(
        again,
        Some(with_args.clone()),
        "existing arguments are kept"
    );
    assert_eq!(
        h.requests().last(),
        Some(&ConsentRequest::HealthCommand {
            server: "demo-http".into(),
            program,
            args: vec!["--quick".into()],
        })
    );

    h.core.health_remove("demo-http").unwrap();
    assert!(h.core.health_settings().commands.is_empty());

    let declined = Harness::new(Setup {
        refuse: true,
        ..Setup::default()
    });
    let program = declined.tool("check-tool");
    assert!(declined.core.health_pick("demo-http").unwrap().is_none());
    assert_eq!(
        declined.requests(),
        vec![ConsentRequest::HealthCommand {
            server: "demo-http".into(),
            program,
            args: Vec::new(),
        }]
    );
    assert!(declined.core.health_settings().commands.is_empty());
    if declined.settings.exists() {
        assert_eq!(declined.file()["healthCommands"], json!({}));
    }
}

#[test]
fn health_settings_file_mode_and_shape() {
    let h = Harness::new(Setup::default());
    let program = h.tool("check-tool");
    h.core.health_pick("demo-http").unwrap().unwrap();
    h.core.health_set_interval(15).unwrap();

    assert_eq!(
        h.file(),
        json!({
            "version": 1,
            "intervalMinutes": 15,
            "healthCommands": { "demo-http": { "program": program, "args": [] } },
            "keychainEntries": [],
        })
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&h.settings).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    let reopened = Harness::new(Setup {
        settings: Some(fs::read_to_string(&h.settings).unwrap()),
        ..Setup::default()
    });
    let mut commands = BTreeMap::new();
    commands.insert(
        "demo-http".to_string(),
        HealthCommand {
            program,
            args: Vec::new(),
        },
    );
    assert_eq!(
        reopened.core.health_settings(),
        HealthSettings {
            interval_minutes: 15,
            commands,
        }
    );

    let corrupt = Harness::new(Setup {
        settings: Some("{ not json".into()),
        ..Setup::default()
    });
    assert_eq!(corrupt.core.health_settings(), defaults());
}
