#![cfg(unix)]

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use peroun_lib::viewer::quicklook::{QuickLookState, on_run_event};
use tauri::RunEvent;

fn alive(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .is_ok_and(|s| s.success())
}

#[test]
fn quitting_stops_the_preview() {
    let state = QuickLookState::default();
    state
        .start_with(Path::new("sleep"), &[OsString::from("30")], Path::new("/"))
        .unwrap();
    let pid = state.pid().unwrap();

    on_run_event(&state, &RunEvent::Ready);
    assert!(state.running());

    on_run_event(&state, &RunEvent::Exit);
    assert!(!state.running());
    assert!(!alive(pid));
}

#[test]
fn a_preview_that_ends_by_itself_is_reaped() {
    let state = QuickLookState::default();
    state
        .start_with(Path::new("sleep"), &[OsString::from("1")], Path::new("/"))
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
