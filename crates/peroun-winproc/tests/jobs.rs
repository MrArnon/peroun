#![cfg(windows)]

use std::fs;
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use peroun_winproc::{Job, Started, started};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
const HELPER_VAR: &str = "PEROUN_WINPROC_HELPER";
const KEEP_VAR: &str = "PEROUN_WINPROC_KEEP";
const WAIT_TWO_SECONDS: &str = "@PING.EXE -n 3 127.0.0.1 >nul";
const POLL: Duration = Duration::from_millis(100);

fn system32() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("System32")
}

fn ping_600() -> Command {
    let mut command = Command::new(system32().join("PING.EXE"));
    command
        .args(["-n", "600", "127.0.0.1"])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("peroun-winproc-{name}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn path(&self, file: &str) -> PathBuf {
        self.0.join(file)
    }

    fn write(&self, file: &str, text: &str) -> PathBuf {
        let path = self.path(file);
        fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read_pid_now(file: &Path) -> Option<u32> {
    fs::read_to_string(file)
        .ok()?
        .trim_matches(|c| matches!(c, '\r' | '\n' | ' '))
        .parse()
        .ok()
}

fn read_pid(file: &Path) -> u32 {
    let clock = Instant::now();
    loop {
        if let Some(pid) = read_pid_now(file) {
            return pid;
        }
        assert!(
            clock.elapsed() < Duration::from_secs(30),
            "no pid in {} within 30 s",
            file.display()
        );
        sleep(POLL);
    }
}

fn gone_within_30s(pid: u32, before: Started) {
    let clock = Instant::now();
    loop {
        match started(pid) {
            Started::Gone => return,
            now @ Started::At(_) if now != before => return,
            _ => {}
        }
        assert!(
            clock.elapsed() < Duration::from_secs(30),
            "process {pid} is still running after 30 s"
        );
        sleep(POLL);
    }
}

fn with_start_times(pids: &[u32]) -> Vec<(u32, Started)> {
    pids.iter().map(|&pid| (pid, started(pid))).collect()
}

fn all_gone_within_30s(watched: &[(u32, Started)]) {
    for &(pid, before) in watched {
        gone_within_30s(pid, before);
    }
}

/// Ends what a failing test started, so a red run leaves no processes behind.
#[derive(Default)]
struct Reap {
    pids: Vec<u32>,
    pid_files: Vec<PathBuf>,
}

impl Reap {
    fn pid(&mut self, pid: u32) {
        self.pids.push(pid);
    }

    fn pid_file(&mut self, file: &Path) {
        self.pid_files.push(file.to_path_buf());
    }
}

impl Drop for Reap {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return;
        }
        let from_files = self
            .pid_files
            .iter()
            .map(PathBuf::as_path)
            .filter_map(read_pid_now);
        for pid in self.pids.iter().copied().chain(from_files) {
            let _ = Command::new(system32().join("taskkill.exe"))
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

/// Writes the lines, CRLF-separated, to a `.cmd` file and runs it with `cmd.exe /d /c`.
fn run_script(scratch: &Scratch, lines: &[&str]) -> Child {
    let mut text = lines.join("\r\n");
    text.push_str("\r\n");
    let script = scratch.write("script.cmd", &text);
    Command::new(system32().join("cmd.exe"))
        .args(["/d", "/c"])
        .arg(script)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

fn powershell_grandchild(pid_file: &Path) -> String {
    format!(
        r#""%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "Set-Content -Path '{}' -Value $PID; Start-Sleep -Seconds 600""#,
        pid_file.display()
    )
}

fn node() -> Command {
    let mut command = Command::new("node");
    command
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn node_on_path() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is set");
    std::env::split_paths(&path)
        .map(|dir| dir.join("node.exe"))
        .find(|candidate| candidate.is_file())
        .expect("node.exe is on PATH")
}

fn forward_slashes(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

fn marker(output: &[u8], key: &str) -> Option<String> {
    String::from_utf8_lossy(output)
        .lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix(key).map(str::to_string))
}

/// Reads lines as they come: a kept grandchild can hold the pipe open after the child exits.
fn marker_within_60s(child: &mut Child, key: &str) -> (String, Option<String>) {
    let stdout = child.stdout.take().expect("stdout is piped");
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { return };
            if send.send(line).is_err() {
                return;
            }
        }
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut text = String::new();
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        let Ok(line) = lines.recv_timeout(left) else {
            break;
        };
        text.push_str(&line);
        text.push('\n');
        if let Some(value) = line.trim().strip_prefix(key) {
            return (text, Some(value.to_string()));
        }
    }
    (text, None)
}

fn helper(exe: &Path) -> Command {
    let mut command = Command::new(exe);
    command
        .args(["--exact", "breakaway_helper", "--nocapture"])
        .env(HELPER_VAR, "breakaway")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    command
}

#[test]
fn children_join_the_job() {
    let scratch = Scratch::new("join");
    let pid_file = scratch.path("grandchild.pid");
    let mut reap = Reap::default();
    reap.pid_file(&pid_file);
    let job = Job::kill_on_close().unwrap();
    let mut child = run_script(
        &scratch,
        &[WAIT_TWO_SECONDS, &powershell_grandchild(&pid_file)],
    );
    reap.pid(child.id());
    job.assign(child.id()).unwrap();

    let grandchild = read_pid(&pid_file);
    let ids = job.process_ids().unwrap();
    job.terminate().unwrap();
    let _ = child.wait();

    assert!(ids.contains(&child.id()), "child {} in {ids:?}", child.id());
    assert!(
        ids.contains(&grandchild),
        "grandchild {grandchild} in {ids:?}"
    );
}

#[test]
fn terminating_a_job_ends_child_and_grandchild() {
    let scratch = Scratch::new("terminate");
    let pid_file = scratch.path("grandchild.pid");
    let mut reap = Reap::default();
    reap.pid_file(&pid_file);
    let job = Job::kill_on_close().unwrap();
    let mut child = run_script(
        &scratch,
        &[WAIT_TWO_SECONDS, &powershell_grandchild(&pid_file)],
    );
    reap.pid(child.id());
    job.assign(child.id()).unwrap();

    let grandchild = read_pid(&pid_file);
    let kept = with_start_times(&job.process_ids().unwrap());
    let watched = with_start_times(&[child.id(), grandchild]);
    job.terminate().unwrap();

    all_gone_within_30s(&watched);
    assert_eq!(child.wait().unwrap().code(), Some(1));
    all_gone_within_30s(&kept);
}

#[test]
fn dropping_a_job_ends_what_is_left() {
    let scratch = Scratch::new("drop");
    let pid_file = scratch.path("grandchild.pid");
    let mut reap = Reap::default();
    reap.pid_file(&pid_file);
    let job = Job::kill_on_close().unwrap();
    let in_background = format!("start \"\" /b {}", powershell_grandchild(&pid_file));
    let mut child = run_script(&scratch, &[WAIT_TWO_SECONDS, &in_background, "exit 0"]);
    reap.pid(child.id());
    job.assign(child.id()).unwrap();

    assert_eq!(child.wait().unwrap().code(), Some(0));
    let grandchild = read_pid(&pid_file);
    let ids = job.process_ids().unwrap();
    assert!(
        ids.contains(&grandchild),
        "grandchild {grandchild} in {ids:?}"
    );
    assert!(matches!(started(grandchild), Started::At(_)));
    sleep(Duration::from_secs(1));
    assert!(matches!(started(grandchild), Started::At(_)));

    let kept = with_start_times(&job.process_ids().unwrap());
    let watched = with_start_times(&[grandchild]);
    drop(job);

    all_gone_within_30s(&watched);
    all_gone_within_30s(&kept);
}

#[test]
fn breakaway_helper() {
    if std::env::var(HELPER_VAR).as_deref() != Ok("breakaway") {
        return;
    }
    sleep(Duration::from_secs(2));
    let start = Command::new(system32().join("PING.EXE"))
        .args(["-n", "600", "127.0.0.1"])
        .creation_flags(CREATE_BREAKAWAY_FROM_JOB | CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    // The leading newline keeps the marker on a line of its own beside the harness output.
    match start {
        Err(err) => match err.raw_os_error() {
            Some(code) => println!("\nrefused={code}"),
            None => println!("\nrefused={err}"),
        },
        Ok(ping) => {
            let pid = ping.id();
            println!("\npid={pid}");
            if std::env::var_os(KEEP_VAR).is_none() {
                let _ = Command::new(system32().join("taskkill.exe"))
                    .args(["/PID", &pid.to_string(), "/F"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
    }
}

#[test]
fn breaking_away_is_refused() {
    let mut reap = Reap::default();
    let job = Job::kill_on_close().unwrap();
    let child = helper(&std::env::current_exe().unwrap())
        .env_remove(KEEP_VAR)
        .spawn()
        .unwrap();
    reap.pid(child.id());
    job.assign(child.id()).unwrap();

    let output = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        marker(&output.stdout, "refused=").as_deref(),
        Some("5"),
        "{text}"
    );
}

#[test]
fn breaking_away_under_node_stays_in_the_job() {
    let scratch = Scratch::new("node-breakaway");
    let parent = scratch.write(
        "parent.js",
        r#"const { spawnSync } = require("node:child_process");
setTimeout(() => {
  const run = spawnSync(process.argv[2], ["--exact", "breakaway_helper", "--nocapture"], {
    windowsHide: true,
    stdio: "inherit",
  });
  process.exit(run.status ?? 1);
}, 2000);
"#,
    );
    let mut reap = Reap::default();
    let job = Job::kill_on_close().unwrap();
    let mut child = node()
        .arg(&parent)
        .arg(std::env::current_exe().unwrap())
        .env(HELPER_VAR, "breakaway")
        .env(KEEP_VAR, "1")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    reap.pid(child.id());
    job.assign(child.id()).unwrap();

    let (text, found) = marker_within_60s(&mut child, "pid=");
    let ping: u32 = found
        .and_then(|pid| pid.parse().ok())
        .unwrap_or_else(|| panic!("no pid line in {text}"));
    reap.pid(ping);
    let ids = job.process_ids().unwrap();
    assert!(ids.contains(&ping), "ping {ping} in {ids:?}");
    let watched = with_start_times(&[ping]);
    job.terminate().unwrap();
    all_gone_within_30s(&watched);
    let _ = child.wait();
}

#[test]
fn assigning_a_gone_pid_fails() {
    let job = Job::kill_on_close().unwrap();
    let err = job.assign(0xFFFF_FFFC).unwrap_err();
    assert!(err.to_string().starts_with("OpenProcess"), "{err}");
}

#[test]
fn a_process_in_another_job_can_join() {
    let mut reap = Reap::default();
    let first = Job::kill_on_close().unwrap();
    let second = Job::kill_on_close().unwrap();
    let mut child = ping_600().spawn().unwrap();
    reap.pid(child.id());
    first.assign(child.id()).unwrap();
    second.assign(child.id()).unwrap();

    let watched = with_start_times(&[child.id()]);
    second.terminate().unwrap();
    all_gone_within_30s(&watched);
    let _ = child.wait();
}

#[test]
fn a_long_process_list_is_read() {
    let mut reap = Reap::default();
    let job = Job::kill_on_close().unwrap();
    let mut children = Vec::new();
    for _ in 0..70 {
        let child = ping_600().spawn().unwrap();
        reap.pid(child.id());
        job.assign(child.id()).unwrap();
        children.push(child);
    }

    let ids = job.process_ids().unwrap();
    let pids: Vec<u32> = children.iter().map(Child::id).collect();
    let missing: Vec<u32> = pids.iter().copied().filter(|p| !ids.contains(p)).collect();
    assert!(
        missing.is_empty(),
        "{missing:?} not in the {} listed",
        ids.len()
    );

    let watched = with_start_times(&pids);
    job.terminate().unwrap();
    all_gone_within_30s(&watched);
    for mut child in children {
        let _ = child.wait();
    }
}

#[test]
fn a_node_grandchild_stays_in_the_job() {
    let scratch = Scratch::new("node-grandchild");
    let outer = scratch.write(
        "outer.js",
        r#"const { spawnSync } = require("node:child_process");
const path = require("node:path");
setTimeout(() => {
  spawnSync(process.execPath, [path.join(__dirname, "inner.js"), process.argv[2]], {
    windowsHide: true,
    stdio: "ignore",
  });
}, 2000);
"#,
    );
    scratch.write(
        "inner.js",
        r#"const { spawn } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const ping = spawn(
  path.join(process.env.SystemRoot, "System32", "PING.EXE"),
  ["-n", "600", "127.0.0.1"],
  { detached: true, windowsHide: true, stdio: "ignore" },
);
ping.unref();
fs.writeFileSync(process.argv[2], String(ping.pid));
"#,
    );
    let pid_file = scratch.path("ping.pid");
    let mut reap = Reap::default();
    reap.pid_file(&pid_file);
    let job = Job::kill_on_close().unwrap();
    let mut child = node().arg(&outer).arg(&pid_file).spawn().unwrap();
    reap.pid(child.id());
    job.assign(child.id()).unwrap();

    let ping = read_pid(&pid_file);
    let ids = job.process_ids().unwrap();
    assert!(ids.contains(&ping), "ping {ping} in {ids:?}");
    let watched = with_start_times(&[ping]);
    job.terminate().unwrap();
    all_gone_within_30s(&watched);
    let _ = child.wait();
}

fn versions_within_60s(file: &Path) {
    let clock = Instant::now();
    loop {
        let text = fs::read_to_string(file).unwrap_or_default();
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let git = lines.iter().any(|l| l.starts_with("git version"));
        let node = lines.iter().any(|l| l.starts_with('v'));
        if git && node {
            return;
        }
        assert!(
            clock.elapsed() < Duration::from_secs(60),
            "{} holds {text:?} after 60 s",
            file.display()
        );
        sleep(POLL);
    }
}

#[test]
fn git_bash_starts_programs_in_the_job() {
    let bash = Path::new(r"C:\Program Files\Git\bin\bash.exe");
    if !bash.is_file() {
        println!("no Git Bash; skipped");
        return;
    }
    let node_exe = forward_slashes(&node_on_path());
    let scratch = Scratch::new("git-bash");
    let command_for = |file: &Path| {
        let file = forward_slashes(file);
        format!("git --version > '{file}'; '{node_exe}' -v >> '{file}'")
    };

    let direct = scratch.path("direct.txt");
    let bash_line = format!("\"{}\" -c \"{}\"", bash.display(), command_for(&direct));
    let mut reap = Reap::default();
    let job = Job::kill_on_close().unwrap();
    let mut child = run_script(&scratch, &[WAIT_TWO_SECONDS, &bash_line]);
    reap.pid(child.id());
    job.assign(child.id()).unwrap();
    versions_within_60s(&direct);
    job.terminate().unwrap();
    let _ = child.wait();

    let under_node = scratch.path("under-node.txt");
    let parent = scratch.write(
        "parent.js",
        r#"const { spawnSync } = require("node:child_process");
setTimeout(() => {
  const run = spawnSync(process.argv[2], ["-c", process.argv[3]], {
    windowsHide: true,
    stdio: "ignore",
  });
  process.exit(run.status ?? 1);
}, 2000);
"#,
    );
    let job = Job::kill_on_close().unwrap();
    let mut child = node()
        .arg(&parent)
        .arg(bash)
        .arg(command_for(&under_node))
        .spawn()
        .unwrap();
    reap.pid(child.id());
    job.assign(child.id()).unwrap();
    versions_within_60s(&under_node);
    job.terminate().unwrap();
    let _ = child.wait();
}
