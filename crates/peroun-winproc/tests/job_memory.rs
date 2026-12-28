#![cfg(windows)]

use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use peroun_winproc::Job;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const HELPER_VAR: &str = "PEROUN_WINPROC_JOB_HELPER";
const MIB: u64 = 1024 * 1024;

fn system32() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("System32")
}

/// This test binary again, running only `job_helper` in `mode`.
fn helper(mode: &str) -> Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "job_helper", "--nocapture"])
        .env(HELPER_VAR, mode)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

/// Every line the helper prints until it exits; panics after 60 s.
fn lines_until_exit(child: &mut Child) -> Vec<String> {
    let stdout = child.stdout.take().unwrap();
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { return };
            if send.send(line.trim().to_string()).is_err() {
                return;
            }
        }
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut out = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match lines.recv_timeout(left) {
            Ok(line) => out.push(line),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let _ = child.kill();
                panic!("the helper still ran after 60 s: {out:?}");
            }
        }
    }
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("the helper still ran after 60 s: {out:?}");
        }
        sleep(Duration::from_millis(100));
    }
    out
}

fn empty_within_30s(job: &Job) {
    let clock = Instant::now();
    loop {
        let ids = job.process_ids().unwrap();
        if ids.is_empty() {
            return;
        }
        assert!(
            clock.elapsed() < Duration::from_secs(30),
            "the job still holds {ids:?}"
        );
        sleep(Duration::from_millis(100));
    }
}

fn try_commit(bytes: u64) -> bool {
    let mut held: Vec<u8> = Vec::new();
    if held.try_reserve_exact(bytes as usize).is_err() {
        return false;
    }
    held.resize(bytes as usize, 1);
    std::hint::black_box(&held);
    true
}

#[test]
fn job_helper() {
    let Ok(mode) = std::env::var(HELPER_VAR) else {
        return;
    };
    sleep(Duration::from_secs(2));
    // The leading newlines keep each marker on a line of its own beside the harness output.
    if mode == "start" {
        let start = Command::new(system32().join("PING.EXE"))
            .args(["-n", "600", "127.0.0.1"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match start {
            Ok(mut ping) => {
                let _ = ping.kill();
                println!("\nstart=ok");
            }
            Err(_) => println!("\nstart=refused"),
        }
    }
    if try_commit(512 * MIB) {
        println!("\nmemory=committed");
        if mode == "commit" {
            sleep(Duration::from_secs(600));
        }
    } else {
        println!("\nmemory=refused");
    }
}

#[test]
fn job_limits_memory_on_windows() {
    let job = Job::kill_on_close().unwrap();
    job.limit_memory(256 * MIB).unwrap();
    let mut child = helper("commit");
    job.assign(child.id()).unwrap();
    let lines = lines_until_exit(&mut child);
    assert!(!lines.iter().any(|l| l == "memory=committed"), "{lines:?}");
    empty_within_30s(&job);
}

#[test]
fn job_limits_processes_on_windows() {
    let job = Job::kill_on_close().unwrap();
    job.limit_active_processes(1).unwrap();
    let mut child = helper("start");
    job.assign(child.id()).unwrap();
    let lines = lines_until_exit(&mut child);
    assert!(lines.iter().any(|l| l == "start=refused"), "{lines:?}");
    assert!(lines.iter().any(|l| l == "memory=committed"), "{lines:?}");

    let both = Job::kill_on_close().unwrap();
    both.limit_active_processes(1).unwrap();
    both.limit_memory(256 * MIB).unwrap();
    let mut child = helper("start");
    both.assign(child.id()).unwrap();
    let lines = lines_until_exit(&mut child);
    assert!(
        lines.iter().any(|l| l == "start=refused"),
        "the process limit is kept: {lines:?}"
    );
    assert!(
        lines.iter().any(|l| l == "memory=refused"),
        "the memory limit is set: {lines:?}"
    );
    empty_within_30s(&both);
}
