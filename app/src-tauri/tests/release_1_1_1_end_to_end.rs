//! Release 1.1.1 across the lanes: a sign-in that ends on a code pasted in Peroun, through the
//! hidden run and through a sign-in tab, with the fake agent program under the isolation helper.
#[path = "helpers/account_harness.rs"]
mod harness;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use harness::*;
use peroun_lib::agents::account::{
    AccountStatus, SignInTabs, account_sign_in_code, choices_with, run_env_with,
    sign_in_terminal_with, status_during_with, status_with, tab_code_with, tab_state_with,
};
use peroun_lib::{AccountSignIn, Profile, ProfileKind, ProfileStore, PtyHub};
use peroun_secrets::MemoryStore;
use peroun_test_tools::{IsolationOptions, isolated_agent_env_with};
use serde_json::{Value, json};

const PROMPT: &str = "Paste code here if prompted > ";
const ADDRESS: &str = "https://example.invalid/oauth/authorize?z-FAKE_CHALLENGE_0000";
const CODE: &str = "FAKE_CODE_0000#FAKE_STATE_0000";
const NOT_WAITING: &str = "The sign-in is not waiting for a code.";
const NOT_A_TAB: &str = "Not a sign-in tab";
const SUBSCRIPTION: &str = "Subscription account";

// The agent's own lines up to its paste prompt, then `then`.
fn waiting(then: &[&str]) -> Vec<String> {
    let mut all = vec![
        "print Opening browser to sign in…".to_string(),
        "print If the browser didn't open, visit:".to_string(),
        format!("print {ADDRESS}"),
        format!("prompt {PROMPT}"),
        "mark prompted".to_string(),
    ];
    all.extend(then.iter().map(|s| s.to_string()));
    all
}

// The fake signs in on the line it reads, as the agent does on an accepted code.
fn takes_the_code(pty: bool) -> Vec<String> {
    let mut then = vec!["read"];
    if pty {
        then.push("print Finishing sign-in…");
    }
    then.extend(["credentials", "print Login successful.", "exit 0"]);
    waiting(&then)
}

// The isolation helper's homes and folders, under the lab's root so the fake may write there,
// with only what the fake and the system need beside them.
fn isolated(lab: &Lab) -> (Vec<(String, String)>, PathBuf, PathBuf) {
    let mut env: Vec<(String, String)> = isolated_agent_env_with(
        &lab.root.path().join("isolated"),
        IsolationOptions { key: false },
    )
    .into_iter()
    .map(|(k, v)| (k, v.to_string_lossy().into_owned()))
    .collect();
    let named = |env: &[(String, String)], name: &str| {
        PathBuf::from(&env.iter().find(|(k, _)| k == name).expect(name).1)
    };
    let (home, config) = (named(&env, "HOME"), named(&env, "CLAUDE_CONFIG_DIR"));
    for name in ["PATH", "SystemRoot", "SYSTEMROOT", "TEMP", "TMP"] {
        if let Ok(value) = std::env::var(name) {
            env.push((name.to_string(), value));
        }
    }
    env.push((
        "PEROUN_FAKE_LOGIN_DIR".into(),
        lab.ctl.display().to_string(),
    ));
    env.push(("BROWSER".into(), lab.program.display().to_string()));
    (env, home, config)
}

fn choice(parts: Parts, label: &str) -> String {
    choices_with(&parts.deps())
        .into_iter()
        .find(|c| c.label == label)
        .unwrap_or_else(|| panic!("no choice labelled {label}"))
        .id
}

fn state(status: &AccountStatus) -> Value {
    status_json(status)["state"].clone()
}

fn same(a: &Path, b: &Path) -> bool {
    fs::canonicalize(a).ok().is_some() && fs::canonicalize(a).ok() == fs::canonicalize(b).ok()
}

fn wait_input(lab: &Lab) -> String {
    let until = Instant::now() + WAIT;
    while Instant::now() < until && !lab.input().contains('\n') {
        std::thread::sleep(Duration::from_millis(20));
    }
    lab.input()
}

// The login runs, never their help.
fn logins(lab: &Lab) -> Vec<RunRecord> {
    lab.runs_of(&["auth", "login"])
        .into_iter()
        .filter(|r| !r.args.iter().any(|a| a == "--help"))
        .collect()
}

// Nothing was written outside the test's own root, and Peroun opened no page.
fn stayed_inside(lab: &Lab, parts: Parts) {
    assert!(
        !lab.ctl.join("refused-writes.log").exists(),
        "a write outside the test's root: {:?}",
        fs::read_to_string(lab.ctl.join("refused-writes.log"))
    );
    assert!(parts.opened().is_empty(), "{:?}", parts.opened());
    assert!(lab.program_opens().is_empty(), "{:?}", lab.program_opens());
}

#[test]
fn a_sign_in_with_a_pasted_code_end_to_end() {
    let lab = Lab::new();
    let (env, home, config) = isolated(&lab);
    lab.script(&takes_the_code(false));
    let parts = lab.parts(env, "2.1.358", Clock::real());
    assert_eq!(
        state(&status_with(&parts.deps())),
        json!("signedOut"),
        "a fresh folder reads signed out"
    );

    let run = spawn_sign_in(parts, &choice(parts, SUBSCRIPTION));
    let first = run.next_event(WAIT).expect("the address is shown");
    assert_eq!(phase(&first), "url", "{first}");
    assert_eq!(field(&first, "url"), Some(ADDRESS), "{first}");
    let id = field(&first, "loginId").unwrap().to_string();
    assert!(lab.wait_mark("prompted", WAIT), "the fake never prompted");

    // The page's field calls the core's command with the pasted text; it waits for the prompt.
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        match account_sign_in_code(id.clone(), format!(" {CODE}\n")) {
            Err(e) if e == NOT_WAITING && Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(100))
            }
            other => break other.expect("the waiting run takes the code"),
        }
    }
    let input = wait_input(&lab);
    assert_eq!(
        input,
        format!("{CODE}\n"),
        "the code and one line end, once"
    );

    let (events, result) = run.finish(WAIT * 2);
    result.expect("the sign-in runs");
    let phases: Vec<&str> = events.iter().map(phase).collect();
    assert_eq!(phases.last(), Some(&"done"), "{events:?}");
    assert!(
        !phases
            .iter()
            .any(|p| ["fallback", "codeRefused", "failed"].contains(p)),
        "{events:?}"
    );
    assert!(
        events.iter().all(|e| !e.to_string().contains(CODE)),
        "no event holds the code"
    );
    assert!(parts.tabs().is_empty(), "no terminal: {events:?}");
    assert!(
        account_sign_in_code(id, CODE.into()).is_err(),
        "an ended sign-in takes no code"
    );
    assert_eq!(lab.input(), format!("{CODE}\n"));

    assert!(config.join(".credentials.json").is_file());
    assert_eq!(state(&status_with(&parts.deps())), json!("signedIn"));
    assert_eq!(state(&status_during_with(&parts.deps())), json!("signedIn"));
    let login = logins(&lab);
    assert_eq!(login.len(), 1, "one login: {login:?}");
    assert!(
        same(Path::new(&login[0].env["HOME"]), &home),
        "{:?}",
        login[0].env
    );
    assert!(
        same(Path::new(&login[0].env["CLAUDE_CONFIG_DIR"]), &config),
        "{:?}",
        login[0].env
    );
    stayed_inside(&lab, parts);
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

#[test]
fn a_tab_sign_in_with_a_pasted_code_end_to_end() {
    let lab = Lab::new();
    let (owner, home, _) = isolated(&lab);
    lab.script(&takes_the_code(true));
    let app = lab.root.path().join("app");
    fs::create_dir_all(&app).unwrap();
    let store = ProfileStore::new(&app.join("profiles.json"), Box::new(MemoryStore::new()));
    store.save(account("acct-fake-xlane"), None).unwrap();
    let folder = store.config_dir_for("acct-fake-xlane").unwrap();
    let env = run_env_with(&store, "acct-fake-xlane", &owner).unwrap();
    let parts = lab.parts(env, "2.1.358", Clock::real());
    assert_eq!(state(&status_with(&parts.deps())), json!("signedOut"));

    let hub = PtyHub::default();
    let tabs = SignInTabs::default();
    let opened = sign_in_terminal_with(
        &parts.deps(),
        &hub,
        &tabs,
        Some(&folder),
        Some(&choice(parts, SUBSCRIPTION)),
    )
    .expect("the sign-in tab opens");
    let opened = serde_json::to_value(opened).unwrap();
    assert_eq!(opened["login"], json!(true), "{opened}");
    let tab = opened["ptyId"].as_str().expect("a pty id").to_string();
    hub.resize(&tab, 120, 40).unwrap();

    assert!(lab.wait_mark("prompted", WAIT), "the fake never prompted");
    let until = Instant::now() + WAIT;
    let seen = loop {
        let seen = serde_json::to_value(tab_state_with(&hub, &tabs, &tab).unwrap()).unwrap();
        if seen["atPrompt"] == json!(true) && seen["address"] != Value::Null {
            break seen;
        }
        assert!(Instant::now() < until, "the tab's prompt: {seen}");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(seen["address"], json!(ADDRESS), "{seen}");

    // The guide's field calls the core with the pasted text, typed at the tab's prompt.
    tab_code_with(&hub, &tabs, &tab, &format!(" {CODE}\n")).expect("the tab takes the code");
    let input = wait_input(&lab);
    assert_eq!(input.matches(CODE).count(), 1, "{input:?}");
    assert_eq!(input.trim_end(), CODE, "{input:?}");

    let until = Instant::now() + WAIT;
    let code = loop {
        let info = hub.list().into_iter().find(|i| i.id == tab);
        if let Some(code) = info.and_then(|i| i.exited) {
            break code;
        }
        assert!(Instant::now() < until, "the tab's login never ended");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(code, 0);
    let end = serde_json::to_value(tab_state_with(&hub, &tabs, &tab).unwrap()).unwrap();
    assert_eq!(end["ended"], json!(true), "{end}");
    assert_eq!(end["code"], json!(0), "{end}");
    assert_eq!(end["refused"], json!(false), "{end}");
    assert_eq!(
        tab_state_with(&hub, &tabs, &tab).map(|_| ()),
        Err(NOT_A_TAB.to_string()),
        "the end is read once"
    );

    assert!(folder.join(".credentials.json").is_file());
    assert_eq!(state(&status_with(&parts.deps())), json!("signedIn"));
    let login = logins(&lab);
    assert_eq!(login.len(), 1, "one login: {login:?}");
    assert!(
        same(Path::new(&login[0].env["HOME"]), &home),
        "{:?}",
        login[0].env
    );
    assert!(
        same(Path::new(&login[0].env["CLAUDE_CONFIG_DIR"]), &folder),
        "{:?}",
        login[0].env
    );
    stayed_inside(&lab, parts);
    for info in hub.list() {
        hub.close(&info.id);
    }
}
