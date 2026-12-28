#![cfg(windows)]

use std::io::{BufRead, Write};
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use peroun_winproc::{Job, JobLimits, current_job_limits};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const HELPER_VAR: &str = "PEROUN_WINPROC_LIMITS_HELPER";
const MIB: u64 = 1024 * 1024;

/// Only as a child of `seen_in`: prints its job's limits once the parent has put it in the job.
#[test]
fn limits_helper() {
    if std::env::var_os(HELPER_VAR).is_none() {
        return;
    }
    let mut go = String::new();
    std::io::stdin().lock().read_line(&mut go).unwrap();
    // The leading newline keeps the marker on a line of its own beside the harness output.
    println!("\nlimits={:?}", current_job_limits().unwrap());
}

/// The limits a child in `job` reads for itself.
fn seen_in(job: &Job) -> String {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "limits_helper", "--nocapture"])
        .env(HELPER_VAR, "1")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    job.assign(child.id()).unwrap();
    child.stdin.take().unwrap().write_all(b"go\n").unwrap();
    let (send, done) = mpsc::channel();
    std::thread::spawn(move || send.send(child.wait_with_output()));
    // On a timeout the job, closed by the panic, ends the child.
    let out = done
        .recv_timeout(Duration::from_secs(60))
        .expect("the helper still ran after 60 s")
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    stdout
        .lines()
        .find_map(|l| l.trim().strip_prefix("limits="))
        .unwrap_or_else(|| panic!("no limits line in {stdout:?}"))
        .to_string()
}

#[test]
fn a_process_reads_its_jobs_limits() {
    let job = Job::kill_on_close().unwrap();
    job.limit_memory(256 * MIB).unwrap();
    job.limit_active_processes(3).unwrap();
    let expected = JobLimits {
        process_memory: Some(256 * MIB),
        active_processes: Some(3),
    };
    assert_eq!(seen_in(&job), format!("{expected:?}"));
}

#[test]
fn a_job_without_limits_reads_none() {
    let job = Job::kill_on_close().unwrap();
    job.die_on_unhandled_exception().unwrap();
    assert_eq!(seen_in(&job), format!("{:?}", JobLimits::default()));
}

#[test]
fn this_process_reads_its_own_limits() {
    let limits = current_job_limits().unwrap();
    println!("this test runs with {limits:?}");
}
