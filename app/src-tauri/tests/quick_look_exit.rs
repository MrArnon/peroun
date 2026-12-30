use std::ffi::OsString;
use std::path::PathBuf;
#[cfg(unix)]
use std::process::Command;
use std::time::{Duration, Instant};

use peroun_lib::viewer::quicklook::{QuickLookState, on_run_event};
use tauri::RunEvent;

#[cfg(unix)]
fn alive(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(windows)]
fn alive(pid: u32) -> bool {
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
}

// A program found on the `PATH` that runs for 30 s, and a folder to run it in.
fn long_program() -> (PathBuf, Vec<OsString>, PathBuf) {
    if cfg!(windows) {
        let args = ["-n", "31", "127.0.0.1"].map(OsString::from).to_vec();
        (PathBuf::from("ping"), args, std::env::temp_dir())
    } else {
        (
            PathBuf::from("sleep"),
            vec![OsString::from("30")],
            PathBuf::from("/"),
        )
    }
}

fn gone_within(pid: u32, wait: Duration) -> bool {
    let deadline = Instant::now() + wait;
    while alive(pid) {
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

#[test]
fn quitting_stops_the_preview() {
    let state = QuickLookState::default();
    let (program, args, dir) = long_program();
    state.start_with(&program, &args, &dir).unwrap();
    let pid = state.pid().unwrap();
    assert!(alive(pid));

    on_run_event(&state, &RunEvent::Ready);
    assert!(state.running());

    on_run_event(&state, &RunEvent::Exit);
    assert!(!state.running());
    let wait = if cfg!(windows) {
        Duration::from_secs(10)
    } else {
        Duration::ZERO
    };
    assert!(gone_within(pid, wait));
}

#[cfg(unix)]
#[test]
fn a_preview_that_ends_by_itself_is_reaped() {
    let state = QuickLookState::default();
    state
        .start_with(
            std::path::Path::new("sleep"),
            &[OsString::from("1")],
            std::path::Path::new("/"),
        )
        .unwrap();
    let pid = state.pid().unwrap();

    let deadline = Instant::now() + Duration::from_secs(5);
    while alive(pid) {
        assert!(
            Instant::now() < deadline,
            "the exited child stayed a zombie"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}
