#![cfg(windows)]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use peroun_lib::config::run::{RunInput, Shell, run_vars, run_with};
use peroun_lib::config::types::RunOutcome;

fn cmd() -> Shell {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    Shell {
        program: PathBuf::from(root).join(r"System32\cmd.exe"),
        args: vec!["/D".to_string(), "/C".to_string()],
        label: "cmd.exe".to_string(),
    }
}

fn vars() -> Vec<(String, String)> {
    let keep = ["SystemRoot", "PATH", "PATHEXT", "ComSpec", "TEMP", "TMP"];
    let source: Vec<(String, String)> = keep
        .iter()
        .filter_map(|k| std::env::var(k).ok().map(|v| (k.to_string(), v)))
        .collect();
    run_vars(&source)
}

fn run(
    command: &str,
    event: &str,
    mask: Vec<String>,
    limit: Duration,
) -> peroun_lib::config::types::HookRun {
    let temp = tempfile::tempdir().unwrap();
    let shell = cmd();
    run_with(RunInput {
        command,
        event,
        sample: "{}",
        vars: vars(),
        mask,
        shell: &shell,
        temp: temp.path(),
        limit,
    })
    .unwrap()
}

#[test]
fn a_command_runs_through_the_given_shell() {
    let out = run("echo started", "Stop", Vec::new(), Duration::from_secs(60));
    assert_eq!(out.code, Some(0), "{out:?}");
    assert!(out.stdout.contains("started"), "{out:?}");
    assert_eq!(out.outcome, RunOutcome::Continues);
    assert!(!out.timed_out && !out.still_open);
}

#[test]
fn exit_two_blocks_and_values_are_masked() {
    let out = run(
        "echo fake-secret-value-0001 & exit /b 2",
        "PreToolUse",
        vec!["fake-secret-value-0001".to_string()],
        Duration::from_secs(60),
    );
    assert_eq!(out.code, Some(2), "{out:?}");
    assert_eq!(out.outcome, RunOutcome::Blocks);
    assert!(!out.stdout.contains("fake-secret-value-0001"), "{out:?}");
}

#[test]
fn a_slow_command_is_stopped_at_its_limit() {
    let start = Instant::now();
    let out = run(
        "ping -n 120 127.0.0.1 >nul",
        "Stop",
        Vec::new(),
        Duration::from_secs(2),
    );
    assert!(out.timed_out, "{out:?}");
    assert_eq!(out.outcome, RunOutcome::Error);
    assert!(
        start.elapsed() < Duration::from_secs(60),
        "{:?}",
        start.elapsed()
    );
}
