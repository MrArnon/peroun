use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use peroun_cli::run::{Output, RunError, RunSpec};
use peroun_lib::{Consent, ConsentRequest, CoreConfig, ExtEvent, ExtensionsCore, Runner};

struct FakeRunner(Mutex<Vec<RunSpec>>);

impl Runner for FakeRunner {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError> {
        self.0.lock().unwrap().push(spec.clone());
        Ok(Output {
            code: Some(0),
            stdout: b"[]".to_vec(),
            stderr: String::new(),
            stderr_truncated: false,
        })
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

struct Harness {
    core: ExtensionsCore,
    runner: Arc<FakeRunner>,
    _home: tempfile::TempDir,
}

fn harness(env_extra: Vec<(String, String)>, answer: bool) -> Harness {
    let home = tempfile::tempdir().unwrap();
    let runner = Arc::new(FakeRunner(Mutex::new(Vec::new())));
    let consent = Arc::new(FakeConsent {
        answer,
        seen: Mutex::new(Vec::new()),
    });
    let now = Arc::new(AtomicU64::new(0));
    let clock = Arc::clone(&now);
    let core = ExtensionsCore::new(CoreConfig {
        program: Some(PathBuf::from("/fake/bin/agent")),
        home: home.path().to_path_buf(),
        env_extra,
        runner: Arc::clone(&runner) as Arc<dyn Runner>,
        consent: Arc::clone(&consent) as Arc<dyn Consent>,
        known: Arc::new(Vec::new),
        emit: Arc::new(|_: ExtEvent| {}),
        secrets: Arc::new(peroun_secrets::MemoryStore::new()),
        mcp_helper: PathBuf::new(),
        settings_file: home.path().join("settings.json"),
        pick_program: Arc::new(|| None),
        clock: Arc::new(move || clock.load(Ordering::SeqCst)),
        sessions: Arc::new(Vec::new),
    });
    Harness {
        core,
        runner,
        _home: home,
    }
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn fixed_management_variables_win_over_the_login_shell() {
    let h = harness(
        pairs(&[
            ("PATH", "/login/bin"),
            ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "0"),
            ("NO_COLOR", ""),
            ("TERM", "xterm-256color"),
        ]),
        true,
    );
    h.core.plugins(None, false).unwrap();
    h.core.wait_idle();
    let spec = h.runner.0.lock().unwrap()[0].clone();
    let value = |name: &str| {
        let found: Vec<&str> = spec
            .env_set
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
            .collect();
        found.last().copied().map(str::to_string)
    };
    assert_eq!(
        value("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC").as_deref(),
        Some("1")
    );
    assert_eq!(value("NO_COLOR").as_deref(), Some("1"));
    assert_eq!(value("TERM").as_deref(), Some("dumb"));
    assert_eq!(value("PATH").as_deref(), Some("/login/bin"));
}
