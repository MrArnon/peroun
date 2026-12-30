#![allow(clippy::type_complexity)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_lib::agents::account::{
    ACCOUNT_CANCEL_MS, ACCOUNT_CODE_MAX, ACCOUNT_CODE_MIN, ACCOUNT_DONE_DRAIN_MS, ACCOUNT_HELP_MS,
    ACCOUNT_OUTPUT_MAX, ACCOUNT_SIGN_IN_MS, ACCOUNT_STATUS_POLL_MS, ACCOUNT_TAB_KEEP_MS,
    PLAIN_CHOICE,
};
use peroun_lib::agents::signin::{SignInTabState, TerminalOpened};
use peroun_lib::{Emit, LoginVia, PtyEvent, PtyHub, PtySpec, Runs};
use serde_json::json;

const SPEC: &str = "docs/specs/2027-01-12-release-1-1-1.md";
// ConPTY's start-up cursor query; the hub answers it, so it never reaches a terminal.
const CURSOR_QUERY: &str = "\x1b[6n";

fn repo(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

// The constants each row of the spec's Limits table names, with that row's last column.
fn limit_rows() -> Vec<(Vec<String>, String)> {
    let spec = repo(SPEC);
    let start = spec
        .find("\n## Limits\n")
        .expect("the spec has a Limits section");
    let rest = &spec[start + 1..];
    let end = rest[1..].find("\n## ").map_or(rest.len(), |i| i + 1);
    let mut rows = Vec::new();
    for line in rest[..end].lines() {
        if !line.starts_with("| ") || line.starts_with("| What") || line.starts_with("| ---") {
            continue;
        }
        let last = line
            .trim()
            .trim_matches('|')
            .rsplit('|')
            .next()
            .unwrap_or("")
            .to_string();
        let names = last
            .split('`')
            .enumerate()
            .filter(|(i, part)| {
                i % 2 == 1
                    && !part.is_empty()
                    && part
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit())
            })
            .map(|(_, part)| part.to_string())
            .collect();
        rows.push((names, last));
    }
    rows
}

fn names_homed_in(home: &str) -> BTreeSet<String> {
    limit_rows()
        .into_iter()
        .filter(|(_, last)| last.contains(home))
        .flat_map(|(names, _)| names)
        .collect()
}

#[test]
fn release_1_1_1_limits_match_the_spec() {
    let homed: BTreeSet<String> = [
        "ACCOUNT_HELP_MS",
        "ACCOUNT_OUTPUT_MAX",
        "ACCOUNT_STATUS_POLL_MS",
        "ACCOUNT_CODE_MIN",
        "ACCOUNT_CODE_MAX",
        "ACCOUNT_DONE_DRAIN_MS",
        "ACCOUNT_CANCEL_MS",
        "ACCOUNT_TAB_KEEP_MS",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    assert_eq!(names_homed_in("agents/account.rs"), homed);

    let help: u64 = ACCOUNT_HELP_MS;
    let poll: u64 = ACCOUNT_STATUS_POLL_MS;
    let min: usize = ACCOUNT_CODE_MIN;
    let max: usize = ACCOUNT_CODE_MAX;
    let drain: u64 = ACCOUNT_DONE_DRAIN_MS;
    let cancel: u64 = ACCOUNT_CANCEL_MS;
    let keep: u64 = ACCOUNT_TAB_KEEP_MS;
    let plain: &str = PLAIN_CHOICE;
    assert_eq!(help, 21_000);
    assert_eq!(poll, 5_000);
    assert_eq!(min, 8);
    assert_eq!(max, 512);
    assert_eq!(drain, 2_000);
    assert_eq!(cancel, 1_000);
    assert_eq!(keep, 60_000);
    assert_eq!(plain, "plain");
    assert_eq!(ACCOUNT_OUTPUT_MAX, 65_536);
    assert_eq!(ACCOUNT_SIGN_IN_MS, 600_000);
}

// The names inside lib.rs's `generate_handler!`, each as its last path segment.
fn handler_names(lib: &str) -> BTreeSet<String> {
    let start = lib
        .find("generate_handler!")
        .expect("lib.rs registers its commands");
    let rest = &lib[start..];
    let open = rest.find('[').expect("the handler's list opens");
    let close = rest[open..].find(']').expect("the handler's list closes") + open;
    rest[open + 1..close]
        .split(',')
        .map(|item| {
            item.trim()
                .rsplit("::")
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

// Where `fn <name>(` or `fn <name><` starts.
fn fn_at(text: &str, name: &str) -> Option<usize> {
    text.find(&format!("fn {name}("))
        .or_else(|| text.find(&format!("fn {name}<")))
}

// The text before `fn <name>(` back to the blank line above it: its attributes.
fn attributes_of<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let at = fn_at(text, name)?;
    let start = text[..at].rfind("\n\n").unwrap_or(0);
    Some(&text[start..at])
}

// From `fn <name>(` to the opening brace of its body.
fn signature_of<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let at = fn_at(text, name)?;
    let end = text[at..].find('{')? + at;
    Some(&text[at..end])
}

// Every .rs file under app/src-tauri/src, with its text.
fn core_sources() -> Vec<(PathBuf, String)> {
    let mut todo = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut out = Vec::new();
    while let Some(dir) = todo.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                todo.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = fs::read_to_string(&path).unwrap();
                out.push((path, text));
            }
        }
    }
    out
}

// Whether a `pub use …;` in `text` names `name`.
fn reexports(text: &str, name: &str) -> bool {
    text.match_indices("pub use ").any(|(at, _)| {
        let end = text[at..].find(';').map_or(text.len(), |i| at + i);
        text[at..end]
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|word| word == name)
    })
}

#[test]
fn new_commands_are_registered() {
    let lib = repo("app/src-tauri/src/lib.rs");
    let account = repo("app/src-tauri/src/agents/account.rs");
    let names = handler_names(&lib);
    for command in [
        "account_sign_in_code",
        "account_sign_in_tab_code",
        "account_sign_in_tab_state",
    ] {
        assert!(
            names.contains(command),
            "{command} is registered: {names:?}"
        );
        let head = attributes_of(&account, command)
            .unwrap_or_else(|| panic!("{command} is defined in agents/account.rs"));
        assert!(
            head.contains("tauri::command"),
            "{command} is a command: {head}"
        );
    }
    for kept in [
        "account_auth_status",
        "account_sign_in_choices",
        "account_sign_in",
        "account_sign_in_cancel",
        "account_sign_in_terminal",
        "account_sign_out",
        "ext_mcp_login",
    ] {
        assert!(names.contains(kept), "{kept} stays registered");
    }

    assert!(!names.contains("account_sign_in_open"), "{names:?}");
    for (path, text) in core_sources() {
        for gone in ["account_sign_in_open", "fn sign_in_address"] {
            assert!(
                !text.contains(gone),
                "{gone} is still in {}",
                path.display()
            );
        }
    }

    let status = signature_of(&account, "account_auth_status").expect("account_auth_status");
    assert!(status.contains("during: Option<bool>"), "{status}");
    let commands = repo("app/src-tauri/src/extensions/commands.rs");
    let login = signature_of(&commands, "ext_mcp_login").expect("ext_mcp_login");
    assert!(login.contains("agent: Option<bool>"), "{login}");
}

#[test]
fn login_via_is_reexported() {
    for file in [
        "app/src-tauri/src/lib.rs",
        "app/src-tauri/src/extensions/mod.rs",
    ] {
        assert!(
            reexports(&repo(file), "LoginVia"),
            "{file} re-exports LoginVia"
        );
    }
    let via = [LoginVia::Login, LoginVia::Agent];
    assert!(matches!(via[0], LoginVia::Login));
    assert!(matches!(via[1], LoginVia::Agent));
}

#[test]
#[allow(clippy::useless_conversion)]
fn the_new_answer_fields_are_camel_case() {
    let opened = TerminalOpened {
        pty_id: "pty-fake-1".into(),
        title: "Sign in: fake-agent".into(),
        login: true.into(),
    };
    assert_eq!(
        serde_json::to_value(&opened).unwrap(),
        json!({ "ptyId": "pty-fake-1", "title": "Sign in: fake-agent", "login": true })
    );

    let state = SignInTabState {
        address: Some("https://example.invalid/oauth/authorize?fake=1".into()),
        at_prompt: true,
        refused: false,
        ended: false,
        code: None,
    };
    assert_eq!(
        serde_json::to_value(&state).unwrap(),
        json!({
            "address": "https://example.invalid/oauth/authorize?fake=1",
            "atPrompt": true,
            "refused": false,
            "ended": false,
            "code": null,
        })
    );
    let ended = SignInTabState {
        address: None,
        at_prompt: false,
        refused: true,
        ended: true,
        code: Some(1),
    };
    assert_eq!(
        serde_json::to_value(&ended).unwrap(),
        json!({ "address": null, "atPrompt": false, "refused": true, "ended": true, "code": 1 })
    );
}

fn node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn terminal_spec(args: &[&str]) -> PtySpec {
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fake-terminal.mjs");
    let mut all = vec![script.to_string_lossy().into_owned()];
    all.extend(args.iter().map(|a| a.to_string()));
    PtySpec {
        program: node(),
        args: all,
        cwd: std::env::temp_dir(),
        env: vec![],
        cols: 80,
        rows: 24,
    }
}

type Bytes = Arc<Mutex<Vec<u8>>>;

// The page's side: every data event's bytes in order, and the exits.
fn page() -> (Emit, Bytes, Receiver<Option<i32>>) {
    let bytes: Bytes = Arc::default();
    let sink = Arc::clone(&bytes);
    let (tx, exits) = channel();
    let emit: Emit = Arc::new(move |event| match event {
        PtyEvent::Data { data_base64, .. } => {
            let data = STANDARD.decode(data_base64).unwrap();
            sink.lock().unwrap().extend_from_slice(&data);
        }
        PtyEvent::Exit { code, .. } => {
            let _ = tx.send(code);
        }
    });
    (emit, bytes, exits)
}

fn tap() -> (Box<dyn Fn(&[u8]) + Send + Sync>, Bytes) {
    let bytes: Bytes = Arc::default();
    let sink = Arc::clone(&bytes);
    let tap = Box::new(move |chunk: &[u8]| sink.lock().unwrap().extend_from_slice(chunk));
    (tap, bytes)
}

fn text(bytes: &Bytes) -> String {
    String::from_utf8_lossy(&bytes.lock().unwrap()).replace(CURSOR_QUERY, "")
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn send(hub: &PtyHub, id: &str, line: &str) {
    hub.write(id, &STANDARD.encode(format!("{line}\r")))
        .unwrap();
}

fn same_bytes(page: &Bytes, tap: &Bytes) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while text(page) != text(tap) {
        assert!(
            Instant::now() < deadline,
            "the page saw {:?}, the tap {:?}",
            text(page),
            text(tap)
        );
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_tap_sees_what_the_page_sees() {
    let hub = PtyHub::default();
    let (emit, shown, _exits) = page();
    hub.set_command_emit(emit);
    let (into, tapped) = tap();
    let id = hub
        .open_command_tapped(
            terminal_spec(&[]),
            "Sign in: fake-agent".into(),
            Runs::Agent,
            into,
        )
        .unwrap();
    let listed = hub.list();
    let info = listed
        .iter()
        .find(|i| i.id == id)
        .expect("the tab is listed");
    assert_eq!(info.title.as_deref(), Some("Sign in: fake-agent"));
    assert_eq!(info.session_id, "");

    hub.resize(&id, 80, 24).unwrap();
    wait_until("ready on the page", || text(&shown).contains("ready"));
    for line in ["fake-one", "fake-two", "fake-three"] {
        send(&hub, &id, line);
    }
    wait_until("the last answer on the page", || {
        text(&shown).contains("FAKE-THREE")
    });
    same_bytes(&shown, &tapped);
    let seen = text(&tapped);
    let order: Vec<usize> = ["ready", "FAKE-ONE", "FAKE-TWO", "FAKE-THREE"]
        .iter()
        .map(|w| seen.find(w).unwrap_or_else(|| panic!("{w} in {seen:?}")))
        .collect();
    assert!(order.windows(2).all(|p| p[0] < p[1]), "{seen:?}");
    hub.close(&id);

    let hub = PtyHub::default();
    let (emit, shown, exits) = page();
    hub.set_command_emit(emit);
    let (into, tapped) = tap();
    let id = hub
        .open_command_tapped(
            terminal_spec(&["early", "4"]),
            "Sign in: fake-agent".into(),
            Runs::Agent,
            into,
        )
        .unwrap();
    wait_until("the early output at the tap", || {
        text(&tapped).contains("early-output")
    });
    wait_until("the exit to be listed", || {
        hub.list().iter().any(|i| i.id == id && i.exited == Some(4))
    });
    thread::sleep(Duration::from_millis(200));
    assert!(
        text(&shown).is_empty(),
        "the page saw {:?} before attaching",
        text(&shown)
    );
    assert!(exits.try_recv().is_err(), "an exit before attaching");

    hub.resize(&id, 80, 24).unwrap();
    assert_eq!(
        exits.recv_timeout(Duration::from_secs(20)).unwrap(),
        Some(4)
    );
    same_bytes(&shown, &tapped);
    assert!(text(&shown).contains("early-output"));
    hub.close(&id);
}
