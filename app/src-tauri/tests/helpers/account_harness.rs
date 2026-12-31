// Shared by the account tests: the fake program, its control folder, a recording consent, a clock
// the tests move, and the sign-in run on a thread of its own.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use peroun_lib::agents::account::{
    AccountDeps, AccountSignInEvent, AccountStatus, sign_in_with, status_with,
};
use peroun_lib::editor::consent::EditConsent;
use serde_json::Value;

pub const URL_PLACEHOLDER: &str = "https://example.invalid/oauth/authorize?<query>";
pub const TAB_ID: &str = "pty-fake-tab-1";
pub const WAIT: Duration = Duration::from_secs(30);

pub fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/release-1-1/account")
        .join(name);
    serde_json::from_str(&fs::read_to_string(&path).unwrap())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub fn fixture_text(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/release-1-1-1/account")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub fn fixture_json(name: &str) -> Value {
    serde_json::from_str(&fixture_text(name)).unwrap()
}

// A help fixture's sections, each `$ <command>` line with the text printed after it.
pub fn help_sections(name: &str) -> Vec<(String, String)> {
    let mut sections: Vec<(String, String)> = Vec::new();
    for line in fixture_text(name).lines() {
        if let Some(command) = line.strip_prefix("$ ") {
            sections.push((command.to_string(), String::new()));
        } else if let Some((_, text)) = sections.last_mut() {
            text.push_str(line);
            text.push('\n');
        }
    }
    sections
}

pub fn help_of(name: &str, command: &str) -> String {
    help_sections(name)
        .into_iter()
        .find(|(c, _)| c.starts_with(command))
        .map(|(_, t)| t.trim_end().to_string() + "\n")
        .unwrap_or_else(|| panic!("{name} has no {command}"))
}

// A recorded run's sections: the heading and each chunk the agent wrote, in order.
pub fn recorded_chunks(name: &str) -> Vec<(String, Vec<Vec<u8>>)> {
    let mut sections: Vec<(String, Vec<Vec<u8>>)> = Vec::new();
    for line in fixture_text(name).lines() {
        if let Some(heading) = line.strip_prefix("# ") {
            if heading.starts_with("ms from the start") {
                continue;
            }
            sections.push((heading.to_string(), Vec::new()));
            continue;
        }
        let Some((_, rest)) = line.split_once('\t') else {
            continue;
        };
        if rest.starts_with('"') {
            let text: String = serde_json::from_str(rest).unwrap();
            if let Some((_, chunks)) = sections.last_mut() {
                chunks.push(text.into_bytes());
            }
        }
    }
    sections
}

pub fn hex_step(bytes: &[u8]) -> String {
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("hex {hex}")
}

pub fn ruled_version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(|| {
        fixture("versions.json")["recognised"][0]
            .as_str()
            .unwrap()
            .to_string()
    })
}

fn rustc() -> PathBuf {
    if let Some(rustc) = std::env::var_os("RUSTC") {
        return PathBuf::from(rustc);
    }
    if let Some(cargo) = std::env::var_os("CARGO") {
        let beside =
            Path::new(&cargo).with_file_name(format!("rustc{}", std::env::consts::EXE_SUFFIX));
        if beside.is_file() {
            return beside;
        }
    }
    PathBuf::from("rustc")
}

// Built once per test binary from helpers/fake_agent_login.rs.
pub fn fake_program() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let dir = tempfile::Builder::new()
            .prefix("peroun-fake-agent-")
            .tempdir()
            .unwrap();
        let out = dir
            .path()
            .join(format!("fake-agent{}", std::env::consts::EXE_SUFFIX));
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/helpers/fake_agent_login.rs");
        let built = Command::new(rustc())
            .args(["--edition", "2024", "-C", "debuginfo=0", "-o"])
            .arg(&out)
            .arg(&src)
            .output()
            .expect("rustc runs");
        assert!(
            built.status.success(),
            "the fake program builds: {}",
            String::from_utf8_lossy(&built.stderr)
        );
        let path = out.clone();
        std::mem::forget(dir);
        path
    })
}

#[derive(Debug, Clone)]
pub struct RunRecord {
    pub at: u128,
    pub end: Option<u128>,
    pub pid: u32,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

impl RunRecord {
    // A help run is only what names `--help` asks for, so `auth login` counts the logins alone.
    pub fn is(&self, words: &[&str]) -> bool {
        let help = |args: &[&str]| args.contains(&"--help");
        let args: Vec<&str> = self.args.iter().map(String::as_str).collect();
        help(&args) == help(words)
            && args.len() >= words.len()
            && args.iter().zip(words).all(|(a, w)| a == w)
    }
}

// A temporary root holding the fake program as `claude`, its control folder and a home.
pub struct Lab {
    pub root: tempfile::TempDir,
    pub ctl: PathBuf,
    pub home: PathBuf,
    pub program: PathBuf,
}

impl Lab {
    pub fn new() -> Lab {
        let root = tempfile::tempdir().unwrap();
        let ctl = root.path().join("fake");
        let home = root.path().join("home");
        fs::create_dir_all(ctl.join("runs")).unwrap();
        fs::create_dir_all(home.join(".claude")).unwrap();
        let bin = root.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        let program = bin.join(format!("claude{}", std::env::consts::EXE_SUFFIX));
        // A link, not a copy: on Linux a child forked by another thread while the copy is open
        // for writing keeps it open until its exec, and running the copy then fails (ETXTBSY).
        if fs::hard_link(fake_program(), &program).is_err() {
            fs::copy(fake_program(), &program).unwrap();
        }
        let out = fixture("status-signed-out.json")["json"].clone();
        let mut signed_in = out.clone();
        signed_in["loggedIn"] = Value::Bool(true);
        signed_in["authMethod"] = Value::String("_fake_browser_sign_in".into());
        fs::write(ctl.join("status-signed-out.out"), out.to_string()).unwrap();
        fs::write(ctl.join("status-signed-in.out"), signed_in.to_string()).unwrap();
        // The owner's folder is never empty, so the empty-folder rule never reads it.
        fs::write(home.join(".claude").join("settings.json"), "{}").unwrap();
        let lab = Lab {
            root,
            ctl,
            home,
            program,
        };
        lab.help_from("help-2.1.358.txt");
        lab
    }

    pub fn help(&self, auth: &str, login: &str) {
        fs::write(self.ctl.join("help.auth"), auth).unwrap();
        fs::write(self.ctl.join("help.login"), login).unwrap();
    }

    pub fn help_from(&self, name: &str) {
        self.help(
            &help_of(name, "claude auth --help"),
            &help_of(name, "claude auth login --help"),
        );
    }

    pub fn help_sleep(&self, ms: Option<u64>) {
        match ms {
            Some(ms) => fs::write(self.ctl.join("help.sleep"), ms.to_string()).unwrap(),
            None => {
                let _ = fs::remove_file(self.ctl.join("help.sleep"));
            }
        }
    }

    pub fn version_text(&self, text: &str) {
        fs::write(self.ctl.join("version.out"), text).unwrap();
    }

    pub fn version_hang(&self) {
        fs::write(self.ctl.join("version.hang"), "").unwrap();
    }

    pub fn writes_config(&self) {
        fs::write(self.ctl.join("writes-config"), "").unwrap();
    }

    pub fn mark(&self, name: &str) {
        fs::write(self.ctl.join(name), "").unwrap();
    }

    pub fn wait_mark(&self, name: &str, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        while Instant::now() < until {
            if self.ctl.join(name).exists() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        self.ctl.join(name).exists()
    }

    // What the fake read from its input, byte for byte.
    pub fn input(&self) -> String {
        fs::read_to_string(self.ctl.join("input.log")).unwrap_or_default()
    }

    pub fn escaper_pid(&self) -> Option<u32> {
        fs::read_to_string(self.ctl.join("escaper.pid"))
            .ok()
            .and_then(|t| t.trim().parse().ok())
    }

    pub fn owner_config(&self) -> PathBuf {
        self.home.join(".claude")
    }

    // The owner's own environment, as the core would hand it on.
    pub fn owner_env(&self) -> Vec<(String, String)> {
        let mut env: Vec<(String, String)> = ["PATH", "SystemRoot", "SYSTEMROOT", "TEMP", "TMP"]
            .iter()
            .filter_map(|n| std::env::var(n).ok().map(|v| (n.to_string(), v)))
            .collect();
        let home = self.home.display().to_string();
        env.extend([
            ("HOME".to_string(), home.clone()),
            ("USERPROFILE".to_string(), home),
            (
                "CLAUDE_CONFIG_DIR".to_string(),
                self.owner_config().display().to_string(),
            ),
            (
                "PEROUN_FAKE_LOGIN_DIR".to_string(),
                self.ctl.display().to_string(),
            ),
            ("BROWSER".to_string(), self.program.display().to_string()),
        ]);
        env
    }

    pub fn script(&self, steps: &[String]) {
        fs::write(self.ctl.join("login.script"), steps.join("\n") + "\n").unwrap();
    }

    pub fn status_answer(&self, text: &str, exit: i32) {
        fs::write(self.ctl.join("status.out"), text).unwrap();
        fs::write(self.ctl.join("status.exit"), exit.to_string()).unwrap();
    }

    pub fn status_default(&self) {
        let _ = fs::remove_file(self.ctl.join("status.out"));
        let _ = fs::remove_file(self.ctl.join("status.exit"));
    }

    pub fn status_sleep(&self, ms: u64) {
        fs::write(self.ctl.join("status.sleep"), ms.to_string()).unwrap();
    }

    pub fn status_reads_first(&self) {
        fs::write(self.ctl.join("status.read-first"), "").unwrap();
    }

    pub fn logout_exit(&self, code: i32) {
        fs::write(self.ctl.join("logout.exit"), code.to_string()).unwrap();
    }

    pub fn runs(&self) -> Vec<RunRecord> {
        let mut runs: Vec<RunRecord> = fs::read_dir(self.ctl.join("runs"))
            .unwrap()
            .map(|e| {
                let text = fs::read_to_string(e.unwrap().path()).unwrap();
                let mut run = RunRecord {
                    at: 0,
                    end: None,
                    pid: 0,
                    args: Vec::new(),
                    env: BTreeMap::new(),
                };
                for line in text.lines() {
                    let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
                    match key {
                        "at" => run.at = rest.parse().unwrap(),
                        "end" => run.end = Some(rest.parse().unwrap()),
                        "pid" => run.pid = rest.parse().unwrap(),
                        "arg" => run.args.push(rest.to_string()),
                        "env" => {
                            let (k, v) = rest.split_once('=').unwrap_or((rest, ""));
                            run.env.insert(k.to_string(), v.to_string());
                        }
                        _ => {}
                    }
                }
                run
            })
            .collect();
        runs.sort_by_key(|r| r.at);
        runs
    }

    pub fn runs_of(&self, words: &[&str]) -> Vec<RunRecord> {
        self.runs().into_iter().filter(|r| r.is(words)).collect()
    }

    // Pages the fake program opened itself (through BROWSER, or the system's browser).
    pub fn program_opens(&self) -> Vec<String> {
        fs::read_to_string(self.ctl.join("browser.log"))
            .unwrap_or_default()
            .lines()
            .map(|l| l.split_once(' ').map_or(l, |(_, url)| url).to_string())
            .collect()
    }

    pub fn sleeper_pid(&self) -> Option<u32> {
        fs::read_to_string(self.ctl.join("sleeper.pid"))
            .ok()
            .and_then(|t| t.trim().parse().ok())
    }

    pub fn sign_in(&self, folder: &Path) {
        fs::write(
            folder.join(".credentials.json"),
            "{\"fake\":\"FAKE_CREDENTIAL_0000\"}",
        )
        .unwrap();
    }

    pub fn parts(&self, env: Vec<(String, String)>, version: &str, clock: Clock) -> Parts {
        Parts {
            program: Box::leak(self.program.clone().into_boxed_path()),
            env: Box::leak(env.into_boxed_slice()),
            opened: Box::leak(Box::new(Mutex::new(Vec::new()))),
            consent: Box::leak(Box::new(RecordingConsent::answering(true))),
            version: Box::leak(version.to_string().into_boxed_str()),
            clock: Box::leak(Box::new(clock)),
            tabs: Box::leak(Box::new(Mutex::new(Vec::new()))),
        }
    }
}

pub fn fake_url(tag: &str) -> String {
    let keys = fixture("login-subscription.json")["queryKeys"].clone();
    let query: Vec<String> = keys
        .as_array()
        .unwrap()
        .iter()
        .map(|k| format!("{0}=fake-{0}", k.as_str().unwrap()))
        .collect();
    format!(
        "https://example.invalid/oauth/authorize?{}&fake_tag={tag}",
        query.join("&")
    )
}

// A login fixture's recorded lines as steps, the address replaced by `url`.
pub fn login_steps(name: &str, url: &str) -> Vec<String> {
    fixture(name)["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            let line = l.as_str().unwrap();
            if line == URL_PLACEHOLDER {
                format!("print {url}")
            } else if line.ends_with("> ") {
                format!("prompt {line}")
            } else {
                format!("print {line}")
            }
        })
        .collect()
}

#[cfg(unix)]
pub fn alive(pid: u32) -> bool {
    let out = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let stat = String::from_utf8_lossy(&out.stdout);
    out.status.success() && !stat.trim().is_empty() && !stat.trim().starts_with('Z')
}

#[cfg(windows)]
pub fn alive(pid: u32) -> bool {
    let out = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
}

pub fn gone_within(pid: u32, wait: Duration) -> bool {
    let until = Instant::now() + wait;
    while Instant::now() < until {
        if !alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    !alive(pid)
}

// Answers every question with `yes` and keeps each one as (title, text).
pub struct RecordingConsent {
    pub yes: AtomicBool,
    pub asked: Mutex<Vec<(String, String)>>,
}

impl RecordingConsent {
    pub fn answering(yes: bool) -> RecordingConsent {
        RecordingConsent {
            yes: AtomicBool::new(yes),
            asked: Mutex::new(Vec::new()),
        }
    }

    pub fn set(&self, yes: bool) {
        self.yes.store(yes, Ordering::SeqCst);
    }

    pub fn asked(&self) -> Vec<(String, String)> {
        self.asked.lock().unwrap().clone()
    }

    fn ask(&self, title: &str, text: &str) -> bool {
        self.asked
            .lock()
            .unwrap()
            .push((title.to_string(), text.to_string()));
        self.yes.load(Ordering::SeqCst)
    }
}

impl EditConsent for RecordingConsent {
    fn confirm_delete(&self, name: &str, _folder_items: Option<(u32, bool)>) -> bool {
        self.ask("delete", name)
    }
    fn confirm_discard(&self, names: &[String], _kept: &[String], _hunk: bool) -> bool {
        self.ask("discard", &names.join(", "))
    }
    fn confirm_run(&self, title: &str, text: &str) -> bool {
        self.ask(title, text)
    }
}

// The real clock, or one standing at its start until a test moves it.
pub struct Clock {
    base: Instant,
    offset_ms: Option<AtomicU64>,
}

impl Clock {
    pub fn real() -> Clock {
        Clock {
            base: Instant::now(),
            offset_ms: None,
        }
    }
    pub fn manual() -> Clock {
        Clock {
            base: Instant::now(),
            offset_ms: Some(AtomicU64::new(0)),
        }
    }
    pub fn set_ms(&self, ms: u64) {
        self.offset_ms.as_ref().unwrap().store(ms, Ordering::SeqCst);
    }
    pub fn ms(&self) -> u64 {
        self.offset_ms.as_ref().unwrap().load(Ordering::SeqCst)
    }
    pub fn now(&self) -> Instant {
        match &self.offset_ms {
            None => Instant::now(),
            Some(ms) => self.base + Duration::from_millis(ms.load(Ordering::SeqCst)),
        }
    }
}

// Everything a run borrows, kept for the whole test binary so a run on its own thread can use it.
#[derive(Clone, Copy)]
pub struct Parts {
    pub program: &'static Path,
    pub env: &'static [(String, String)],
    pub opened: &'static Mutex<Vec<String>>,
    pub consent: &'static RecordingConsent,
    pub version: &'static str,
    pub clock: &'static Clock,
    pub tabs: &'static Mutex<Vec<Option<String>>>,
}

impl Parts {
    pub fn deps(self) -> AccountDeps<'static> {
        let opened = self.opened;
        let open_url: &'static dyn Fn(&str) = Box::leak(Box::new(move |url: &str| {
            opened.lock().unwrap().push(url.to_string())
        }));
        let clock = self.clock;
        let now: &'static dyn Fn() -> Instant = Box::leak(Box::new(move || clock.now()));
        let tabs = self.tabs;
        let open_tab: &'static dyn Fn(Option<&str>) -> Result<String, String> =
            Box::leak(Box::new(move |choice: Option<&str>| {
                let mut tabs = tabs.lock().unwrap();
                tabs.push(choice.map(String::from));
                Ok(format!("pty-fake-tab-{}", tabs.len()))
            }));
        AccountDeps {
            program: self.program,
            env: self.env,
            open_url,
            consent: self.consent,
            version: self.version,
            now,
            open_tab,
        }
    }

    pub fn opened(&self) -> Vec<String> {
        self.opened.lock().unwrap().clone()
    }

    pub fn tabs(&self) -> Vec<Option<String>> {
        self.tabs.lock().unwrap().clone()
    }
}

pub fn status_json(status: &AccountStatus) -> Value {
    serde_json::to_value(status).unwrap()
}

// status_with on its own thread, so a test can move the clock while it waits.
pub fn spawn_status(parts: Parts) -> Receiver<Value> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let status = status_with(&parts.deps());
        let _ = tx.send(status_json(&status));
    });
    rx
}

pub struct SignInRun {
    pub events: Receiver<Value>,
    pub result: Receiver<Result<String, String>>,
}

pub fn spawn_sign_in(parts: Parts, choice: &str) -> SignInRun {
    let (tx, events) = channel();
    let (rtx, result) = channel();
    let choice = choice.to_string();
    std::thread::spawn(move || {
        let deps = parts.deps();
        let tx = Mutex::new(tx);
        let emit = |event: AccountSignInEvent| {
            let _ = tx
                .lock()
                .unwrap()
                .send(serde_json::to_value(&event).unwrap());
        };
        let _ = rtx.send(sign_in_with(&deps, &choice, &emit));
    });
    SignInRun { events, result }
}

impl SignInRun {
    pub fn next_event(&self, wait: Duration) -> Option<Value> {
        self.events.recv_timeout(wait).ok()
    }

    // Every event until the run ends, and what it answered.
    pub fn finish(&self, wait: Duration) -> (Vec<Value>, Result<String, String>) {
        let until = Instant::now() + wait;
        let mut events = Vec::new();
        loop {
            while let Ok(event) = self.events.try_recv() {
                events.push(event);
            }
            if let Ok(result) = self.result.try_recv() {
                while let Ok(event) = self.events.try_recv() {
                    events.push(event);
                }
                return (events, result);
            }
            assert!(
                Instant::now() < until,
                "the sign-in did not end within {wait:?}; events so far: {events:?}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    pub fn nothing_for(&self, wait: Duration) -> bool {
        match self.events.recv_timeout(wait) {
            Ok(event) => panic!("an event before its time: {event}"),
            Err(_) => self.result.try_recv().is_err(),
        }
    }
}

pub fn phase(event: &Value) -> &str {
    event["phase"].as_str().unwrap_or("")
}

pub fn field<'a>(event: &'a Value, name: &str) -> Option<&'a str> {
    event.get(name).and_then(Value::as_str)
}
