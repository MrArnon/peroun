#[path = "helpers/account_harness.rs"]
mod harness;
#[path = "helpers/agent_account_lab.rs"]
mod lab;

use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use lab::*;
use peroun_lib::PtyHub;
use peroun_lib::agents::account::{
    SignInTabs, account_sign_in_code, agent_delete_with, agent_sign_in_terminal_with,
    agent_sign_out_with, sign_in_terminal_with, tab_code_with, tab_state_with,
};
use peroun_lib::agents::agent_account::{companion, sign_in_tab_spec, status_with};
use serde_json::Value;

const CODEX: &str = "conn-fake-codex";
const OTHER: &str = "conn-fake-codex-2";
const KIMI: &str = "conn-fake-kimi";
const SIGN_IN: [&str; 2] = ["login", "--device-auth"];
const CODE: &str = "FAKE_CODE_0000#FAKE_STATE_0000";
const DEVICE: &str = "https://auth.example.invalid/codex/device";
const CODEX_LINES: &str = "Welcome to the fake sign-in\r\n\r\n\
    Follow these steps to sign in:\r\n\r\n\
    1. Open this link in your browser\r\n   https://auth.example.invalid/codex/device\r\n\r\n\
    2. Enter this one-time code (expires in 15 minutes)\r\n   FAKE-2222\r\n\r\n\
    Need help? See https://help.example.invalid/codex/sign-in.\r\n";

// The core's sign-in tabs on a hub of their own.
struct Tabs {
    hub: PtyHub,
    tabs: SignInTabs,
}

impl Tabs {
    fn new() -> Tabs {
        Tabs {
            hub: PtyHub::default(),
            tabs: SignInTabs::with_clock(Box::new(Instant::now)),
        }
    }

    fn open(&self, lab: &Lab, agent: &str, id: &str) -> Result<String, String> {
        let deps = lab.deps(agent, id, true);
        agent_sign_in_terminal_with(&deps, &self.hub, &self.tabs, id).map(|opened| {
            let opened = serde_json::to_value(opened).unwrap();
            assert_eq!(opened["login"], Value::Bool(false), "{opened}");
            let pty = opened["ptyId"].as_str().expect("a pty id").to_string();
            self.hub.resize(&pty, 120, 40).unwrap();
            pty
        })
    }

    fn state(&self, pty: &str) -> Result<Value, String> {
        tab_state_with(&self.hub, &self.tabs, pty).map(|s| serde_json::to_value(s).unwrap())
    }

    fn address(&self, pty: &str) -> Value {
        let until = Instant::now() + WAIT;
        loop {
            let state = self.state(pty).expect("an agent sign-in tab");
            if !state["address"].is_null() {
                return state["address"].clone();
            }
            assert!(Instant::now() < until, "no address: {state}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn exited(&self, pty: &str) -> bool {
        let info = self.hub.list().into_iter().find(|i| i.id == pty);
        info.is_none_or(|i| i.exited.is_some())
    }

    fn wait_exited(&self, pty: &str) {
        let until = Instant::now() + WAIT;
        while !self.exited(pty) {
            assert!(Instant::now() < until, "the tab's program never ended");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Tabs {
    fn drop(&mut self) {
        for info in self.hub.list() {
            self.hub.close(&info.id);
        }
    }
}

// A saved codex-acp connection whose sign-in prints `lines`, then waits for its input.
fn codex_lab(lines: &str) -> Option<Lab> {
    let lab = Lab::new();
    if refused_here(&lab, "codex-acp") {
        return None;
    }
    lab.save(CODEX, "codex-acp").unwrap();
    lab.answer("codex", &["login", "status"], CODEX_SIGNED_OUT, 1);
    lab.waits("codex", &SIGN_IN, lines);
    Some(lab)
}

fn sign_in_runs(lab: &Lab) -> Vec<Run> {
    lab.runs_of("codex", &SIGN_IN)
}

#[test]
fn no_choices_and_no_hidden_run() {
    let Some(lab) = codex_lab(CODEX_LINES) else {
        return;
    };
    let tabs = Tabs::new();
    let pty = tabs.open(&lab, "codex-acp", CODEX).expect("the tab opens");
    let run = lab.wait_run("codex", &SIGN_IN);
    assert!(run.tty, "the sign-in runs in the tab's terminal");
    assert_eq!(sign_in_runs(&lab).len(), 1, "{:?}", lab.runs());
    assert!(
        lab.runs()
            .iter()
            .all(|r| r.args == ["login", "status"] || (r.args == SIGN_IN && r.tty)),
        "nothing else runs, and no sign-in runs hidden: {:?}",
        lab.runs()
    );
    assert!(tabs.hub.list().iter().any(|i| i.id == pty));
    assert_eq!(
        sign_in_tab_spec(&lab.deps("codex-acp", CODEX, true)).args,
        SIGN_IN
    );

    let account = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/agents/account.rs");
    let source = fs::read_to_string(&account).unwrap();
    assert!(
        source.contains(IN_A_TERMINAL),
        "account_sign_in refuses the kind with {IN_A_TERMINAL:?}"
    );
}

#[test]
fn the_tab_runs_the_companion_with_sign_in() {
    let Some(lab) = codex_lab(CODEX_LINES) else {
        return;
    };
    let spec = sign_in_tab_spec(&lab.deps("codex-acp", CODEX, true));
    assert!(
        same(&spec.program, &lab.program("codex")),
        "{:?}",
        spec.program
    );
    assert_eq!(spec.args, SIGN_IN);
    assert!(
        same(&spec.cwd, &lab.home),
        "the owner's home: {:?}",
        spec.cwd
    );

    let tabs = Tabs::new();
    tabs.open(&lab, "codex-acp", CODEX).expect("the tab opens");
    let run = lab.wait_run("codex", &SIGN_IN);
    assert!(run.tty);
    let home = run.env.get("CODEX_HOME").expect("the tab names the folder");
    assert!(same(Path::new(home), &lab.folder(CODEX)), "{home}");
    assert!(
        lab.runs().iter().all(|r| r.program != "codex-acp"),
        "{:?}",
        lab.runs()
    );
}

#[test]
fn a_signed_in_connection_is_not_signed_in_again() {
    let Some(lab) = codex_lab(CODEX_LINES) else {
        return;
    };
    lab.signed_in_file(CODEX);
    lab.answer("codex", &["login", "status"], CODEX_SIGNED_IN, 0);
    let tabs = Tabs::new();
    assert_eq!(
        tabs.open(&lab, "codex-acp", CODEX),
        Err(SIGNED_IN_ALREADY.to_string())
    );
    std::thread::sleep(Duration::from_millis(500));
    assert!(sign_in_runs(&lab).is_empty(), "{:?}", lab.runs());
    assert!(tabs.hub.list().is_empty(), "no tab opens");
    assert!(
        lab.folder(CODEX).join("auth.json").is_file(),
        "the sign-in is kept"
    );
}

#[test]
fn the_address_is_the_first_good_https_token() {
    let kimi_lines = "Opening browser for fake device login: \
        https://auth.example.invalid/device?user_code=FAKE-1111.\r\n\
        FAKE-1111\r\nCode expires in 1800s.\r\n";
    let cases = [
        (
            "kimi",
            kimi_lines,
            "https://auth.example.invalid/device?user_code=FAKE-1111",
        ),
        ("codex-acp", CODEX_LINES, DEVICE),
        (
            "codex-acp",
            "See http://insecure.example.invalid/device first, then \
             https://auth.example.invalid/device?user_code=FAKE-3333, and the code.\r\n",
            "https://auth.example.invalid/device?user_code=FAKE-3333",
        ),
        (
            "codex-acp",
            "(open https://auth.example.invalid/device/FAKE-4444)\r\n\
             Help: https://help.example.invalid/codex\r\n",
            "https://auth.example.invalid/device/FAKE-4444",
        ),
    ];
    for (agent, lines, address) in cases {
        let lab = Lab::new();
        if refused_here(&lab, agent) {
            return;
        }
        let id = if agent == "kimi" { KIMI } else { CODEX };
        lab.save(id, agent).unwrap();
        match agent {
            "kimi" => lab.waits("kimi", &["login"], lines),
            _ => lab.waits("codex", &SIGN_IN, lines),
        }
        let tabs = Tabs::new();
        let pty = tabs.open(&lab, agent, id).expect("the tab opens");
        assert_eq!(
            tabs.address(&pty),
            Value::String(address.into()),
            "{lines:?}"
        );
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(
            tabs.address(&pty),
            Value::String(address.into()),
            "kept: {lines:?}"
        );
    }
}

#[test]
fn the_status_runs_the_companion() {
    let Some(lab) = codex_lab(CODEX_LINES) else {
        return;
    };
    let row = agent_row("codex-acp");
    let beside = companion(
        row,
        "codex",
        Some(lab.program("codex-acp").as_path()),
        OsStr::new(""),
    );
    assert!(beside.is_some_and(|p| same(&p, &lab.program("codex"))));

    lab.signed_in_file(CODEX);
    lab.answer("codex", &["login", "status"], CODEX_SIGNED_IN, 0);
    let status = status_with(&lab.deps("codex-acp", CODEX, true));
    assert_eq!(state_of(&status), "signedIn", "{}", text_of(&status));
    let runs = lab.runs();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert!(runs[0].is("codex", &["login", "status"]), "{runs:?}");
    assert!(!runs[0].tty, "a status runs with no terminal");
}

#[test]
fn two_connections_open_two_tabs() {
    let Some(lab) = codex_lab(CODEX_LINES) else {
        return;
    };
    lab.save(OTHER, "codex-acp").unwrap();
    let specs = [CODEX, OTHER].map(|id| sign_in_tab_spec(&lab.deps("codex-acp", id, true)));
    for (spec, id) in specs.iter().zip([CODEX, OTHER]) {
        let homes = value(&spec.env, "CODEX_HOME");
        assert_eq!(homes.len(), 1, "{homes:?}");
        assert!(
            same(Path::new(homes[0]), &lab.folder(id)),
            "{id}: {homes:?}"
        );
    }

    let tabs = Tabs::new();
    let first = tabs.open(&lab, "codex-acp", CODEX).expect("the first tab");
    let second = tabs.open(&lab, "codex-acp", OTHER).expect("the second tab");
    assert_ne!(first, second);
    let until = Instant::now() + WAIT;
    while sign_in_runs(&lab).len() < 2 {
        assert!(Instant::now() < until, "{:?}", lab.runs());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        !tabs.exited(&first) && !tabs.exited(&second),
        "both stay open"
    );
    let mut homes: Vec<String> = sign_in_runs(&lab)
        .iter()
        .map(|r| r.env.get("CODEX_HOME").cloned().unwrap_or_default())
        .collect();
    homes.sort();
    homes.dedup();
    assert_eq!(homes.len(), 2, "each tab has its own folder: {homes:?}");
    assert_eq!(tabs.address(&first), Value::String(DEVICE.into()));
    assert_eq!(tabs.address(&second), Value::String(DEVICE.into()));
}

// The default agent's own tab, opened as Settings opens it, on the same hub and registry.
fn default_tab(owner: &harness::Lab, tabs: &Tabs) -> String {
    let text = harness::help_of("help-no-auth.txt", "claude auth --help");
    owner.help(&text, &text);
    owner.script(&[
        "print Opening the fake agent…".to_string(),
        "wait".to_string(),
    ]);
    let parts = owner.parts(
        owner.owner_env(),
        harness::ruled_version(),
        harness::Clock::real(),
    );
    let opened = sign_in_terminal_with(
        &parts.deps(),
        &tabs.hub,
        &tabs.tabs,
        Some(&owner.home),
        None,
    )
    .expect("the default agent's tab opens");
    let opened = serde_json::to_value(opened).unwrap();
    opened["ptyId"].as_str().unwrap().to_string()
}

#[test]
fn the_default_agent_s_tab_is_never_reused() {
    let Some(lab) = codex_lab(CODEX_LINES) else {
        return;
    };
    let owner = harness::Lab::new();
    let tabs = Tabs::new();
    let default = default_tab(&owner, &tabs);
    assert!(tabs.state(&default).is_ok());

    let agent = tabs
        .open(&lab, "codex-acp", CODEX)
        .expect("the agent's tab");
    assert_ne!(agent, default, "a tab of its own");
    lab.wait_run("codex", &SIGN_IN);
    let again = tabs.open(&lab, "codex-acp", CODEX).expect("opened again");
    assert_ne!(again, default);
    assert!(
        !tabs.exited(&default),
        "opening the agent's tab leaves the default's"
    );

    lab.answer("codex", &["logout"], "Successfully logged out\n", 0);
    lab.signed_in_file(CODEX);
    let deps = lab.deps("codex-acp", CODEX, true);
    let out = agent_sign_out_with(
        &deps,
        &tabs.hub,
        &tabs.tabs,
        CODEX,
        "Fake codex-acp",
        &nobody,
    );
    assert_eq!(
        serde_json::to_value(&out).unwrap()["done"],
        Value::Bool(true),
        "{}",
        text_of(&out)
    );
    assert!(
        !tabs.exited(&default),
        "a sign-out leaves the default's tab"
    );
    let deleted = agent_delete_with(
        &lab.store,
        CODEX,
        Some(&deps),
        &lab.consent,
        &nobody,
        &tabs.hub,
        &tabs.tabs,
    );
    assert_eq!(deleted, Ok(true));
    std::thread::sleep(Duration::from_millis(500));
    assert!(!tabs.exited(&default), "a delete leaves the default's tab");
    assert!(tabs.state(&default).is_ok(), "nor cancels its registration");
    assert!(owner.runs_of(&["auth", "logout"]).is_empty());
}

#[test]
fn no_code_is_written_to_an_agent_tab() {
    let Some(lab) = codex_lab(CODEX_LINES) else {
        return;
    };
    let tabs = Tabs::new();
    let pty = tabs.open(&lab, "codex-acp", CODEX).expect("the tab opens");
    assert_eq!(tabs.address(&pty), Value::String(DEVICE.into()));
    assert_eq!(
        tab_code_with(&tabs.hub, &tabs.tabs, &pty, CODE),
        Err(NO_CODE.to_string())
    );
    assert!(account_sign_in_code(pty.clone(), CODE.into()).is_err());
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(lab.input("codex"), "", "nothing reached the program");
    assert!(!tabs.exited(&pty), "the tab stays open");
}

#[test]
fn the_address_is_forgotten_when_the_tab_ends() {
    let Some(lab) = codex_lab(CODEX_LINES) else {
        return;
    };
    let tabs = Tabs::new();
    let pty = tabs.open(&lab, "codex-acp", CODEX).expect("the tab opens");
    assert_eq!(tabs.address(&pty), Value::String(DEVICE.into()));
    lab.end();
    tabs.wait_exited(&pty);
    std::thread::sleep(Duration::from_millis(300));
    for read in ["the first read after the end", "a later read"] {
        let state = tabs.state(&pty);
        assert!(
            state.as_ref().ok().is_none_or(|s| s["address"].is_null()),
            "{read}: {state:?}"
        );
    }

    let lab = codex_lab(CODEX_LINES).unwrap();
    let pty = tabs.open(&lab, "codex-acp", CODEX).expect("a new tab");
    assert_eq!(tabs.address(&pty), Value::String(DEVICE.into()));
    let deps = lab.deps("codex-acp", CODEX, true);
    let deleted = agent_delete_with(
        &lab.store,
        CODEX,
        Some(&deps),
        &lab.consent,
        &nobody,
        &tabs.hub,
        &tabs.tabs,
    );
    assert_eq!(deleted, Ok(true));
    let state = tabs.state(&pty);
    assert!(
        state.as_ref().ok().is_none_or(|s| s["address"].is_null()),
        "the connection went: {state:?}"
    );
}
