use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use peroun_lib::{Emit, PtyHub, PtySpec, Runs};
use serde_json::Value;

const TAB: &str = "PEROUN_TERMINAL_TAB";
const SESSION: &str = "PEROUN_SESSION";

fn node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

const PRINT_ENV: &str = "require('fs').writeFileSync(process.argv[1], JSON.stringify({ \
     tab: process.env.PEROUN_TERMINAL_TAB ?? null, \
     session: process.env.PEROUN_SESSION ?? null }))";

// A program that writes the two variables it was given into `out`, then exits.
fn spec(out: &Path, env: &[(&str, &str)]) -> PtySpec {
    PtySpec {
        program: node(),
        args: vec![
            "-e".to_string(),
            PRINT_ENV.to_string(),
            out.to_string_lossy().into_owned(),
        ],
        cwd: std::env::temp_dir(),
        env: env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        cols: 80,
        rows: 24,
    }
}

fn read_when_written(out: &Path) -> Value {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(text) = fs::read_to_string(out)
            && let Ok(value) = serde_json::from_str::<Value>(&text)
        {
            return value;
        }
        assert!(
            Instant::now() < deadline,
            "{} was never written",
            out.display()
        );
        thread::sleep(Duration::from_millis(50));
    }
}

fn quiet() -> Emit {
    Arc::new(|_| {})
}

// A shell tab, a resumed session and a command terminal, each given `env` on its spec.
fn three_kinds(hub: &PtyHub, dir: &Path, env: &[(&str, &str)]) -> Vec<(String, Value)> {
    let shell_out = dir.join("shell.json");
    let session_out = dir.join("session.json");
    let command_out = dir.join("command.json");
    let shell = hub
        .open_command(spec(&shell_out, env), "Terminal — fake".into(), Runs::Shell)
        .unwrap();
    let session = hub
        .open_session("s-fake-tab", spec(&session_out, env), quiet(), Runs::Agent)
        .unwrap();
    let command = hub
        .open_command(spec(&command_out, env), "Sign in: fake".into(), Runs::Agent)
        .unwrap();
    let mut seen = Vec::new();
    for (id, out) in [
        (shell, shell_out),
        (session, session_out),
        (command, command_out),
    ] {
        let _ = hub.resize(&id, 80, 24);
        let value = read_when_written(&out);
        hub.close(&id);
        seen.push((id, value));
    }
    seen
}

#[test]
fn every_pty_gets_its_tab_id() {
    let tmp = tempfile::tempdir().unwrap();
    let hub = PtyHub::default();
    let seen = three_kinds(&hub, tmp.path(), &[(TAB, "fake-stale-tab")]);
    let mut ids = BTreeSet::new();
    for (id, value) in &seen {
        assert_eq!(
            value["tab"].as_str(),
            Some(id.as_str()),
            "the pty {id} carries its own id: {value}"
        );
        ids.insert(id.clone());
    }
    assert_eq!(ids.len(), 3, "each pty has its own id: {seen:?}");
}

#[test]
fn ptys_never_carry_the_session_marker() {
    let tmp = tempfile::tempdir().unwrap();
    let hub = PtyHub::default();
    for (id, value) in three_kinds(&hub, tmp.path(), &[(SESSION, "1")]) {
        assert_eq!(value["session"], Value::Null, "the pty {id}: {value}");
    }
}

#[test]
fn children_of_the_core_never_inherit_the_tab_id() {
    assert!(
        peroun_paths::NESTED_SESSION_VARS.contains(&TAB),
        "{:?}",
        peroun_paths::NESTED_SESSION_VARS
    );
    let mirror = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sidecar/src/claude/env.ts"),
    )
    .unwrap();
    assert!(
        mirror.contains(&format!("\"{TAB}\"")),
        "the sidecar's list names it too"
    );
}
