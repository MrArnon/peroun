use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use peroun_lib::{AppState, ListQuery, list_sessions, read_notify_others};

fn repo(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn the_others_flag_is_read_at_start() {
    let tmp = tempfile::tempdir().unwrap();
    let config = tmp.path().join("fake-config");
    assert!(!read_notify_others(&config), "no folder: off");
    fs::create_dir_all(&config).unwrap();
    assert!(!read_notify_others(&config), "no file: off");

    let file = config.join("notify.json");
    for (text, on) in [
        ("{\"others\": true}", true),
        ("{\"others\": false}", false),
        ("{}", false),
        ("{\"others\": \"yes\"}", false),
        ("not json at all", false),
        ("", false),
    ] {
        fs::write(&file, text).unwrap();
        assert_eq!(read_notify_others(&config), on, "{text:?}");
    }
    fs::remove_file(&file).unwrap();
    fs::create_dir_all(&file).unwrap();
    assert!(!read_notify_others(&config), "an unreadable file: off");

    let state = repo("app/src-tauri/src/state.rs");
    assert!(
        state.contains("notify_others: Arc<AtomicBool>"),
        "AppState holds the flag"
    );
}

#[test]
fn the_channel_starts_off_the_start_up_path() {
    let lib = repo("app/src-tauri/src/lib.rs");
    let setup = lib.find(".setup(").expect("the builder has a setup");
    let start = lib
        .find("notify_channel::start(")
        .expect("setup starts the notify channel");
    assert!(start > setup, "the channel starts in setup");
    let near = &lib[setup.max(start.saturating_sub(600))..start];
    assert!(
        near.contains("spawn("),
        "the channel starts on a thread of its own, as the viewer threads do: {near}"
    );
    for needle in ["\"terminal-attention\"", "notify_others"] {
        assert!(lib.contains(needle), "lib.rs names {needle}");
    }
}

#[test]
fn config_dir_reaches_start_and_resume() {
    let ipc = repo("app/src-tauri/src/ipc.rs");
    let calls: Vec<usize> = ipc
        .match_indices("settings_for_start(")
        .map(|(at, _)| at)
        .filter(|at| !ipc[..*at].ends_with("fn "))
        .collect();
    assert!(calls.len() >= 2, "a start and a resume: {calls:?}");
    for at in calls {
        let from = ipc[..at]
            .rfind("\nfn ")
            .or_else(|| ipc[..at].rfind("fn "))
            .unwrap_or(0);
        let to = ipc[at..].find("\n}\n").map_or(ipc.len(), |i| at + i);
        assert!(
            ipc[from..to].contains("config_dir_for("),
            "the caller at {at} passes the connection's folder on"
        );
    }
    let protocol = repo("sidecar/src/protocol.ts");
    assert!(
        protocol.contains("configDir"),
        "a session's start carries it"
    );
    let claude = ["sidecar/src/claude/backend.ts", "sidecar/src/claude/env.ts"]
        .map(|rel| {
            fs::read_to_string(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../..")
                    .join(rel),
            )
            .unwrap_or_default()
        })
        .join("\n");
    assert!(
        claude.contains("configDir") && claude.contains("CLAUDE_CONFIG_DIR"),
        "the claude backend sets the agent's folder from it"
    );
}

fn write_session(projects: &Path, id: &str) {
    let proj = projects.join("-tmp-fake-proj");
    fs::create_dir_all(&proj).unwrap();
    let content = format!(
        "{{\"type\":\"user\",\"sessionId\":\"{id}\",\"timestamp\":\"2026-03-01T10:00:00.000Z\",\"cwd\":\"/tmp/fake-proj\",\"message\":{{\"role\":\"user\",\"content\":\"fake prompt\"}}}}\n\
         {{\"type\":\"ai-title\",\"sessionId\":\"{id}\",\"aiTitle\":\"Fake {id}\"}}\n"
    );
    fs::write(proj.join(format!("{id}.jsonl")), content).unwrap();
}

#[test]
fn the_index_reads_every_root() {
    let tmp = tempfile::tempdir().unwrap();
    let own = tmp.path().join("projects");
    let account = tmp
        .path()
        .join("accounts")
        .join("acct-fake-1")
        .join("projects");
    write_session(&own, "s-own-1");
    write_session(&account, "s-account-1");
    let roots: Vec<(String, PathBuf)> = vec![
        ("inherit".to_string(), own.clone()),
        ("acct-fake-1".to_string(), account.clone()),
    ];
    let state = AppState::new(&tmp.path().join("index.db"), &roots).unwrap();
    let (tx, rx) = mpsc::channel();
    state.start_background(move |r| {
        let _ = tx.send(r);
    });
    rx.recv_timeout(Duration::from_secs(20)).unwrap();
    let rows = list_sessions(
        &state,
        ListQuery {
            repo: None,
            limit: 100,
            offset: 0,
            agent: None,
        },
    )
    .unwrap();
    let mut seen: Vec<(String, String)> = rows
        .iter()
        .map(|row| {
            let json = serde_json::to_value(row).unwrap();
            (
                row.id.clone(),
                json["connection"]
                    .as_str()
                    .unwrap_or_else(|| panic!("a row without its connection: {json}"))
                    .to_string(),
            )
        })
        .collect();
    seen.sort();
    assert_eq!(
        seen,
        [
            ("s-account-1".to_string(), "acct-fake-1".to_string()),
            ("s-own-1".to_string(), "inherit".to_string()),
        ]
    );
}
