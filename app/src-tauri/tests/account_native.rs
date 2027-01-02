#[path = "helpers/account_harness.rs"]
mod harness;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Barrier;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use harness::*;
use peroun_lib::agents::account::{
    ACCOUNT_CANCEL_MS, ACCOUNT_CODE_MAX, ACCOUNT_CODE_MIN, ACCOUNT_DONE_DRAIN_MS, ACCOUNT_HELP_MS,
    ACCOUNT_STATUS_POLL_MS, ACCOUNT_TAB_KEEP_MS, AccountSignInEvent, PLAIN_CHOICE, SignInTabs,
    account_sign_in_code, account_sign_in_url, check_code, choices_with, offers_with, run_env_with,
    sign_in_cancel, sign_in_terminal_with, sign_in_with, status_during_with, status_with,
    tab_code_with, tab_state_during_with, tab_state_with, terminal_spec_with,
};
use peroun_lib::{AccountSignIn, Profile, ProfileKind, ProfileStore, PtyHub, Runs};
use peroun_secrets::MemoryStore;
use serde_json::{Value, json};

const LABELS: [&str; 3] = [
    "Subscription account",
    "Organization account (SSO)",
    "Developer console account",
];
const VERSIONS: [&str; 4] = [
    "help-2.1.358.txt",
    "help-2.1.357.txt",
    "help-2.1.355.txt",
    "help-2.1.352.txt",
];
const PROMPT: &str = "Paste code here if prompted > ";
const ADDRESS: &str = "https://example.invalid/oauth/authorize?z-FAKE_CHALLENGE_0000";
const CODE: &str = "FAKE_CODE_0000#FAKE_STATE_0000";
const NOT_WAITING: &str = "The sign-in is not waiting for a code.";
const NOT_A_CODE: &str = "This does not look like a sign-in code";
const PASTE_THERE: &str = "Paste it in the terminal";
const NO_ANSWER: &str = "The agent did not answer; try again.";
#[cfg_attr(not(unix), allow(dead_code))]
const STILL_ENDING: &str = "The last sign-in is still ending; try again.";
const NOT_A_TAB: &str = "Not a sign-in tab";
const COULD_NOT: &str = "Couldn't log in: connect ECONNREFUSED 127.0.0.1:1";
const REFUSED_LINE: &str = "Couldn't log in: That code wasn't accepted. It may be incomplete, \
expired, already used, or from an earlier sign-in attempt. Sign in again to get a new code.";
const STATUS: &[&str] = &["auth", "status"];
const LOGIN: &[&str] = &["auth", "login"];
const HELP: &[&str] = &["auth", "--help"];
const LOGIN_HELP: &[&str] = &["auth", "login", "--help"];
// Longer than any settle time a prompt needs before Peroun reads it.
const SETTLE: Duration = Duration::from_secs(5);
const GONE: Duration = Duration::from_secs(10);
const FALLBACK_WAIT: Duration = Duration::from_secs(45);

fn owner(lab: &Lab, clock: Clock) -> Parts {
    lab.parts(lab.owner_env(), "2.1.358", clock)
}

fn choices(parts: Parts) -> Value {
    serde_json::to_value(choices_with(&parts.deps())).unwrap()
}

fn labels(parts: Parts) -> Vec<String> {
    choices(parts)
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["label"].as_str().unwrap().to_string())
        .collect()
}

fn choice(parts: Parts, label: &str) -> String {
    let all = choices(parts);
    all.as_array()
        .unwrap()
        .iter()
        .find(|c| c["label"] == label)
        .and_then(|c| c["id"].as_str())
        .unwrap_or_else(|| panic!("no choice labelled {label}: {all}"))
        .to_string()
}

fn steps(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

// The agent's own lines up to its paste prompt, then `then`.
fn waiting(then: &[&str]) -> Vec<String> {
    let mut all = steps(&[
        "print Opening browser to sign in…",
        "print If the browser didn't open, visit:",
    ]);
    all.push(format!("print {ADDRESS}"));
    all.push("sleeper".into());
    all.push(format!("prompt {PROMPT}"));
    all.push("mark prompted".into());
    all.extend(steps(then));
    all
}

fn quiet(parts: Parts, choice: &str) -> (Result<String, String>, Vec<Value>) {
    let events = std::sync::Mutex::new(Vec::new());
    let emit = |e: AccountSignInEvent| {
        events
            .lock()
            .unwrap()
            .push(serde_json::to_value(&e).unwrap())
    };
    let result = sign_in_with(&parts.deps(), choice, &emit);
    (result, events.into_inner().unwrap())
}

// A sign-in started and waiting at the agent's paste prompt: the run and its loginId.
fn start(lab: &Lab, parts: Parts, label: &str) -> (SignInRun, String) {
    let run = spawn_sign_in(parts, &choice(parts, label));
    let id = url_id(&run);
    assert!(lab.wait_mark("prompted", WAIT), "the fake never prompted");
    (run, id)
}

fn url_id(run: &SignInRun) -> String {
    let first = run.next_event(WAIT).expect("the address is shown");
    assert_eq!(phase(&first), "url", "{first}");
    field(&first, "loginId").unwrap().to_string()
}

fn cancel(run: &SignInRun, id: &str) -> Vec<Value> {
    sign_in_cancel(id);
    run.finish(WAIT).0
}

// The code, once the run is armed: refusals for not waiting are retried, nothing else.
fn armed_code(id: &str, code: &str) -> Result<(), String> {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        match account_sign_in_code(id.to_string(), code.to_string()) {
            Err(e) if e == NOT_WAITING && Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(100))
            }
            other => return other,
        }
    }
}

fn wait_input(lab: &Lab, needle: &str) -> String {
    let until = Instant::now() + WAIT;
    while Instant::now() < until && !lab.input().contains(needle) {
        std::thread::sleep(Duration::from_millis(20));
    }
    lab.input()
}

fn input_is(input: &str, code: &str) -> bool {
    input == format!("{code}\n") || input == format!("{code}\r\n")
}

fn started(lab: &Lab, words: &[&str]) -> usize {
    lab.runs_of(words).len()
}

fn ended(lab: &Lab, words: &[&str]) -> usize {
    lab.runs_of(words)
        .iter()
        .filter(|r| r.end.is_some())
        .count()
}

fn wait_count(lab: &Lab, words: &[&str], n: usize, count: fn(&Lab, &[&str]) -> usize) {
    let until = Instant::now() + WAIT;
    while count(lab, words) < n {
        assert!(
            Instant::now() < until,
            "{words:?}: {} of {n} runs",
            count(lab, words)
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn wait_ended(lab: &Lab, words: &[&str], n: usize) {
    wait_count(lab, words, n, ended);
}

fn wait_started(lab: &Lab, words: &[&str], n: usize) {
    wait_count(lab, words, n, started);
}

// The login runs, never their help.
fn logins(lab: &Lab) -> Vec<RunRecord> {
    lab.runs_of(LOGIN)
        .into_iter()
        .filter(|r| !r.args.iter().any(|a| a == "--help"))
        .collect()
}

fn phases(events: &[Value]) -> Vec<&str> {
    events.iter().map(phase).collect()
}

fn next_phase(run: &SignInRun, wanted: &str) -> Value {
    let until = Instant::now() + WAIT;
    loop {
        let left = until.saturating_duration_since(Instant::now());
        let event = run
            .next_event(left)
            .unwrap_or_else(|| panic!("no {wanted} event"));
        if phase(&event) == wanted {
            return event;
        }
    }
}

fn account(id: &str) -> Profile {
    Profile {
        id: id.into(),
        name: "Fake account".into(),
        kind: ProfileKind::Account {
            sign_in: AccountSignIn::Subscription,
        },
        models: None,
        default_model: None,
        has_secret: false,
    }
}

// A saved account connection: its folder, empty, and the deps its runs get.
fn account_parts(lab: &Lab, clock: Clock) -> (ProfileStore, PathBuf, Parts) {
    let app = lab.root.path().join("app");
    fs::create_dir_all(&app).unwrap();
    let store = ProfileStore::new(&app.join("profiles.json"), Box::new(MemoryStore::new()));
    store.save(account("acct-fake-1"), None).unwrap();
    let folder = store.config_dir_for("acct-fake-1").unwrap();
    let env = run_env_with(&store, "acct-fake-1", &lab.owner_env()).unwrap();
    let parts = lab.parts(env, "2.1.358", clock);
    (store, folder, parts)
}

fn same(a: &Path, b: &Path) -> bool {
    fs::canonicalize(a).ok().is_some() && fs::canonicalize(a).ok() == fs::canonicalize(b).ok()
}

fn empty(folder: &Path) -> bool {
    fs::read_dir(folder).unwrap().count() == 0
}

fn on_thread<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> std::sync::mpsc::Receiver<T> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx
}

// The core's sign-in tabs on a hub of their own, as the pty_hub tests build it.
struct Rig {
    lab: Lab,
    parts: Parts,
    hub: &'static PtyHub,
    tabs: &'static SignInTabs,
}

impl Rig {
    fn new(lab: Lab, clock: Clock) -> Rig {
        let parts = owner(&lab, clock);
        Rig::with(lab, parts)
    }

    fn with(lab: Lab, parts: Parts) -> Rig {
        let clock = parts.clock;
        let tabs = SignInTabs::with_clock(Box::new(move || clock.now()));
        Rig {
            lab,
            parts,
            hub: Box::leak(Box::new(PtyHub::default())),
            tabs: Box::leak(Box::new(tabs)),
        }
    }

    fn open(&self, choice: Option<&str>) -> Value {
        let deps = self.parts.deps();
        let opened =
            sign_in_terminal_with(&deps, self.hub, self.tabs, Some(&self.lab.home), choice)
                .expect("the sign-in tab opens");
        let opened = serde_json::to_value(opened).unwrap();
        self.hub.resize(id_of(&opened), 120, 40).unwrap();
        opened
    }

    fn state(&self, id: &str) -> Result<Value, String> {
        tab_state_with(self.hub, self.tabs, id).map(|s| serde_json::to_value(s).unwrap())
    }

    #[cfg_attr(not(unix), allow(dead_code))]
    fn during(&self, id: &str) -> Result<Value, String> {
        tab_state_during_with(&self.parts.deps(), self.hub, self.tabs, id)
            .map(|s| serde_json::to_value(s).unwrap())
    }

    // Reads the state until `ok` holds; never use it to wait for an end, which a read forgets.
    fn wait_state(&self, id: &str, what: &str, ok: impl Fn(&Value) -> bool) -> Value {
        let until = Instant::now() + WAIT;
        loop {
            let state = self.state(id).expect("a sign-in tab");
            if ok(&state) {
                return state;
            }
            assert!(Instant::now() < until, "{what}: {state}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn code(&self, id: &str, code: &str) -> Result<(), String> {
        tab_code_with(self.hub, self.tabs, id, code)
    }

    fn exited(&self, id: &str) -> Option<i32> {
        let until = Instant::now() + WAIT;
        loop {
            let info = self.hub.list().into_iter().find(|i| i.id == id);
            if let Some(code) = info.as_ref().and_then(|i| i.exited) {
                return Some(code);
            }
            assert!(Instant::now() < until, "the tab's program never ended");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        for info in self.hub.list() {
            self.hub.close(&info.id);
        }
    }
}

fn id_of(opened: &Value) -> &str {
    opened["ptyId"].as_str().expect("a pty id")
}

fn login_flag(opened: &Value) -> bool {
    opened
        .get("login")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn at_prompt(state: &Value) -> bool {
    state["atPrompt"] == json!(true)
}

fn signs_in(lab: &Lab, parts: Parts, label: &str) {
    lab.script(&waiting(&[
        "sleep 200",
        "credentials",
        "print Login successful.",
        "exit 0",
    ]));
    let (events, result) = spawn_sign_in(parts, &choice(parts, label)).finish(WAIT * 2);
    result.expect("the sign-in runs");
    assert_eq!(events.last().map(phase), Some("done"), "{events:?}");
    assert!(parts.tabs().is_empty(), "no tab: {events:?}");
}

#[test]
fn the_help_decides_the_route() {
    for name in VERSIONS {
        let lab = Lab::new();
        lab.help_from(name);
        let parts = owner(&lab, Clock::real());
        assert_eq!(labels(parts), LABELS, "{name}");
        let offers = offers_with(&parts.deps()).expect("the help answered");
        assert!(offers.login && offers.status && offers.logout, "{name}");
        assert_eq!(offers.choices.len(), 3, "{name}: {:?}", offers.choices);
        signs_in(&lab, parts, LABELS[0]);
    }

    for command in ["claude auth --help", "other-tool auth --help"] {
        let lab = Lab::new();
        let text = help_of("help-no-auth.txt", command);
        lab.help(&text, &text);
        let rig = Rig::new(lab, Clock::real());
        assert!(labels(rig.parts).is_empty(), "{command}");
        let offers = offers_with(&rig.parts.deps()).expect("the help answered");
        assert!(!offers.login, "{command}");
        let (result, events) = quiet(rig.parts, PLAIN_CHOICE);
        assert!(result.is_err(), "{command}: no hidden run without auth");
        assert!(events.is_empty());
        assert!(logins(&rig.lab).is_empty());
        let opened = rig.open(None);
        assert!(!login_flag(&opened), "{command}: {opened}");
    }
}

#[test]
fn versions_are_not_listed() {
    for version in ["9.9.999 (fake future build)", "0.0.1 (fake old build)"] {
        let lab = Lab::new();
        lab.version_text(&format!("{version}\n"));
        let parts = lab.parts(lab.owner_env(), version, Clock::real());
        assert_eq!(labels(parts), LABELS, "{version}");
        signs_in(&lab, parts, LABELS[0]);
    }
}

fn without_lines(text: &str, words: &[&str]) -> String {
    text.lines()
        .filter(|l| !words.iter().any(|w| l.trim_start().starts_with(w)))
        .map(|l| format!("{l}\n"))
        .collect()
}

#[test]
fn no_login_in_help_goes_to_the_terminal() {
    let auth = help_of("help-2.1.358.txt", "claude auth --help");
    let login = help_of("help-2.1.358.txt", "claude auth login --help");
    for missing in ["login", "status"] {
        let lab = Lab::new();
        lab.help(&without_lines(&auth, &[missing]), &login);
        let parts = owner(&lab, Clock::real());
        assert!(labels(parts).is_empty(), "without {missing}");
        let offers = offers_with(&parts.deps()).expect("the help answered");
        assert_eq!(offers.login, missing != "login");
        assert_eq!(offers.status, missing != "status");
        let (spec, _, login_tab) = terminal_spec_with(&parts.deps(), Some(&lab.home), None);
        assert!(!login_tab, "without {missing}: the agent itself");
        assert!(spec.args.is_empty(), "{:?}", spec.args);
        assert!(logins(&lab).is_empty());
    }
}

fn login_help_with(options: &[&str]) -> String {
    let all = ["--claudeai", "--console", "--sso"];
    let drop: Vec<&str> = all.into_iter().filter(|o| !options.contains(o)).collect();
    without_lines(
        &help_of("help-2.1.358.txt", "claude auth login --help"),
        &drop,
    )
}

fn auth_help() -> String {
    help_of("help-2.1.358.txt", "claude auth --help")
}

#[test]
fn choices_follow_the_login_help() {
    let lab = Lab::new();
    let parts = owner(&lab, Clock::real());
    assert_eq!(labels(parts), LABELS);

    let lab = Lab::new();
    lab.help(&auth_help(), &login_help_with(&["--sso"]));
    let parts = owner(&lab, Clock::real());
    assert_eq!(labels(parts), [LABELS[1]]);
    lab.script(&waiting(&["exit 1"]));
    let (events, _) = spawn_sign_in(parts, &choice(parts, LABELS[1])).finish(WAIT * 2);
    assert_eq!(events.last().map(phase), Some("failed"), "{events:?}");
    let runs = logins(&lab);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].args, ["auth", "login", "--sso"]);

    let lab = Lab::new();
    lab.help(&auth_help(), &login_help_with(&[]));
    let parts = owner(&lab, Clock::real());
    assert_eq!(
        choices(parts),
        json!([{ "id": "plain", "label": "Sign in" }])
    );
}

#[test]
fn a_help_without_options_offers_the_plain_login() {
    assert_eq!(PLAIN_CHOICE, "plain");
    let lab = Lab::new();
    lab.help(&auth_help(), &login_help_with(&[]));
    let parts = owner(&lab, Clock::real());
    assert_eq!(
        choices(parts),
        json!([{ "id": PLAIN_CHOICE, "label": "Sign in" }])
    );
    let offers = offers_with(&parts.deps()).unwrap();
    assert!(offers.choices.is_empty(), "{:?}", offers.choices);
    signs_in(&lab, parts, "Sign in");
    let runs = logins(&lab);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].args, ["auth", "login"], "no option");
}

// A new modification time for the program, without opening it for writing.
fn touch_program(path: &Path) {
    #[cfg(windows)]
    let file = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .access_mode(0x100)
            .open(path)
            .unwrap()
    };
    #[cfg(not(windows))]
    let file = fs::File::open(path).unwrap();
    let modified = fs::metadata(path).unwrap().modified().unwrap();
    file.set_modified(modified + Duration::from_secs(7))
        .unwrap();
}

#[test]
fn the_help_is_cached_per_program() {
    let lab = Lab::new();
    lab.script(&waiting(&["exit 1"]));
    let parts = owner(&lab, Clock::real());
    let id = choice(parts, LABELS[0]);
    for _ in 0..2 {
        let (events, _) = spawn_sign_in(parts, &id).finish(WAIT * 2);
        assert_eq!(events.last().map(phase), Some("failed"), "{events:?}");
    }
    assert_eq!(labels(parts), LABELS);
    offers_with(&parts.deps()).unwrap();
    assert_eq!(logins(&lab).len(), 2, "two sign-ins ran");
    assert_eq!(started(&lab, HELP), 1, "one help run for two sign-ins");
    assert_eq!(started(&lab, LOGIN_HELP), 1);

    touch_program(&lab.program);
    assert_eq!(labels(parts), LABELS);
    assert_eq!(started(&lab, HELP), 2, "a new modification time asks again");
    assert_eq!(started(&lab, LOGIN_HELP), 2);
}

// Moves the clock past each help's limit in turn until `answer` comes.
fn past_the_help<T>(answer: &std::sync::mpsc::Receiver<T>, parts: Parts) -> T {
    // On a busy machine the fake help can take seconds to start and note its run.
    for _ in 0..10 {
        if let Ok(value) = answer.recv_timeout(Duration::from_millis(4000)) {
            return value;
        }
        parts.clock.set_ms(parts.clock.ms() + ACCOUNT_HELP_MS + 1);
    }
    answer
        .recv_timeout(GONE)
        .expect("an answer after the help's limit")
}

#[test]
fn a_help_time_out_is_asked_again() {
    let lab = Lab::new();
    lab.help_sleep(Some(120_000));
    let rig = Rig::new(lab, Clock::manual());
    let parts = rig.parts;

    let offers = on_thread(move || offers_with(&parts.deps()).map(|_| ()));
    assert!(offers.recv_timeout(Duration::from_millis(1500)).is_err());
    parts.clock.set_ms(ACCOUNT_HELP_MS + 1);
    let answer = offers.recv_timeout(GONE).expect("the help is given up");
    assert!(answer.is_err(), "a time-out is an error");

    let id = "fake-any-choice".to_string();
    let sign_in = on_thread(move || quiet(parts, &id));
    let (result, events) = past_the_help(&sign_in, parts);
    assert_eq!(
        result,
        Err(NO_ANSWER.to_string()),
        "not cached: asked again"
    );
    assert!(events.is_empty());
    assert!(logins(&rig.lab).is_empty());

    let (deps_parts, hub, tabs, home) = (parts, rig.hub, rig.tabs, rig.lab.home.clone());
    let terminal = on_thread(move || {
        sign_in_terminal_with(&deps_parts.deps(), hub, tabs, Some(&home), None).map(|_| ())
    });
    let answer = past_the_help(&terminal, parts);
    assert_eq!(answer, Err(NO_ANSWER.to_string()));
    assert!(rig.hub.list().is_empty(), "no tab opens");

    let asked = started(&rig.lab, HELP);
    assert!(asked >= 3, "each time-out asked again: {asked}");
    rig.lab.help_sleep(None);
    let offers = offers_with(&parts.deps()).expect("an answer now");
    assert!(offers.login);
    assert_eq!(started(&rig.lab, HELP), asked + 1);
}

#[test]
fn the_help_limit_holds_at_n_and_n_plus_one() {
    assert_eq!(ACCOUNT_HELP_MS, 21_000);
    let lab = Lab::new();
    lab.help_sleep(Some(120_000));
    let parts = owner(&lab, Clock::manual());
    let answer = on_thread(move || offers_with(&parts.deps()).is_err());
    assert!(answer.recv_timeout(Duration::from_millis(1500)).is_err());
    parts.clock.set_ms(ACCOUNT_HELP_MS);
    assert!(
        answer.recv_timeout(Duration::from_millis(2000)).is_err(),
        "given up at {ACCOUNT_HELP_MS} ms"
    );
    parts.clock.set_ms(ACCOUNT_HELP_MS + 1);
    assert_eq!(
        answer.recv_timeout(GONE),
        Ok(true),
        "not given up after the limit"
    );
}

#[test]
fn the_help_runs_as_the_owner() {
    let lab = Lab::new();
    lab.writes_config();
    let (_store, folder, parts) = account_parts(&lab, Clock::real());
    assert!(empty(&folder));
    offers_with(&parts.deps()).expect("the help answered");
    assert_eq!(labels(parts), LABELS);
    let helps: Vec<RunRecord> = lab
        .runs()
        .into_iter()
        .filter(|r| r.args.iter().any(|a| a == "--help"))
        .collect();
    assert!(!helps.is_empty());
    for run in &helps {
        for name in ["CLAUDE_CONFIG_DIR", "CLAUDE_SECURESTORAGE_CONFIG_DIR"] {
            assert!(
                run.env.get(name).is_none_or(|v| v.is_empty()),
                "{name} reached the help: {:?}",
                run.env.get(name)
            );
        }
    }
    assert!(empty(&folder), "the help left the account's folder empty");
}

fn signed_out_answer() -> String {
    fixture_json("status-signed-out.json")["answer"].to_string()
}

fn fields(name: &str) -> Value {
    fixture_json(name)["fields"].clone()
}

#[test]
fn status_reads_logged_in_on_any_version() {
    for version in ["9.9.999 (fake future build)", "", "not a version"] {
        let lab = Lab::new();
        lab.version_text(&format!("{version}\n"));
        let parts = lab.parts(lab.owner_env(), version, Clock::real());
        lab.status_answer(&signed_out_answer(), 1);
        let status = status_json(&status_with(&parts.deps()));
        assert_eq!(status["state"], "signedOut", "{version:?}: {status}");
        lab.status_answer(&fields("status-signed-in-pro.json").to_string(), 0);
        let status = status_json(&status_with(&parts.deps()));
        assert_eq!(status["state"], "signedIn", "{version:?}: {status}");
        assert!(
            lab.runs_of(STATUS).len() >= 2,
            "{version:?}: the status ran"
        );
    }
}

#[test]
fn status_kind_from_its_fields() {
    let lab = Lab::new();
    let parts = owner(&lab, Clock::real());
    let mut no_plan = fields("status-signed-in-pro.json");
    no_plan.as_object_mut().unwrap().remove("subscriptionType");
    let mut none = fields("status-signed-in-pro.json");
    none["authMethod"] = json!("none");
    let mut other = fields("status-signed-in-pro.json");
    other["authMethod"] = json!("_fake_console_method");
    let cases = [
        (
            fixture_json("status-key.json")["answer"].clone(),
            json!("key"),
        ),
        (
            fields("status-signed-in-enterprise.json"),
            json!("organization"),
        ),
        (fields("status-signed-in-pro.json"), json!("subscription")),
        (fields("status-signed-in-max.json"), json!("subscription")),
        (fields("status-signed-in-team.json"), json!("subscription")),
        (no_plan, json!("subscription")),
        (none, Value::Null),
        (other, Value::Null),
    ];
    for (answer, kind) in cases {
        lab.status_answer(&answer.to_string(), 0);
        let status = status_json(&status_with(&parts.deps()));
        assert_eq!(status["state"], "signedIn", "{answer}");
        assert_eq!(status["kind"], kind, "{answer}");
        for private in [
            "probe@example.invalid",
            "Fake organization",
            "/work/agent-config",
        ] {
            assert!(!status.to_string().contains(private), "{status}");
        }
    }
}

#[test]
fn unreadable_status_is_unknown() {
    let lab = Lab::new();
    let parts = owner(&lab, Clock::real());
    let text: Vec<String> = fixture_json("status-signed-out-text.json")["answer"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap().to_string())
        .collect();
    let cases = [
        (text.join("\n") + "\n", 1),
        ("{\"authMethod\": \"claude.ai\"}".to_string(), 0),
        ("{\"loggedIn\": \"yes\"}".to_string(), 0),
        ("[]".to_string(), 0),
        (String::new(), 0),
    ];
    for (answer, exit) in cases {
        lab.status_answer(&answer, exit);
        let status = status_json(&status_with(&parts.deps()));
        assert_eq!(status["state"], "unknown", "{answer:?}");
    }

    let slow = Lab::new();
    slow.status_answer(&signed_out_answer(), 1);
    slow.status_sleep(120_000);
    let parts = owner(&slow, Clock::manual());
    let answer = spawn_status(parts);
    assert!(answer.recv_timeout(Duration::from_millis(1500)).is_err());
    parts.clock.set_ms(29_000);
    assert!(
        answer.recv_timeout(Duration::from_millis(1500)).is_err(),
        "before 30 s"
    );
    parts.clock.set_ms(30_001);
    let status = answer.recv_timeout(GONE).expect("given up after 30 s");
    assert_eq!(status["state"], "unknown");
}

// Moves the clock to `ms` and waits for the poll it allows to have answered, and for the core
// to have read that answer before the clock moves again.
fn poll_at(lab: &Lab, parts: Parts, ms: u64) {
    let before = ended(lab, STATUS);
    parts.clock.set_ms(ms);
    wait_ended(lab, STATUS, before + 1);
    std::thread::sleep(Duration::from_millis(2_000));
}

fn assert_stopped(lab: &Lab, login: &RunRecord, sleeper: Option<u32>) {
    assert!(gone_within(login.pid, GONE), "the login was stopped");
    if let Some(pid) = sleeper {
        assert!(gone_within(pid, GONE), "its process group was stopped");
    }
    let _ = lab;
}

#[test]
fn a_waiting_run_ends_when_the_status_says_signed_in() {
    let lab = Lab::new();
    lab.script(&waiting(&["wait"]));
    let parts = owner(&lab, Clock::manual());
    let (run, id) = start(&lab, parts, LABELS[0]);
    poll_at(&lab, parts, 5_000);
    poll_at(&lab, parts, 10_000);
    parts.clock.set_ms(12_000);
    lab.sign_in(&lab.owner_config());
    let polls = ended(&lab, STATUS);
    assert!(
        run.nothing_for(Duration::from_millis(1500)),
        "no poll before 15 s"
    );
    assert_eq!(ended(&lab, STATUS), polls);

    poll_at(&lab, parts, 15_000);
    let login = logins(&lab).pop().unwrap();
    std::thread::sleep(Duration::from_millis(700));
    assert!(
        alive(login.pid),
        "the run gets {ACCOUNT_DONE_DRAIN_MS} ms to exit first"
    );
    parts.clock.set_ms(15_000 + ACCOUNT_DONE_DRAIN_MS + 100);
    let (events, result) = run.finish(WAIT);
    assert_eq!(result.as_deref(), Ok(id.as_str()));
    assert_eq!(phases(&events), ["done"], "{events:?}");
    assert!(
        events
            .iter()
            .all(|e| field(e, "loginId") == Some(id.as_str()))
    );
    assert_stopped(&lab, &login, lab.sleeper_pid());
    assert!(parts.tabs().is_empty());
}

#[test]
fn signed_in_lets_the_run_finish_first() {
    assert_eq!(ACCOUNT_DONE_DRAIN_MS, 2_000);
    let lab = Lab::new();
    lab.script(&waiting(&[
        "await go",
        "credentials",
        "mark wrote",
        "await go2",
        "print Login successful.",
        "exit 0",
    ]));
    let parts = owner(&lab, Clock::manual());
    let (run, _) = start(&lab, parts, LABELS[0]);
    lab.mark("go");
    assert!(lab.wait_mark("wrote", WAIT));
    poll_at(&lab, parts, 5_000);
    std::thread::sleep(Duration::from_millis(200));
    lab.mark("go2");
    let (events, _) = run.finish(WAIT);
    assert_eq!(phases(&events), ["done"], "{events:?}");
    let login = logins(&lab).pop().unwrap();
    assert!(
        login.end.is_some(),
        "the login exited on its own, never killed"
    );
}

#[test]
fn the_status_runs_during_a_sign_in() {
    let lab = Lab::new();
    lab.script(&waiting(&["wait"]));
    let (_store, folder, parts) = account_parts(&lab, Clock::manual());
    let (run, id) = start(&lab, parts, LABELS[0]);
    poll_at(&lab, parts, 5_000);
    let poll = lab.runs_of(STATUS).pop().unwrap();
    let seen = poll
        .env
        .get("CLAUDE_CONFIG_DIR")
        .expect("the poll runs in the folder");
    assert!(same(Path::new(seen), &folder), "{seen}");
    cancel(&run, &id);
}

#[test]
fn a_sign_in_starts_only_when_signed_out() {
    let lab = Lab::new();
    lab.script(&waiting(&["exit 1"]));
    let parts = owner(&lab, Clock::real());
    let id = choice(parts, LABELS[0]);
    lab.sign_in(&lab.owner_config());
    let (result, events) = quiet(parts, &id);
    assert!(result.is_err(), "signed in already");
    assert!(events.is_empty());
    assert!(logins(&lab).is_empty());

    fs::remove_file(lab.owner_config().join(".credentials.json")).unwrap();
    let (events, _) = spawn_sign_in(parts, &id).finish(WAIT * 2);
    assert_eq!(events.last().map(phase), Some("failed"));
    let login = logins(&lab).pop().unwrap();
    assert!(
        lab.runs_of(STATUS).iter().any(|r| r.at < login.at),
        "the status is asked before the login starts"
    );
}

#[test]
fn exit_zero_and_signed_in_is_done() {
    let lab = Lab::new();
    let parts = owner(&lab, Clock::real());
    signs_in(&lab, parts, LABELS[0]);

    let lab = Lab::new();
    lab.script(&waiting(&["sleep 200", "exit 0"]));
    let parts = owner(&lab, Clock::real());
    let (events, _) = spawn_sign_in(parts, &choice(parts, LABELS[0])).finish(WAIT * 2);
    assert_eq!(
        events.last().map(phase),
        Some("failed"),
        "exit 0, signed out: {events:?}"
    );
    assert!(events.iter().all(|e| phase(e) != "done"));
}

#[test]
fn silence_never_falls_back() {
    let lab = Lab::new();
    lab.script(&steps(&["sleeper", "wait"]));
    let parts = owner(&lab, Clock::manual());
    let run = spawn_sign_in(parts, &choice(parts, LABELS[0]));
    assert!(run.nothing_for(Duration::from_millis(1500)));
    poll_at(&lab, parts, 540_000);
    assert!(
        run.nothing_for(SETTLE),
        "nine silent minutes are no question"
    );
    assert!(parts.tabs().is_empty());
    assert!(alive(logins(&lab).pop().unwrap().pid));

    lab.sign_in(&lab.owner_config());
    poll_at(&lab, parts, 540_000 + ACCOUNT_STATUS_POLL_MS + 1);
    parts
        .clock
        .set_ms(540_000 + ACCOUNT_STATUS_POLL_MS + ACCOUNT_DONE_DRAIN_MS + 200);
    let (events, _) = run.finish(WAIT);
    assert_eq!(phases(&events), ["done"], "{events:?}");
    assert!(parts.tabs().is_empty());
}

// A run waiting at its prompt while its next status run hangs.
fn hanging_status(lab: &Lab, parts: Parts) -> (SignInRun, String, RunRecord) {
    lab.script(&waiting(&["wait"]));
    let (run, id) = start(lab, parts, LABELS[0]);
    lab.status_sleep(120_000);
    let before = started(lab, STATUS);
    parts.clock.set_ms(5_000);
    wait_started(lab, STATUS, before + 1);
    std::thread::sleep(Duration::from_millis(300));
    let status = lab.runs_of(STATUS).pop().unwrap();
    assert!(
        status.end.is_none() && alive(status.pid),
        "the status hangs"
    );
    (run, id, status)
}

fn cancel_limit() -> Duration {
    Duration::from_millis(ACCOUNT_CANCEL_MS + 1_000)
}

#[test]
fn cancel_ends_the_run_while_a_status_hangs() {
    assert_eq!(ACCOUNT_CANCEL_MS, 1_000);
    let lab = Lab::new();
    let parts = owner(&lab, Clock::manual());
    let (run, id, _) = hanging_status(&lab, parts);
    let login = logins(&lab).pop().unwrap();
    let sleeper = lab.sleeper_pid();
    let asked = Instant::now();
    sign_in_cancel(&id);
    assert!(
        asked.elapsed() <= cancel_limit(),
        "cancel took {:?}",
        asked.elapsed()
    );
    let wait = Duration::from_millis(ACCOUNT_CANCEL_MS + 2_000);
    assert!(gone_within(login.pid, wait), "the run ended");
    if let Some(pid) = sleeper {
        assert!(gone_within(pid, wait), "its group is gone");
    }
    let (events, result) = run.finish(WAIT);
    assert_eq!(result.as_deref(), Ok(id.as_str()));
    let end = events.last().expect("an outcome");
    assert_eq!(phase(end), "failed", "{events:?}");
    assert_eq!(field(end, "message"), Some("Cancelled"));
    assert!(
        account_sign_in_code(id.clone(), CODE.into()).is_err(),
        "a cancelled run is unregistered"
    );
}

#[test]
fn cancel_stops_a_status_in_flight() {
    let lab = Lab::new();
    let parts = owner(&lab, Clock::manual());
    let (run, id, status) = hanging_status(&lab, parts);
    sign_in_cancel(&id);
    let wait = Duration::from_millis(ACCOUNT_CANCEL_MS + 2_000);
    assert!(
        gone_within(status.pid, wait),
        "the status run in flight was stopped"
    );
    let _ = run.finish(WAIT);
}

#[test]
fn open_again_gets_a_new_id_with_a_status_in_flight() {
    let lab = Lab::new();
    let parts = owner(&lab, Clock::manual());
    let (run, id, _) = hanging_status(&lab, parts);
    sign_in_cancel(&id);
    let _ = fs::remove_file(lab.ctl.join("status.sleep"));
    let again = spawn_sign_in(parts, &choice(parts, LABELS[0]));
    let second = url_id(&again);
    assert_ne!(second, id, "Open again answers a new loginId");
    let _ = run.finish(WAIT);
    cancel(&again, &second);
}

#[test]
fn open_again_starts_a_new_run() {
    let lab = Lab::new();
    lab.script(&waiting(&["wait"]));
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    let first = logins(&lab).pop().unwrap();
    let sleeper = lab.sleeper_pid();
    sign_in_cancel(&id);
    fs::remove_file(lab.ctl.join("prompted")).unwrap();
    let (again, second) = start(&lab, parts, LABELS[0]);
    assert_ne!(second, id);
    assert_stopped(&lab, &first, sleeper);
    let runs = logins(&lab);
    assert_eq!(runs.len(), 2, "a new run");
    assert_eq!(runs[1].args, runs[0].args, "with the same choice");
    assert!(alive(runs[1].pid));
    let _ = run.finish(WAIT);
    cancel(&again, &second);
}

// The recorded pipes sessions of `auth login`, each as the fake's steps.
fn recorded_logins() -> Vec<(String, Vec<String>, String)> {
    recorded_chunks("login-pipes.txt")
        .into_iter()
        .filter(|(heading, chunks)| {
            heading.starts_with("auth login") && chunks.concat().ends_with(PROMPT.as_bytes())
        })
        .map(|(heading, chunks)| {
            let text = String::from_utf8(chunks.concat()).unwrap();
            let address = text
                .lines()
                .find(|l| l.starts_with("https://"))
                .unwrap()
                .to_string();
            let mut all: Vec<String> = chunks.iter().map(|c| hex_step(c)).collect();
            all.extend(steps(&["sleeper", "mark prompted", "wait"]));
            (heading, all, address)
        })
        .collect()
}

#[test]
fn the_paste_prompt_waits() {
    let recorded = recorded_logins();
    assert!(recorded.len() >= 4, "{}", recorded.len());
    let runs: Vec<(String, Lab, Parts, SignInRun, String)> = recorded
        .into_iter()
        .map(|(heading, script, address)| {
            let lab = Lab::new();
            lab.script(&script);
            let parts = owner(&lab, Clock::real());
            let run = spawn_sign_in(parts, &choice(parts, LABELS[0]));
            let first = run.next_event(WAIT).expect("the address is shown");
            assert_eq!(field(&first, "url"), Some(address.as_str()), "{heading}");
            let id = field(&first, "loginId").unwrap().to_string();
            assert!(lab.wait_mark("prompted", WAIT), "{heading}");
            (heading, lab, parts, run, id)
        })
        .collect();
    std::thread::sleep(SETTLE);
    for (heading, lab, parts, run, id) in &runs {
        assert!(
            run.nothing_for(Duration::from_millis(300)),
            "{heading}: still waiting"
        );
        assert!(parts.tabs().is_empty(), "{heading}: no terminal");
        assert!(alive(logins(lab).pop().unwrap().pid), "{heading}");
        let events = cancel(run, id);
        assert_eq!(events.last().map(phase), Some("failed"), "{heading}");
    }
}

#[test]
fn an_unknown_question_falls_back() {
    let lab = Lab::new();
    lab.script(&steps(&[
        "print Opening browser to sign in…",
        "sleeper",
        "prompt Choose an organization for this sign-in [1-2] > ",
        "wait",
    ]));
    let parts = owner(&lab, Clock::real());
    let id = choice(parts, LABELS[1]);
    let (events, result) = spawn_sign_in(parts, &id).finish(FALLBACK_WAIT);
    result.expect("the run started");
    let end = events.last().expect("an outcome");
    assert_eq!(phase(end), "fallback", "{events:?}");
    assert_eq!(field(end, "ptyId"), Some(TAB_ID));
    assert_eq!(parts.tabs(), [Some(id)], "the tab runs the same choice");
    assert_stopped(&lab, &logins(&lab).pop().unwrap(), lab.sleeper_pid());
}

#[test]
fn a_code_reaches_the_input_once() {
    let lab = Lab::new();
    lab.script(&waiting(&[
        "read",
        "prompt Checking the code… ",
        "await finish",
        "credentials",
        "print Login successful.",
        "exit 0",
    ]));
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    armed_code(&id, &format!("  {CODE}\n")).expect("the run takes the code");
    let input = wait_input(&lab, "\n");
    assert!(
        input_is(&input, CODE),
        "exactly the code and one line end: {input:?}"
    );
    std::thread::sleep(SETTLE);
    assert!(
        run.nothing_for(Duration::from_millis(300)),
        "the agent's progress is no question"
    );
    assert!(parts.tabs().is_empty());
    lab.mark("finish");
    let (events, _) = run.finish(WAIT);
    assert_eq!(events.last().map(phase), Some("done"), "{events:?}");
    assert!(input_is(&lab.input(), CODE), "{:?}", lab.input());
}

#[test]
fn a_code_before_the_prompt_is_refused() {
    let lab = Lab::new();
    let mut script = steps(&[
        "print Opening browser to sign in…",
        "print If the browser didn't open, visit:",
    ]);
    script.push(format!("print {ADDRESS}"));
    script.extend(steps(&["sleeper", "await ready"]));
    script.push(format!("prompt {PROMPT}"));
    script.extend(steps(&["mark prompted", "read", "wait"]));
    lab.script(&script);
    let parts = owner(&lab, Clock::real());
    let run = spawn_sign_in(parts, &choice(parts, LABELS[0]));
    let id = url_id(&run);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(
        account_sign_in_code(id.clone(), CODE.into()),
        Err(NOT_WAITING.to_string())
    );
    assert_eq!(
        account_sign_in_code("fake-unknown-login".into(), CODE.into()).map_err(|e| e.is_empty()),
        Err(false),
        "an unknown loginId is refused"
    );
    lab.mark("ready");
    assert!(lab.wait_mark("prompted", WAIT));
    armed_code(&id, CODE).expect("at the prompt");
    assert!(input_is(&wait_input(&lab, "\n"), CODE), "{:?}", lab.input());
    cancel(&run, &id);
    assert!(
        account_sign_in_code(id, CODE.into()).is_err(),
        "an ended loginId is refused"
    );
}

#[test]
fn a_second_code_before_the_next_prompt_is_refused() {
    let lab = Lab::new();
    lab.script(&waiting(&["read", "wait"]));
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    armed_code(&id, CODE).unwrap();
    let other = "FAKE_CODE_1111#FAKE_STATE_1111";
    assert_eq!(
        account_sign_in_code(id.clone(), other.into()),
        Err(NOT_WAITING.to_string())
    );
    wait_input(&lab, "\n");
    std::thread::sleep(SETTLE);
    assert_eq!(
        account_sign_in_code(id.clone(), other.into()),
        Err(NOT_WAITING.to_string())
    );
    assert!(input_is(&lab.input(), CODE), "{:?}", lab.input());
    cancel(&run, &id);
}

// The refusal an armed run gives `code`, waiting for the run to arm first.
fn armed_refusal(id: &str, code: &str) -> String {
    match armed_code(id, code) {
        Ok(()) => panic!("{:?} was taken", code.escape_debug().to_string()),
        Err(e) => e,
    }
}

fn sized(n: usize) -> String {
    let left = (n - 1) / 2;
    format!("{}#{}", "a".repeat(left), "b".repeat(n - 1 - left))
}

#[test]
fn a_code_is_checked_first() {
    assert_eq!((ACCOUNT_CODE_MIN, ACCOUNT_CODE_MAX), (8, 512));
    for n in [8, 512] {
        let code = sized(n);
        assert_eq!(check_code(&code, None), Ok(code.as_str()), "{n}");
    }
    assert_eq!(
        check_code(" \tabc#defg\r\n", None),
        Ok("abc#defg"),
        "trimmed"
    );
    let bad = [
        sized(7),
        sized(513),
        "FAKE_CODE 0000#FAKE_STATE_0000".to_string(),
        "FAKE_CODÉ_0000#FAKE_STATE_0000".to_string(),
        "FAKE_CODE_\u{7}0000#FAKE_STATE_0000".to_string(),
        "FAKE_CODE_\u{200b}0000#FAKE_STATE_0000".to_string(),
        " \t \r\n ".to_string(),
    ];
    for code in &bad {
        let shown = code.escape_debug().to_string();
        let refused = check_code(code, None).expect_err(&shown);
        assert!(refused.starts_with(NOT_A_CODE), "{shown}: {refused}");
    }

    let lab = Lab::new();
    lab.script(&waiting(&["read", "wait"]));
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    for code in &bad {
        let refused = armed_refusal(&id, code);
        let shown = code.escape_debug().to_string();
        assert!(refused.starts_with(NOT_A_CODE), "{shown}: {refused}");
    }
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(lab.input(), "", "no refused code reached the fake");
    armed_code(&id, CODE).expect("the run is still armed");
    assert!(input_is(&wait_input(&lab, "\n"), CODE), "{:?}", lab.input());
    cancel(&run, &id);
}

#[test]
fn a_code_without_its_hash_is_refused() {
    for code in [
        "FAKE_CODE_0000",
        "#FAKE_CODE_0000",
        "FAKE_CODE_0000#",
        "FAKE#CODE#0000",
    ] {
        let refused = check_code(code, None).expect_err(code);
        assert!(refused.starts_with(NOT_A_CODE), "{code}: {refused}");
    }
    assert!(check_code("FAKE_CODE_0000#S", None).is_ok());

    let lab = Lab::new();
    lab.script(&waiting(&["read", "wait"]));
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    assert!(armed_refusal(&id, "FAKE_CODE_0000").starts_with(NOT_A_CODE));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(lab.input(), "");
    cancel(&run, &id);
}

#[test]
fn no_address_is_needed_for_a_code() {
    assert!(
        check_code(CODE, Some("FAKE_OTHER_STATE")).is_ok(),
        "no binding to a state"
    );
    let lab = Lab::new();
    let mut script = steps(&["print Opening browser to sign in…", "sleeper"]);
    script.push(format!("prompt {PROMPT}"));
    script.extend(steps(&["mark prompted", "read", "wait"]));
    lab.script(&script);
    let parts = owner(&lab, Clock::real());
    let run = spawn_sign_in(parts, &choice(parts, LABELS[0]));
    assert!(lab.wait_mark("prompted", WAIT));
    // No address was printed, so no url event names the run; the waiting run answers its id.
    let id = quiet(parts, &choice(parts, LABELS[0]))
        .0
        .expect("the waiting run's id");
    armed_code(&id, "FAKE_CODE_2222#FAKE_ANY_STATE").expect("the shape alone is checked");
    assert!(input_is(
        &wait_input(&lab, "\n"),
        "FAKE_CODE_2222#FAKE_ANY_STATE"
    ));
    cancel(&run, &id);
}

const SECRET: &str = "FAKE_CODE_7777#FAKE_STATE_7777";
const SECRET_PARTS: [&str; 3] = ["CODE_7777", "STATE_7777", "7777"];

fn holds_no_secret(what: &str, text: &str) {
    for part in SECRET_PARTS {
        assert!(!text.contains(part), "{what} holds {part}: {text}");
    }
}

#[test]
fn a_code_is_never_logged_or_sent_as_an_event() {
    let lab = Lab::new();
    lab.script(&waiting(&[
        "read",
        "echo Couldn't log in: That code wasn't accepted: ",
        "exit 1",
    ]));
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    armed_code(&id, SECRET).unwrap();
    let (events, result) = run.finish(WAIT);
    assert!(lab.input().contains(SECRET), "the fake read it");
    assert!(phases(&events).contains(&"codeRefused"), "{events:?}");
    for event in &events {
        holds_no_secret("an event", &event.to_string());
    }
    holds_no_secret("the answer", &format!("{result:?}"));
    for (login, code) in [
        (id.clone(), SECRET.to_string()),
        ("fake-unknown-login".to_string(), SECRET.to_string()),
        (id.clone(), format!("{SECRET} {SECRET}")),
        ("fake-unknown-login".to_string(), "FAKE 7777".to_string()),
    ] {
        let refused = account_sign_in_code(login, code).expect_err("refused");
        holds_no_secret("an error", &refused);
    }

    let lab = Lab::new();
    lab.script(&waiting(&[
        "read",
        "echo Couldn't log in: That code wasn't accepted: ",
        "prompt Paste code here if prompted > ",
        "wait",
    ]));
    let rig = Rig::new(lab, Clock::real());
    let opened = rig.open(Some(&choice(rig.parts, LABELS[0])));
    let tab = id_of(&opened).to_string();
    rig.wait_state(&tab, "the prompt", at_prompt);
    rig.code(&tab, SECRET).expect("the tab takes it");
    let state = rig.wait_state(&tab, "the refusal", |s| s["refused"] == json!(true));
    holds_no_secret("the tab state", &state.to_string());
    let refused = rig
        .code(&tab, &format!("{SECRET} {SECRET}"))
        .expect_err("not a code");
    holds_no_secret("a tab error", &refused);
    let refused = rig.code("pty-fake-unknown", SECRET).expect_err("unknown");
    holds_no_secret("a tab error", &refused);
}

#[test]
fn a_refused_code_reads_code_refused() {
    let lab = Lab::new();
    let mut script = waiting(&[
        "read",
        "print That doesn't look like the full code. Copy all of it, including the # in the middle.",
    ]);
    script.push(format!("prompt {PROMPT}"));
    script.extend(steps(&[
        "read",
        "credentials",
        "print Login successful.",
        "exit 0",
    ]));
    lab.script(&script);
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    armed_code(&id, CODE).unwrap();
    let refused = next_phase(&run, "codeRefused");
    assert_eq!(field(&refused, "loginId"), Some(id.as_str()));
    let second = "FAKE_CODE_3333#FAKE_STATE_3333";
    armed_code(&id, second).expect("a new prompt arms the run again");
    let (events, _) = run.finish(WAIT);
    assert_eq!(events.last().map(phase), Some("done"), "{events:?}");
    assert_eq!(lab.input().matches('\n').count(), 2, "{:?}", lab.input());

    for then in [
        vec![
            "read".to_string(),
            format!("print {REFUSED_LINE}"),
            "exit 1".into(),
        ],
        steps(&["read", "exit 1"]),
    ] {
        let lab = Lab::new();
        let mut script = waiting(&[]);
        script.extend(then.clone());
        lab.script(&script);
        let parts = owner(&lab, Clock::real());
        let (run, id) = start(&lab, parts, LABELS[0]);
        armed_code(&id, CODE).unwrap();
        let (events, _) = run.finish(WAIT);
        assert!(
            phases(&events).contains(&"codeRefused"),
            "{then:?}: {events:?}"
        );
        assert!(events.iter().all(|e| phase(e) != "done"));
    }
}

// A sign-in tab of the subscription choice at its paste prompt.
fn tab_at_prompt(script: &[String], clock: Clock) -> (Rig, String) {
    let lab = Lab::new();
    lab.script(script);
    let rig = Rig::new(lab, clock);
    let opened = rig.open(Some(&choice(rig.parts, LABELS[0])));
    assert!(login_flag(&opened), "{opened}");
    let tab = id_of(&opened).to_string();
    assert!(rig.lab.wait_mark("prompted", WAIT));
    rig.wait_state(&tab, "the prompt", at_prompt);
    (rig, tab)
}

#[test]
fn tab_codes_only_reach_live_sign_in_tabs() {
    let (rig, tab) = tab_at_prompt(&waiting(&["read", "wait"]), Clock::real());
    let (spec, title, _) = terminal_spec_with(
        &rig.parts.deps(),
        Some(&rig.lab.home),
        Some(&choice(rig.parts, LABELS[0])),
    );
    let other = rig.hub.open_command(spec, title, Runs::Agent).unwrap();
    rig.hub.resize(&other, 120, 40).unwrap();
    std::thread::sleep(SETTLE);
    assert_eq!(
        rig.code(&other, CODE),
        Err(PASTE_THERE.to_string()),
        "another pty"
    );
    assert_eq!(
        rig.code("pty-fake-unknown", CODE),
        Err(PASTE_THERE.to_string())
    );
    rig.code(&tab, CODE)
        .expect("the core's own tab at its prompt");
    let input = wait_input(&rig.lab, "\n");
    assert_eq!(input.matches(CODE).count(), 1, "{input:?}");
    assert_eq!(input.trim_end(), CODE, "{input:?}");

    let (ended, gone) = tab_at_prompt(&waiting(&["await end", "exit 0"]), Clock::real());
    ended.lab.mark("end");
    ended.exited(&gone);
    assert_eq!(
        ended.code(&gone, CODE),
        Err(PASTE_THERE.to_string()),
        "an ended tab"
    );
    assert_eq!(ended.lab.input(), "");
}

#[test]
fn a_tab_code_is_refused_before_its_prompt() {
    let lab = Lab::new();
    let mut script = steps(&[
        "print Opening browser to sign in…",
        "print If the browser didn't open, visit:",
    ]);
    script.push(format!("print {ADDRESS}"));
    script.push("await ready".into());
    script.push(format!("prompt {PROMPT}"));
    script.extend(steps(&["mark prompted", "read", "wait"]));
    lab.script(&script);
    let rig = Rig::new(lab, Clock::real());
    let tab = id_of(&rig.open(Some(&choice(rig.parts, LABELS[0])))).to_string();
    rig.wait_state(&tab, "the address", |s| s["address"] == json!(ADDRESS));
    assert_eq!(
        rig.code(&tab, CODE),
        Err(PASTE_THERE.to_string()),
        "before its prompt"
    );
    rig.lab.mark("ready");
    rig.wait_state(&tab, "the prompt", at_prompt);
    rig.code(&tab, CODE).expect("at its prompt");
    assert_eq!(
        rig.code(&tab, "FAKE_CODE_1111#FAKE_STATE_1111"),
        Err(PASTE_THERE.to_string()),
        "a second code before the next prompt"
    );
    assert_eq!(wait_input(&rig.lab, "\n").trim_end(), CODE);
}

#[test]
fn a_tab_code_is_refused_at_an_unknown_question() {
    let script = steps(&[
        "print Opening browser to sign in…",
        "prompt Choose an organization for this sign-in [1-2] > ",
        "mark prompted",
        "read",
        "wait",
    ]);
    let lab = Lab::new();
    lab.script(&script);
    let rig = Rig::new(lab, Clock::real());
    let tab = id_of(&rig.open(Some(&choice(rig.parts, LABELS[1])))).to_string();
    assert!(rig.lab.wait_mark("prompted", WAIT));
    std::thread::sleep(SETTLE);
    assert!(!at_prompt(&rig.state(&tab).unwrap()));
    assert_eq!(rig.code(&tab, CODE), Err(PASTE_THERE.to_string()));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(rig.lab.input(), "");
}

#[test]
fn a_login_false_tab_takes_no_code() {
    let lab = Lab::new();
    let text = help_of("help-no-auth.txt", "claude auth --help");
    lab.help(&text, &text);
    lab.script(&waiting(&["read", "wait"]));
    let rig = Rig::new(lab, Clock::real());
    let opened = rig.open(None);
    assert!(!login_flag(&opened), "{opened}");
    let tab = id_of(&opened).to_string();
    assert!(rig.lab.wait_mark("prompted", WAIT));
    std::thread::sleep(SETTLE);
    assert_eq!(rig.code(&tab, CODE), Err(PASTE_THERE.to_string()));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(rig.lab.input(), "");
}

fn tab_with(script: &[String]) -> (Rig, String) {
    let lab = Lab::new();
    lab.script(script);
    let rig = Rig::new(lab, Clock::real());
    let tab = id_of(&rig.open(Some(&choice(rig.parts, LABELS[0])))).to_string();
    (rig, tab)
}

#[test]
fn the_tab_state_names_the_printed_address() {
    let (heading, chunks) = recorded_chunks("login-pty.txt").remove(0);
    let mut recorded: Vec<String> = chunks.iter().map(|c| hex_step(c)).collect();
    recorded.extend(steps(&["mark prompted", "wait"]));
    let (rig, tab) = tab_with(&recorded);
    let state = rig.wait_state(&tab, &heading, at_prompt);
    assert_eq!(state["address"], json!(ADDRESS), "{heading}: {state}");
    assert_eq!(state["refused"], json!(false));
    assert_eq!(state["ended"], json!(false));
    assert_eq!(state["code"], Value::Null);

    let linked = format!("{ADDRESS}&fake_tag=linked");
    let painted = format!(
        "Opening browser to sign in…\r\x1b[2KOpening browser to sign in…\r\n\
         If the browser didn't open, visit:\r\n\
         \x1b]8;;{linked}\x07\x1b[36m{linked}\x1b[39m\x1b]8;;\x07\r\n{PROMPT}"
    );
    let (rig, tab) = tab_with(&[hex_step(painted.as_bytes()), "wait".into()]);
    let state = rig.wait_state(&tab, "the linked address", at_prompt);
    assert_eq!(state["address"], json!(linked), "{state}");

    let bad = "http://example.invalid/oauth/authorize?z-FAKE_CHALLENGE_0000";
    let painted = format!(
        "If the browser didn't open, visit:\r\n\x1b[36mhttps://exa\r\x1b[2K{bad}\x1b[39m\r\n{PROMPT}"
    );
    let (rig, tab) = tab_with(&[hex_step(painted.as_bytes()), "wait".into()]);
    let state = rig.wait_state(&tab, "the prompt", at_prompt);
    assert_eq!(
        state["address"],
        Value::Null,
        "a bad address is never named: {state}"
    );

    let (rig, tab) = tab_with(&steps(&["print Opening browser to sign in…", "wait"]));
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(
        rig.state(&tab).unwrap()["address"],
        Value::Null,
        "none printed yet"
    );
}

#[test]
fn the_tab_state_reads_a_refused_code() {
    let mut again = waiting(&["read", "print"]);
    again.push(format!("prompt {PROMPT}"));
    again.push("wait".into());
    let (rig, tab) = tab_at_prompt(&again, Clock::real());
    rig.code(&tab, CODE).unwrap();
    let state = rig.wait_state(&tab, "a new prompt", |s| s["refused"] == json!(true));
    assert_eq!(state["ended"], json!(false));

    let refused = vec![
        "read".to_string(),
        format!("print {REFUSED_LINE}"),
        "wait".into(),
    ];
    let mut script = waiting(&[]);
    script.extend(refused);
    let (rig, tab) = tab_at_prompt(&script, Clock::real());
    rig.code(&tab, CODE).unwrap();
    rig.wait_state(&tab, "the refusal line", |s| s["refused"] == json!(true));

    let (rig, tab) = tab_at_prompt(&waiting(&["read", "exit 1"]), Clock::real());
    rig.code(&tab, CODE).unwrap();
    assert_eq!(rig.exited(&tab), Some(1));
    let state = rig.state(&tab).expect("kept until read after the end");
    assert_eq!(state["ended"], json!(true), "{state}");
    assert_eq!(state["code"], json!(1));
    assert_eq!(
        state["refused"],
        json!(true),
        "an exit 1 after a code: {state}"
    );
}

#[test]
fn the_tab_state_reads_the_end_and_forgets() {
    assert_eq!(ACCOUNT_TAB_KEEP_MS, 60_000);
    let (rig, tab) = tab_at_prompt(&waiting(&["await end", "exit 0"]), Clock::real());
    rig.lab.mark("end");
    assert_eq!(rig.exited(&tab), Some(0));
    let state = rig.state(&tab).expect("the end is read once");
    assert_eq!(state["ended"], json!(true), "{state}");
    assert_eq!(state["code"], json!(0));
    assert_eq!(state["refused"], json!(false));
    assert_eq!(
        rig.state(&tab),
        Err(NOT_A_TAB.to_string()),
        "then forgotten"
    );

    let (rig, tab) = tab_at_prompt(&waiting(&["await end", "exit 3"]), Clock::manual());
    rig.lab.mark("end");
    assert_eq!(rig.exited(&tab), Some(3));
    std::thread::sleep(Duration::from_millis(500));
    rig.parts.clock.set_ms(ACCOUNT_TAB_KEEP_MS + 1_000);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        rig.state(&tab),
        Err(NOT_A_TAB.to_string()),
        "an unread end is forgotten after {ACCOUNT_TAB_KEEP_MS} ms"
    );
}

#[test]
fn an_unknown_pty_is_an_error() {
    let (rig, tab) = tab_at_prompt(&waiting(&["wait"]), Clock::real());
    assert_eq!(rig.state("pty-fake-unknown"), Err(NOT_A_TAB.to_string()));
    let (spec, title, _) = terminal_spec_with(&rig.parts.deps(), Some(&rig.lab.home), None);
    let other = rig.hub.open_command(spec, title, Runs::Agent).unwrap();
    assert_eq!(
        rig.state(&other),
        Err(NOT_A_TAB.to_string()),
        "a pty the core did not open"
    );
    assert!(rig.state(&tab).is_ok());
}

// The tab's echo is off, so the line holds only the prompt; the agent repaints it on a resize.
#[cfg(unix)]
#[test]
fn a_resize_does_not_rearm_the_prompt() {
    let mut script = steps(&["noecho", "print If the browser didn't open, visit:"]);
    script.push(format!("print {ADDRESS}"));
    script.push(format!("prompt {PROMPT}"));
    script.extend(steps(&["mark prompted", "read", "await repaint"]));
    script.push(hex_step(format!("\r\x1b[2K{PROMPT}").as_bytes()));
    script.push("wait".into());
    let (rig, tab) = tab_at_prompt(&script, Clock::real());
    rig.code(&tab, CODE).unwrap();
    wait_input(&rig.lab, "\n");
    rig.hub.resize(&tab, 100, 30).unwrap();
    rig.hub.resize(&tab, 120, 40).unwrap();
    rig.lab.mark("repaint");
    std::thread::sleep(SETTLE);
    let state = rig.state(&tab).unwrap();
    assert!(!at_prompt(&state), "a repaint is no new prompt: {state}");
    assert_eq!(
        rig.code(&tab, "FAKE_CODE_1111#FAKE_STATE_1111"),
        Err(PASTE_THERE.to_string())
    );
    assert_eq!(rig.lab.input().matches('\n').count(), 1);
}

#[test]
fn the_tail_drops_the_code_line() {
    let leak = "https://example.invalid/oauth/authorize?z-FAKE_LEAK_0000#FAKE_STATE_0000";
    let mut script = steps(&["print If the browser didn't open, visit:"]);
    script.push(format!("prompt {PROMPT}"));
    script.extend(steps(&[
        "mark prompted",
        "read",
        "print If the browser didn't open, visit:",
        "echo",
    ]));
    script.push(format!("prompt {PROMPT}"));
    script.push("wait".into());
    let (rig, tab) = tab_at_prompt(&script, Clock::real());
    assert_eq!(rig.state(&tab).unwrap()["address"], Value::Null);
    rig.code(&tab, leak).expect("a code of the right shape");
    let state = rig.wait_state(&tab, "the new prompt", |s| s["refused"] == json!(true));
    assert!(
        !state.to_string().contains("FAKE_LEAK"),
        "the code's line was kept: {state}"
    );
    assert_eq!(state["address"], Value::Null, "{state}");
}

#[test]
fn the_progress_after_a_code_is_no_question() {
    let (rig, tab) = tab_at_prompt(
        &waiting(&["read", "prompt Finishing sign-in… ", "wait"]),
        Clock::real(),
    );
    rig.code(&tab, CODE).unwrap();
    wait_input(&rig.lab, "\n");
    std::thread::sleep(SETTLE);
    let state = rig.state(&tab).unwrap();
    assert!(!at_prompt(&state), "{state}");
    assert_eq!(state["refused"], json!(false), "{state}");
    assert_eq!(state["ended"], json!(false), "{state}");

    let lab = Lab::new();
    lab.script(&waiting(&[
        "read",
        "prompt Finishing sign-in… ",
        "await finish",
        "credentials",
        "exit 0",
    ]));
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    armed_code(&id, CODE).unwrap();
    wait_input(&lab, "\n");
    std::thread::sleep(SETTLE);
    assert!(
        run.nothing_for(Duration::from_millis(300)),
        "no fallback after a code"
    );
    assert!(parts.tabs().is_empty());
    lab.mark("finish");
    let (events, _) = run.finish(WAIT);
    assert_eq!(events.last().map(phase), Some("done"), "{events:?}");
}

// The fake behind a shell that notes each Ctrl+C and keeps the fake running.
#[cfg(unix)]
fn ctrl_c_counter(lab: &Lab) -> &'static Path {
    use std::os::unix::fs::PermissionsExt;
    let wrapper = lab.root.path().join("bin").join("counting-agent");
    let script = format!(
        "#!/bin/sh\ntrap 'printf I >> \"$PEROUN_FAKE_LOGIN_DIR/int.log\"' INT\n\
         \"{}\" \"$@\" &\nchild=$!\n\
         while :; do wait \"$child\"; code=$?; kill -0 \"$child\" 2>/dev/null || exit $code; done\n",
        lab.program.display()
    );
    fs::write(&wrapper, script).unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();
    Box::leak(wrapper.into_boxed_path())
}

#[cfg(unix)]
fn ctrl_cs(lab: &Lab) -> usize {
    fs::read_to_string(lab.ctl.join("int.log"))
        .unwrap_or_default()
        .len()
}

#[cfg(unix)]
fn counted_tab(script: &[String]) -> (Rig, String) {
    counted_tab_on(script, Clock::real())
}

#[cfg(unix)]
fn counted_tab_on(script: &[String], clock: Clock) -> (Rig, String) {
    let lab = Lab::new();
    lab.script(script);
    let mut parts = owner(&lab, clock);
    parts.program = ctrl_c_counter(&lab);
    let rig = Rig::with(lab, parts);
    let tab = id_of(&rig.open(Some(&choice(rig.parts, LABELS[0])))).to_string();
    assert!(rig.lab.wait_mark("prompted", WAIT));
    (rig, tab)
}

#[cfg(unix)]
#[test]
fn signed_in_elsewhere_ends_the_waiting_tab() {
    let (rig, tab) = counted_tab(&waiting(&["wait"]));
    rig.wait_state(&tab, "the prompt", at_prompt);
    let state = rig.during(&tab).unwrap();
    assert!(at_prompt(&state), "{state}");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(ctrl_cs(&rig.lab), 0, "signed out: nothing written");

    rig.lab.sign_in(&rig.lab.owner_config());
    let until = Instant::now() + WAIT;
    while ctrl_cs(&rig.lab) == 0 && Instant::now() < until {
        rig.during(&tab).unwrap();
        std::thread::sleep(Duration::from_millis(700));
    }
    assert_eq!(
        ctrl_cs(&rig.lab),
        1,
        "Ctrl+C written once the status says signed in"
    );
    for _ in 0..3 {
        let _ = rig.during(&tab);
        std::thread::sleep(Duration::from_millis(700));
    }
    assert_eq!(ctrl_cs(&rig.lab), 1, "and only once");

    let mut off = waiting(&["print", "prompt Finishing sign-in… "]);
    off.retain(|s| s != "mark prompted");
    off.extend(steps(&["mark prompted", "wait"]));
    let (rig, tab) = counted_tab(&off);
    rig.lab.sign_in(&rig.lab.owner_config());
    std::thread::sleep(SETTLE);
    for _ in 0..3 {
        let _ = rig.during(&tab);
        std::thread::sleep(Duration::from_millis(700));
    }
    assert_eq!(ctrl_cs(&rig.lab), 0, "never off the prompt");
}

#[test]
fn signed_in_elsewhere_ends_the_waiting_run() {
    let lab = Lab::new();
    lab.script(&waiting(&["wait"]));
    let (_store, folder, parts) = account_parts(&lab, Clock::manual());
    let (run, id) = start(&lab, parts, LABELS[0]);
    let login = logins(&lab).pop().unwrap();
    let sleeper = lab.sleeper_pid();
    lab.sign_in(&folder);
    poll_at(&lab, parts, ACCOUNT_STATUS_POLL_MS);
    parts
        .clock
        .set_ms(ACCOUNT_STATUS_POLL_MS + ACCOUNT_DONE_DRAIN_MS + 200);
    let (events, result) = run.finish(WAIT);
    assert_eq!(result.as_deref(), Ok(id.as_str()));
    assert_eq!(events.last().map(phase), Some("done"), "{events:?}");
    assert_stopped(&lab, &login, sleeper);
}

#[test]
fn a_second_sign_in_gets_the_waiting_one() {
    let lab = Lab::new();
    lab.script(&waiting(&["wait"]));
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    let label = choice(parts, LABELS[0]);
    let second = on_thread(move || quiet(parts, &label));
    let (result, events) = second
        .recv_timeout(GONE)
        .expect("the second answers at once");
    assert_eq!(
        result.as_deref(),
        Ok(id.as_str()),
        "the waiting run's loginId"
    );
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(logins(&lab).len(), 1, "one sign-in per connection");
    cancel(&run, &id);
}

#[test]
fn a_second_terminal_sign_in_gets_the_live_tab() {
    let lab = Lab::new();
    lab.script(&waiting(&["wait"]));
    let rig = Rig::new(lab, Clock::real());
    let (run, id) = start(&rig.lab, rig.parts, LABELS[0]);
    let hidden = logins(&rig.lab).pop().unwrap();
    let sub = choice(rig.parts, LABELS[0]);
    let first = rig.open(Some(&sub));
    let (events, _) = run.finish(WAIT);
    assert_eq!(
        events.last().map(phase),
        Some("failed"),
        "the waiting run is cancelled first"
    );
    assert!(
        gone_within(hidden.pid, GONE),
        "the hidden login was stopped"
    );
    let _ = id;

    let again = sign_in_terminal_with(
        &rig.parts.deps(),
        rig.hub,
        rig.tabs,
        Some(&rig.lab.home),
        Some(&sub),
    )
    .expect("the live tab");
    let again = serde_json::to_value(again).unwrap();
    assert_eq!(
        again["ptyId"], first["ptyId"],
        "the live tab, not a new one"
    );
    assert_eq!(again["title"], first["title"]);
    assert!(login_flag(&again));
    assert_eq!(rig.hub.list().len(), 1, "one tab");
}

#[test]
fn a_could_not_log_in_line_fails_the_run() {
    let lab = Lab::new();
    let mut script = waiting(&["await handback"]);
    script.push(format!("print {COULD_NOT}"));
    script.push("wait".into());
    lab.script(&script);
    let parts = owner(&lab, Clock::real());
    let (run, _) = start(&lab, parts, LABELS[0]);
    let login = logins(&lab).pop().unwrap();
    let sleeper = lab.sleeper_pid();
    lab.mark("handback");
    let (events, _) = run.finish(WAIT);
    let end = events.last().expect("an outcome");
    assert_eq!(phase(end), "failed", "{events:?}");
    assert_eq!(field(end, "message"), Some(COULD_NOT));
    assert!(
        events
            .iter()
            .all(|e| !["done", "codeRefused", "fallback"].contains(&phase(e)))
    );
    assert_stopped(&lab, &login, sleeper);

    let mut script = waiting(&["await handback"]);
    script.push(format!("print {COULD_NOT}"));
    script.push("wait".into());
    let (rig, tab) = tab_at_prompt(&script, Clock::real());
    rig.lab.mark("handback");
    let until = Instant::now() + WAIT;
    let state = loop {
        let state = rig.state(&tab).expect("a sign-in tab");
        if state["ended"] == json!(true) || Instant::now() >= until {
            break state;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(
        state["ended"],
        json!(true),
        "the line ends a tab's sign-in: {state}"
    );
    assert_eq!(state["refused"], json!(false), "no code was given: {state}");
}

#[test]
fn an_unlisted_version_reads_its_status() {
    let lab = Lab::new();
    lab.version_hang();
    lab.status_answer(&signed_out_answer(), 1);
    let parts = owner(&lab, Clock::real());
    let status = on_thread(move || status_json(&status_with(&parts.deps())));
    let status = status
        .recv_timeout(GONE)
        .expect("a --version that never answers changes nothing");
    assert_eq!(status["state"], "signedOut");
    let listed = on_thread(move || labels(parts));
    assert_eq!(listed.recv_timeout(GONE).expect("the choices"), LABELS);
    lab.status_default();
    signs_in(&lab, parts, LABELS[0]);
}

#[test]
fn the_status_during_a_sign_in_always_runs() {
    let lab = Lab::new();
    let (_store, folder, parts) = account_parts(&lab, Clock::real());
    assert!(empty(&folder));
    let status = status_json(&status_during_with(&parts.deps()));
    assert_eq!(status["state"], "signedOut", "{status}");
    let runs = lab.runs_of(STATUS);
    assert_eq!(
        runs.len(),
        1,
        "during a sign-in the status runs in an empty folder"
    );
    let seen = runs[0].env.get("CLAUDE_CONFIG_DIR").unwrap();
    assert!(same(Path::new(seen), &folder), "{seen}");
    let status = status_json(&status_with(&parts.deps()));
    assert_eq!(status["state"], "signedOut");
    assert_eq!(
        lab.runs_of(STATUS).len(),
        1,
        "the row's ask runs nothing there"
    );
}

#[test]
fn a_fresh_account_connection_runs_nothing() {
    let lab = Lab::new();
    let (_store, folder, parts) = account_parts(&lab, Clock::real());
    assert!(empty(&folder));
    let status = status_json(&status_with(&parts.deps()));
    assert_eq!(status["state"], "signedOut", "{status}");
    assert!(
        lab.runs().is_empty(),
        "an empty folder starts nothing: {:?}",
        lab.runs()
    );

    fs::remove_dir_all(&folder).unwrap();
    let status = status_json(&status_with(&parts.deps()));
    assert_eq!(status["state"], "signedOut", "{status}");
    assert!(lab.runs().is_empty(), "a missing folder starts nothing");

    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(".claude.json"), "{\"fake\":true}").unwrap();
    status_with(&parts.deps());
    assert_eq!(
        lab.runs_of(STATUS).len(),
        1,
        "a folder with a file asks the status"
    );
}

#[test]
fn a_terminal_without_a_login_runs_the_agent() {
    let lab = Lab::new();
    let text = help_of("help-no-auth.txt", "claude auth --help");
    lab.help(&text, &text);
    let parts = owner(&lab, Clock::real());
    let (spec, title, login) = terminal_spec_with(&parts.deps(), Some(&lab.home), None);
    assert!(!login);
    assert!(same(&spec.program, &lab.program), "{:?}", spec.program);
    assert!(spec.args.is_empty(), "the agent itself: {:?}", spec.args);
    assert!(same(&spec.cwd, &lab.home), "{:?}", spec.cwd);
    assert!(
        title.starts_with("Sign in: ") && title.contains("claude"),
        "{title}"
    );

    let lab = Lab::new();
    let parts = owner(&lab, Clock::real());
    let sso = choice(parts, LABELS[1]);
    let (spec, title, login) = terminal_spec_with(&parts.deps(), Some(&lab.home), Some(&sso));
    assert!(login);
    assert_eq!(spec.args, ["auth", "login", "--sso"]);
    assert!(title.starts_with("Sign in: "), "{title}");
}

#[test]
fn the_terminal_route_says_the_agent_did_not_answer() {
    let lab = Lab::new();
    lab.help_sleep(Some(120_000));
    let rig = Rig::new(lab, Clock::manual());
    let (parts, hub, tabs, home) = (rig.parts, rig.hub, rig.tabs, rig.lab.home.clone());
    let answer = on_thread(move || {
        sign_in_terminal_with(&parts.deps(), hub, tabs, Some(&home), None).map(|_| ())
    });
    assert_eq!(past_the_help(&answer, parts), Err(NO_ANSWER.to_string()));
    assert!(rig.hub.list().is_empty(), "no tab opens");
}

#[test]
fn no_browser_rides_on_the_url_event() {
    let mut said = steps(&[
        "print Opening browser to sign in…",
        "print Could not open a browser. Open this address yourself:",
    ]);
    said.push(format!("print {ADDRESS}"));
    said.push("print The browser didn't open.".into());
    said.extend(steps(&["sleeper"]));
    said.push(format!("prompt {PROMPT}"));
    said.extend(steps(&["mark prompted", "wait"]));
    for script in [waiting(&["wait"]), said] {
        let lab = Lab::new();
        lab.script(&script);
        let parts = owner(&lab, Clock::real());
        let run = spawn_sign_in(parts, &choice(parts, LABELS[0]));
        let first = run.next_event(WAIT).expect("the address is shown");
        assert_eq!(phase(&first), "url");
        assert!(
            first.get("noBrowser").is_none_or(|v| v == &json!(false)),
            "no ruled words, never sent: {first}"
        );
        assert!(lab.wait_mark("prompted", WAIT));
        let id = field(&first, "loginId").unwrap().to_string();
        cancel(&run, &id);
    }
}

#[test]
fn the_opener_is_never_called() {
    let lab = Lab::new();
    let parts = owner(&lab, Clock::real());
    signs_in(&lab, parts, LABELS[0]);
    assert!(parts.opened().is_empty(), "{:?}", parts.opened());

    let lab = Lab::new();
    let mut script = steps(&["print Opening browser to sign in…"]);
    script.push(format!("browser {ADDRESS}"));
    script.push("print Could not open a browser.".into());
    script.push("print If the browser didn't open, visit:".into());
    script.push(format!("print {ADDRESS}"));
    script.push(format!("prompt {PROMPT}"));
    script.extend(steps(&["sleep 300", "credentials", "exit 0"]));
    lab.script(&script);
    let parts = owner(&lab, Clock::real());
    let (events, _) = spawn_sign_in(parts, &choice(parts, LABELS[0])).finish(WAIT * 2);
    assert_eq!(events.last().map(phase), Some("done"), "{events:?}");
    assert!(
        parts.opened().is_empty(),
        "Peroun opened {:?}",
        parts.opened()
    );
}

#[cfg(unix)]
#[test]
fn a_cancelled_run_still_ending_is_named() {
    let lab = Lab::new();
    let mut script = steps(&["escaper"]);
    script.extend(waiting(&["wait"]));
    lab.script(&script);
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    let Some(escaper) = lab.escaper_pid() else {
        eprintln!("no perl here: the output holder could not start");
        cancel(&run, &id);
        return;
    };
    sign_in_cancel(&id);
    let label = choice(parts, LABELS[0]);
    let asked = on_thread(move || quiet(parts, &label));
    let (result, _) = asked.recv_timeout(GONE).expect("an answer within its wait");
    assert_eq!(
        result,
        Err(STILL_ENDING.to_string()),
        "its output is still open"
    );
    let _ = std::process::Command::new("kill")
        .args(["-9", &escaper.to_string()])
        .status();
    let _ = run.finish(WAIT);
    fs::remove_file(lab.ctl.join("prompted")).unwrap();
    let script: Vec<String> = waiting(&["wait"]);
    lab.script(&script);
    let (again, second) = start(&lab, parts, LABELS[0]);
    assert_ne!(second, id);
    cancel(&again, &second);
}

fn wait_holds(rig: &Rig, tab: &str, needle: &str) -> bool {
    let until = Instant::now() + WAIT;
    while !rig.tabs.holds(tab, needle) {
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

// The pty's own echo of the written line is the only copy: the script never prints the code.
#[test]
fn a_tab_code_echo_never_reaches_the_buffer() {
    let mut script = steps(&["print If the browser didn't open, visit:"]);
    script.push(format!("print {ADDRESS}"));
    script.push(format!("prompt {PROMPT}"));
    script.extend(steps(&["mark prompted", "read", "print after the echo"]));
    script.push(format!("prompt {PROMPT}"));
    script.extend(steps(&["mark again", "wait"]));
    let (rig, tab) = tab_at_prompt(&script, Clock::real());
    assert!(!rig.tabs.holds(&tab, "FAKE_CODE"));
    rig.code(&tab, CODE).expect("at its prompt");
    assert!(rig.lab.wait_mark("again", WAIT), "the fake read the code");
    assert!(
        wait_holds(&rig, &tab, "after the echo"),
        "the line after the echo is held before the next read"
    );
    assert!(
        !rig.tabs.holds(&tab, "FAKE_CODE"),
        "the echo never entered the buffer"
    );
    let until = Instant::now() + WAIT;
    loop {
        let state = rig.state(&tab).expect("a sign-in tab");
        assert!(!rig.tabs.holds(&tab, "FAKE_CODE"), "after a read: {state}");
        assert!(!state.to_string().contains("FAKE_CODE"), "{state}");
        if state["refused"] == json!(true) {
            break;
        }
        assert!(Instant::now() < until, "the new prompt: {state}");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(rig.lab.input().trim_end(), CODE);
}

#[test]
fn an_exited_tab_refuses_the_code_and_keeps_the_next_line() {
    let (rig, tab) = tab_at_prompt(
        &waiting(&["await end", "print FAKE_LATER_LINE_0000", "exit 0"]),
        Clock::real(),
    );
    rig.lab.mark("end");
    assert_eq!(rig.exited(&tab), Some(0));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(
        rig.code(&tab, CODE),
        Err(PASTE_THERE.to_string()),
        "a tab whose pty has exited"
    );
    assert_eq!(rig.lab.input(), "");
    assert!(
        wait_holds(&rig, &tab, "FAKE_LATER_LINE"),
        "the line after the refused write is kept"
    );
    assert!(!rig.tabs.holds(&tab, "FAKE_CODE"));
    let state = rig.state(&tab).expect("the end is read once");
    assert_eq!(state["ended"], json!(true), "{state}");
    assert_eq!(state["code"], json!(0));
}

#[test]
fn an_ended_tab_closed_unread_is_swept() {
    let (rig, gone) = tab_at_prompt(
        &waiting(&["await end", "print FAKE_FINAL_LINE_0000", "exit 0"]),
        Clock::manual(),
    );
    rig.lab.mark("end");
    assert_eq!(rig.exited(&gone), Some(0));
    assert!(
        wait_holds(&rig, &gone, "FAKE_FINAL_LINE"),
        "an end nobody read is kept"
    );

    rig.lab.script(&waiting(&["wait"]));
    let other = id_of(&rig.open(Some(&choice(rig.parts, LABELS[0])))).to_string();
    assert_ne!(other, gone, "an ended tab is no live tab");
    rig.wait_state(&other, "the other prompt", at_prompt);

    rig.parts.clock.set_ms(ACCOUNT_TAB_KEEP_MS + 1);
    rig.state(&other).expect("the live tab stays");
    assert!(
        !rig.tabs.holds(&gone, "FAKE_FINAL_LINE"),
        "swept by a call for another tab"
    );
    assert_eq!(rig.state(&gone), Err(NOT_A_TAB.to_string()));
}

#[cfg(unix)]
fn wait_ctrl_cs(lab: &Lab, n: usize) -> usize {
    let until = Instant::now() + WAIT;
    while ctrl_cs(lab) < n && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
    ctrl_cs(lab)
}

#[cfg(unix)]
fn during_at(rig: &Rig, tab: &str, ms: u64) -> Value {
    rig.parts.clock.set_ms(ms);
    rig.during(tab).expect("a sign-in tab")
}

#[cfg(unix)]
#[test]
fn the_tab_ctrl_c_waits_for_the_drain() {
    let (rig, tab) = counted_tab_on(&waiting(&["wait"]), Clock::manual());
    rig.wait_state(&tab, "the prompt", at_prompt);
    let t = 3_000;
    rig.lab.sign_in(&rig.lab.owner_config());
    let before = started(&rig.lab, STATUS);
    let state = during_at(&rig, &tab, t);
    assert!(at_prompt(&state), "{state}");
    assert_eq!(
        started(&rig.lab, STATUS),
        before + 1,
        "the signed-in answer"
    );
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(ctrl_cs(&rig.lab), 0, "at the answer");

    during_at(&rig, &tab, t + ACCOUNT_DONE_DRAIN_MS - 1);
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(ctrl_cs(&rig.lab), 0, "before the drain");

    during_at(&rig, &tab, t + ACCOUNT_DONE_DRAIN_MS);
    assert_eq!(wait_ctrl_cs(&rig.lab, 1), 1, "once the drain has passed");
    for ms in [2_500, 5_000, 10_000] {
        let _ = during_at(&rig, &tab, t + ms);
        std::thread::sleep(Duration::from_millis(700));
    }
    assert_eq!(ctrl_cs(&rig.lab), 1, "and only once");
    assert_eq!(started(&rig.lab, STATUS), before + 1, "the status ran once");
}

#[cfg(unix)]
#[test]
fn the_tab_ctrl_c_needs_the_same_prompt() {
    let mut script = waiting(&["await again", "print"]);
    script.push(format!("prompt {PROMPT}"));
    script.extend(steps(&["mark reprompted", "wait"]));
    let (rig, tab) = counted_tab_on(&script, Clock::manual());
    rig.wait_state(&tab, "the prompt", at_prompt);
    let t = 3_000;
    rig.lab.sign_in(&rig.lab.owner_config());
    let before = started(&rig.lab, STATUS);
    during_at(&rig, &tab, t);
    assert_eq!(started(&rig.lab, STATUS), before + 1);

    rig.lab.mark("again");
    assert!(rig.lab.wait_mark("reprompted", WAIT));
    std::thread::sleep(Duration::from_secs(1));
    rig.wait_state(&tab, "the prompt again", at_prompt);
    let state = during_at(&rig, &tab, t + ACCOUNT_DONE_DRAIN_MS);
    assert!(at_prompt(&state), "{state}");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(ctrl_cs(&rig.lab), 0, "a new prompt: nothing written");
    assert_eq!(
        started(&rig.lab, STATUS),
        before + 2,
        "the status is asked again"
    );

    let answer = t + ACCOUNT_DONE_DRAIN_MS;
    during_at(&rig, &tab, answer + ACCOUNT_DONE_DRAIN_MS - 1);
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(ctrl_cs(&rig.lab), 0, "before the new drain");
    during_at(&rig, &tab, answer + ACCOUNT_DONE_DRAIN_MS);
    assert_eq!(wait_ctrl_cs(&rig.lab, 1), 1, "the drain after that answer");
    assert_eq!(started(&rig.lab, STATUS), before + 2);
}

#[test]
fn two_terminal_sign_ins_at_once_open_one_tab() {
    let lab = Lab::new();
    lab.script(&waiting(&["wait"]));
    let rig = Rig::new(lab, Clock::real());
    let sub = choice(rig.parts, LABELS[0]);
    let gate = Barrier::new(2);
    let (gate, rig, sub) = (&gate, &rig, &sub);
    let ids: Vec<String> = std::thread::scope(|s| {
        let calls: Vec<_> = (0..2)
            .map(|_| {
                s.spawn(move || {
                    gate.wait();
                    let opened = sign_in_terminal_with(
                        &rig.parts.deps(),
                        rig.hub,
                        rig.tabs,
                        Some(&rig.lab.home),
                        Some(sub),
                    )
                    .expect("the sign-in tab opens");
                    let opened = serde_json::to_value(opened).unwrap();
                    id_of(&opened).to_string()
                })
            })
            .collect();
        calls.into_iter().map(|c| c.join().unwrap()).collect()
    });
    assert_eq!(ids[0], ids[1], "both callers get the one tab");
    assert_eq!(rig.hub.list().len(), 1, "one tab");
    assert!(rig.lab.wait_mark("prompted", WAIT));
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(logins(&rig.lab).len(), 1, "one login run");
}

// Each status run starts after the one before it ended.
fn one_status_at_a_time(lab: &Lab) {
    let runs = lab.runs_of(STATUS);
    for pair in runs.windows(2) {
        let end = pair[0].end.expect("each status run ended");
        assert!(pair[1].at > end, "two status runs at once: {runs:?}");
    }
}

// A run at its prompt whose poll status, slowed by `sleep` ms, has started at 5,000 ms.
fn polling(
    lab: &Lab,
    script: &[String],
    sleep: u64,
    signed_in: bool,
) -> (SignInRun, String, Parts) {
    lab.script(script);
    let parts = owner(lab, Clock::manual());
    let (run, id) = start(lab, parts, LABELS[0]);
    if signed_in {
        lab.sign_in(&lab.owner_config());
    }
    lab.status_sleep(sleep);
    let before = started(lab, STATUS);
    parts.clock.set_ms(ACCOUNT_STATUS_POLL_MS);
    wait_started(lab, STATUS, before + 1);
    (run, id, parts)
}

#[test]
fn an_exit_during_a_status_runs_no_second_status() {
    let lab = Lab::new();
    let script = waiting(&["await go", "credentials", "exit 0"]);
    let (run, id, _) = polling(&lab, &script, 1_000, false);
    lab.mark("go");
    let (events, result) = run.finish(WAIT);
    assert_eq!(result.as_deref(), Ok(id.as_str()));
    assert_eq!(events.last().map(phase), Some("done"), "{events:?}");
    one_status_at_a_time(&lab);
}

#[test]
fn a_signed_out_answer_read_before_the_login_wrote_asks_once_more() {
    let lab = Lab::new();
    lab.status_reads_first();
    let script = waiting(&["await go", "credentials", "exit 0"]);
    let (run, id, _) = polling(&lab, &script, 3_000, false);
    std::thread::sleep(Duration::from_millis(1_000));
    let before = started(&lab, STATUS);
    lab.mark("go");
    let (events, result) = run.finish(WAIT);
    assert_eq!(result.as_deref(), Ok(id.as_str()));
    assert_eq!(events.last().map(phase), Some("done"), "{events:?}");
    assert_eq!(
        started(&lab, STATUS),
        before + 1,
        "one status after the stale one"
    );
    one_status_at_a_time(&lab);
}

#[test]
fn a_cancel_while_waiting_for_the_status_is_cancelled() {
    let lab = Lab::new();
    let (run, id, _) = polling(&lab, &waiting(&["await go", "exit 0"]), 120_000, false);
    std::thread::sleep(Duration::from_millis(300));
    let status = lab.runs_of(STATUS).pop().unwrap();
    assert!(status.end.is_none() && alive(status.pid), "the status runs");
    let login = logins(&lab).pop().unwrap();
    lab.mark("go");
    assert!(gone_within(login.pid, GONE), "the login exited");
    std::thread::sleep(Duration::from_millis(500));
    assert!(run.nothing_for(Duration::from_millis(500)), "it waits");

    sign_in_cancel(&id);
    let (events, result) = run.finish(WAIT);
    assert_eq!(result.as_deref(), Ok(id.as_str()));
    let end = events.last().expect("an outcome");
    assert_eq!(phase(end), "failed", "{events:?}");
    assert_eq!(field(end, "message"), Some("Cancelled"));
    let wait = Duration::from_millis(ACCOUNT_CANCEL_MS + 2_000);
    assert!(gone_within(status.pid, wait), "the status run was stopped");
    assert_eq!(lab.runs_of(STATUS).last().unwrap().pid, status.pid);
    assert!(
        lab.runs_of(STATUS)
            .iter()
            .rev()
            .skip(1)
            .all(|r| r.end.is_some())
    );
}

// The poll status starts at 5,000 ms and answers at 6,500 ms by the run's clock.
fn answered_at_6_500(lab: &Lab, script: &[String], signed_in: bool) -> (SignInRun, String, Parts) {
    let (run, id, parts) = polling(lab, script, 1_000, signed_in);
    let done = ended(lab, STATUS);
    parts.clock.set_ms(6_500);
    wait_ended(lab, STATUS, done + 1);
    std::thread::sleep(Duration::from_millis(500));
    (run, id, parts)
}

#[test]
fn the_drain_counts_from_the_answer() {
    let lab = Lab::new();
    let (run, id, parts) = answered_at_6_500(&lab, &waiting(&["wait"]), true);
    let login = logins(&lab).pop().unwrap();
    let sleeper = lab.sleeper_pid();
    parts.clock.set_ms(6_500 + ACCOUNT_DONE_DRAIN_MS - 100);
    std::thread::sleep(Duration::from_millis(700));
    assert!(
        alive(login.pid),
        "the drain counts from the answer at 6,500 ms"
    );
    parts.clock.set_ms(6_500 + ACCOUNT_DONE_DRAIN_MS + 100);
    let (events, result) = run.finish(WAIT);
    assert_eq!(result.as_deref(), Ok(id.as_str()));
    assert_eq!(phases(&events), ["done"], "{events:?}");
    assert_stopped(&lab, &login, sleeper);
}

#[test]
fn the_first_poll_comes_after_the_pre_run_answer() {
    let lab = Lab::new();
    lab.script(&waiting(&["wait"]));
    lab.status_sleep(3_000);
    let parts = owner(&lab, Clock::manual());
    let run = spawn_sign_in(parts, &choice(parts, LABELS[0]));
    wait_started(&lab, STATUS, 1);
    parts.clock.set_ms(2_000);
    let id = url_id(&run);
    assert!(lab.wait_mark("prompted", WAIT), "the fake never prompted");
    let _ = fs::remove_file(lab.ctl.join("status.sleep"));
    let n = started(&lab, STATUS);
    parts.clock.set_ms(2_000 + ACCOUNT_STATUS_POLL_MS - 100);
    assert!(run.nothing_for(Duration::from_millis(1_500)));
    assert_eq!(
        started(&lab, STATUS),
        n,
        "no poll before {ACCOUNT_STATUS_POLL_MS} ms after the pre-run answer"
    );
    parts.clock.set_ms(2_000 + ACCOUNT_STATUS_POLL_MS + 100);
    wait_started(&lab, STATUS, n + 1);
    cancel(&run, &id);
}

#[test]
fn the_next_status_comes_after_the_answer() {
    let lab = Lab::new();
    let (run, id, parts) = answered_at_6_500(&lab, &waiting(&["wait"]), false);
    let _ = fs::remove_file(lab.ctl.join("status.sleep"));
    let n = started(&lab, STATUS);
    parts.clock.set_ms(6_500 + ACCOUNT_STATUS_POLL_MS - 100);
    assert!(run.nothing_for(Duration::from_millis(1_500)));
    assert_eq!(
        started(&lab, STATUS),
        n,
        "no status before {ACCOUNT_STATUS_POLL_MS} ms after the answer"
    );
    parts.clock.set_ms(6_500 + ACCOUNT_STATUS_POLL_MS + 100);
    wait_started(&lab, STATUS, n + 1);
    cancel(&run, &id);
}

// The longest address the sign-in shows, as `a_bad_address_falls_back` pins it.
const ADDRESS_MAX: usize = 2_048;

fn kept(id: &str) -> Option<String> {
    account_sign_in_url(id.to_string())
}

// The kept address once the url event is out; a store right after the event is allowed for.
fn kept_soon(id: &str) -> Option<String> {
    let until = Instant::now() + SETTLE;
    loop {
        let answer = kept(id);
        if answer.is_some() || Instant::now() >= until {
            return answer;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_joined_run_gets_the_url() {
    let lab = Lab::new();
    lab.script(&waiting(&["wait"]));
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    assert_eq!(kept_soon(&id).as_deref(), Some(ADDRESS));

    let asked = id.clone();
    let second = on_thread(move || kept(&asked))
        .recv_timeout(WAIT)
        .expect("a second caller is answered");
    assert_eq!(
        second.as_deref(),
        Some(ADDRESS),
        "a second caller gets the same"
    );
    assert_eq!(
        kept(&id).as_deref(),
        Some(ADDRESS),
        "asking does not take it"
    );
    cancel(&run, &id);
}

#[test]
fn the_url_is_gone_after_the_run() {
    let lab = Lab::new();
    lab.script(&waiting(&[
        "await go",
        "credentials",
        "print Login successful.",
        "exit 0",
    ]));
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    assert_eq!(kept_soon(&id).as_deref(), Some(ADDRESS));
    lab.mark("go");
    let (events, _) = run.finish(WAIT * 2);
    assert_eq!(events.last().map(phase), Some("done"), "{events:?}");
    assert_eq!(kept(&id), None, "a run that signed in keeps nothing");

    let lab = Lab::new();
    lab.script(&waiting(&["await go", "exit 0"]));
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    assert_eq!(kept_soon(&id).as_deref(), Some(ADDRESS));
    lab.mark("go");
    let (events, _) = run.finish(WAIT * 2);
    assert_eq!(events.last().map(phase), Some("failed"), "{events:?}");
    assert_eq!(kept(&id), None, "a run that failed keeps nothing");
}

#[test]
fn the_url_is_gone_after_a_cancel() {
    let lab = Lab::new();
    lab.script(&waiting(&["wait"]));
    let parts = owner(&lab, Clock::real());
    let (run, id) = start(&lab, parts, LABELS[0]);
    assert_eq!(kept_soon(&id).as_deref(), Some(ADDRESS));
    sign_in_cancel(&id);
    assert_eq!(kept(&id), None, "gone once the cancel answers");
    let _ = run.finish(WAIT);
    assert_eq!(kept(&id), None);
}

fn printing(url: &str) -> Vec<String> {
    let mut all = steps(&[
        "print Opening browser to sign in…",
        "print If the browser didn't open, visit:",
    ]);
    all.push(format!("print {url}"));
    all.extend(steps(&["sleeper", &format!("prompt {PROMPT}"), "wait"]));
    all
}

#[test]
fn a_bad_url_is_not_kept() {
    let head = ADDRESS.replacen("https://", "http://", 1);
    let long = format!("{ADDRESS}{}", "a".repeat(ADDRESS_MAX + 1 - ADDRESS.len()));
    let marked = ADDRESS.replacen("FAKE_", "FAKE_\u{202e}", 1);
    assert_eq!(long.chars().count(), ADDRESS_MAX + 1);
    let runs: Vec<(Lab, String, SignInRun)> = [head, long, marked]
        .into_iter()
        .map(|url| {
            let lab = Lab::new();
            lab.script(&printing(&url));
            let parts = owner(&lab, Clock::real());
            let run = spawn_sign_in(parts, &choice(parts, LABELS[0]));
            (lab, url, run)
        })
        .collect();

    for (_lab, url, run) in &runs {
        let shown = url.escape_debug().to_string();
        let mut events = Vec::new();
        while let Some(event) = run.next_event(FALLBACK_WAIT) {
            if let Some(id) = field(&event, "loginId") {
                assert_eq!(
                    kept(id),
                    None,
                    "{shown}: nothing kept while it runs: {event}"
                );
            }
            let end = matches!(phase(&event), "fallback" | "failed" | "done");
            events.push(event);
            if end {
                break;
            }
        }
        let (rest, result) = run.finish(FALLBACK_WAIT);
        events.extend(rest);
        let id = result.unwrap_or_else(|e| panic!("{shown}: the run started: {e}"));
        assert!(
            events.iter().all(|e| phase(e) != "url"),
            "{shown}: never shown: {events:?}"
        );
        assert_eq!(kept(&id), None, "{shown}: never kept");
    }
}

#[test]
fn an_unknown_run_answers_none() {
    assert_eq!(kept("login-fake-unknown"), None);
    assert_eq!(kept(""), None);
}
