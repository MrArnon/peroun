// The login shell is only read on Unix.
#![cfg(unix)]

mod login_support;
mod scm_support;

use std::fs;
use std::time::{Duration, Instant};

use peroun_git::step::{STEP_TIME, StepCancel, run_step};
use scm_support::Sandbox;

#[test]
fn a_cancel_ends_the_wait_for_the_login_path() {
    let s = Sandbox::new();
    let repo = s.repo("repo");
    s.commit_file(&repo, "a.txt", "a\n", "first");

    let shell = s.root.join("hanging-login-shell");
    fs::write(&shell, "#!/bin/sh\nsleep 30\n").unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();
    }
    peroun_paths::shell::start_programs_path(
        login_support::launch_env(&shell, &s.root.join("home"), &[]),
        Duration::from_secs(30),
    );

    let cancel = StepCancel::default();
    let later = cancel.clone();
    let canceller = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        later.cancel();
    });
    let started = Instant::now();
    let out = run_step(&s.git, &repo, &["status"], None, STEP_TIME, false, &cancel)
        .expect("the step answers");
    let took = started.elapsed();
    canceller.join().unwrap();

    assert!(out.cancelled, "the step was not cancelled: {}", out.output);
    assert!(!out.success);
    assert!(took < Duration::from_secs(3), "the cancel took {took:?}");
}
