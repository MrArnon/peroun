//! Runs one command as an argument list, with no shell, a time limit and an output limit.

use std::fmt;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::command::{CliCommand, hide_userinfo};
use crate::text::{clean, clean_line};

pub const STDOUT_LIMIT: usize = 32 * 1024 * 1024;
pub const STDERR_LIMIT: usize = 64 * 1024;

const ERROR_LINE_LIMIT: usize = 300;
const POLL: Duration = Duration::from_millis(10);

#[derive(Clone, PartialEq, Eq)]
pub struct RunSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env_set: Vec<(String, String)>,
    pub env_remove: Vec<String>,
    pub timeout: Duration,
    pub stdout_limit: usize,
    /// Written to the child, then closed; `None` gives the child a null stdin.
    pub stdin: Option<Vec<u8>>,
}

impl fmt::Debug for RunSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let env_names: Vec<&str> = self.env_set.iter().map(|(k, _)| k.as_str()).collect();
        let args: Vec<String> = crate::mcp::redact_args(&self.args)
            .iter()
            .map(|a| hide_userinfo(a))
            .collect();
        f.debug_struct("RunSpec")
            .field("program", &self.program)
            .field("args", &args)
            .field("cwd", &self.cwd)
            .field("env_set", &env_names)
            .field("env_remove", &self.env_remove)
            .field("timeout", &self.timeout)
            .field("stdout_limit", &self.stdout_limit)
            .field(
                "stdin",
                &self.stdin.as_ref().map(|b| format!("<{} bytes>", b.len())),
            )
            .finish()
    }
}

pub fn spec_for(cmd: &CliCommand, program: &Path, cwd: &Path) -> RunSpec {
    RunSpec {
        program: program.to_path_buf(),
        args: cmd.args(),
        cwd: cwd.to_path_buf(),
        env_set: [
            ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
            ("NO_COLOR", "1"),
            ("TERM", "dumb"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect(),
        env_remove: peroun_paths::NESTED_SESSION_VARS
            .iter()
            .map(|s| s.to_string())
            .collect(),
        timeout: cmd.timeout(),
        stdout_limit: STDOUT_LIMIT,
        stdin: cmd.stdin(),
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Output {
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: String,
    pub stderr_truncated: bool,
}

impl fmt::Debug for Output {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Output")
            .field("code", &self.code)
            .field("stdout", &format_args!("<{} bytes>", self.stdout.len()))
            .field("stderr", &format_args!("<{} bytes>", self.stderr.len()))
            .field("stderr_truncated", &self.stderr_truncated)
            .finish()
    }
}

impl Output {
    pub fn success(&self) -> bool {
        self.code == Some(0)
    }

    pub fn first_error_line(&self) -> Option<String> {
        self.stderr
            .lines()
            .map(|line| clean_line(&crate::mcp::redact_detail(line), ERROR_LINE_LIMIT))
            .find(|line| !line.is_empty())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    NotFound,
    Timeout(Duration),
    TooLarge,
    Spawn,
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::NotFound => f.write_str("The agent's command-line tool was not found"),
            RunError::Timeout(limit) => {
                let secs = limit.as_secs() + u64::from(limit.subsec_nanos() > 0);
                write!(f, "Timed out after {secs} seconds")
            }
            RunError::TooLarge => f.write_str("The output was too large"),
            RunError::Spawn => f.write_str("Could not start the agent's command-line tool"),
        }
    }
}

impl std::error::Error for RunError {}

enum Stream {
    Stdout(Vec<u8>),
    StdoutTooLarge,
    Stderr(Vec<u8>, bool),
}

pub fn run(spec: &RunSpec) -> Result<Output, RunError> {
    if !spec.cwd.is_dir() {
        return Err(RunError::Spawn);
    }
    // A `.cmd` shim runs through cmd.exe; std escapes batch arguments or refuses unsafe ones
    // (a spawn error), and ids and names are validated free of metacharacters.
    let mut command = Command::new(&spec.program);
    command
        .args(&spec.args)
        .current_dir(&spec.cwd)
        .stdin(if spec.stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    platform::remove_env(&mut command, &spec.env_remove);
    command.envs(spec.env_set.iter().map(|(k, v)| (k, v)));
    platform::configure(&mut command);

    let mut child = command.spawn().map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => RunError::NotFound,
        _ => RunError::Spawn,
    })?;
    let deadline = Instant::now() + spec.timeout;

    let (tx, rx) = mpsc::channel();
    let pipes = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let (Some(stdout), Some(stderr)) = (pipes.1, pipes.2) else {
        kill(&mut child);
        return Err(RunError::Spawn);
    };
    if let (Some(mut pipe), Some(bytes)) = (pipes.0, spec.stdin.clone()) {
        thread::spawn(move || {
            let _ = pipe.write_all(&bytes);
        });
    }
    read_stdout(stdout, spec.stdout_limit, tx.clone());
    read_stderr(stderr, tx);

    match wait(&mut child, &rx, deadline) {
        Waited::Done(status, stdout, (stderr, stderr_truncated)) => {
            let stderr = clean(&String::from_utf8_lossy(&stderr), STDERR_LIMIT);
            Ok(Output {
                code: status.code(),
                stdout,
                stderr,
                stderr_truncated,
            })
        }
        Waited::TooLarge => {
            kill(&mut child);
            Err(RunError::TooLarge)
        }
        Waited::TimedOut => {
            kill(&mut child);
            Err(RunError::Timeout(spec.timeout))
        }
        Waited::Failed => {
            kill(&mut child);
            Err(RunError::Spawn)
        }
    }
}

enum Waited {
    Done(ExitStatus, Vec<u8>, (Vec<u8>, bool)),
    TooLarge,
    TimedOut,
    Failed,
}

fn wait(child: &mut Child, rx: &Receiver<Stream>, deadline: Instant) -> Waited {
    let mut status = None;
    let mut stdout = None;
    let mut stderr = None;
    loop {
        if status.is_none() {
            match child.try_wait() {
                Ok(s) => status = s,
                Err(_) => return Waited::Failed,
            }
        }
        match (status, stdout, stderr) {
            (Some(s), Some(out), Some(err)) => return Waited::Done(s, out, err),
            (s, out, err) => (status, stdout, stderr) = (s, out, err),
        }
        let now = Instant::now();
        if now >= deadline {
            return Waited::TimedOut;
        }
        match rx.recv_timeout(POLL.min(deadline - now)) {
            Ok(Stream::Stdout(bytes)) => stdout = Some(bytes),
            Ok(Stream::StdoutTooLarge) => return Waited::TooLarge,
            Ok(Stream::Stderr(bytes, truncated)) => stderr = Some((bytes, truncated)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => thread::sleep(POLL.min(deadline - now)),
        }
    }
}

fn read_stdout(mut pipe: ChildStdout, limit: usize, tx: Sender<Stream>) {
    thread::spawn(move || {
        let mut kept = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match pipe.read(&mut buf) {
                Ok(0) => break,
                Ok(n) if kept.len() + n > limit => {
                    let _ = tx.send(Stream::StdoutTooLarge);
                    return;
                }
                Ok(n) => kept.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        let _ = tx.send(Stream::Stdout(kept));
    });
}

fn read_stderr(mut pipe: ChildStderr, tx: Sender<Stream>) {
    thread::spawn(move || {
        let mut kept = Vec::new();
        let mut truncated = false;
        let mut buf = vec![0u8; 16 * 1024];
        loop {
            match pipe.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let room = STDERR_LIMIT - kept.len();
                    kept.extend_from_slice(&buf[..n.min(room)]);
                    truncated |= n > room;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        let _ = tx.send(Stream::Stderr(kept, truncated));
    });
}

fn kill(child: &mut Child) {
    platform::kill_tree(child);
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(unix)]
mod platform {
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};

    use nix::sys::signal::{Signal, killpg};
    use nix::unistd::Pid;

    pub fn remove_env(command: &mut Command, names: &[String]) {
        for name in names {
            command.env_remove(name);
        }
    }

    pub fn configure(command: &mut Command) {
        command.process_group(0);
    }

    pub fn kill_tree(child: &Child) {
        if let Ok(pid) = i32::try_from(child.id()) {
            let _ = killpg(Pid::from_raw(pid), Signal::SIGKILL);
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn remove_env(command: &mut Command, names: &[String]) {
        for (key, _) in std::env::vars_os() {
            let key = key.to_string_lossy();
            if names.iter().any(|n| n.eq_ignore_ascii_case(&key)) {
                command.env_remove(key.as_ref());
            }
        }
    }

    pub fn configure(command: &mut Command) {
        command.creation_flags(CREATE_NO_WINDOW);
    }

    pub fn kill_tree(child: &Child) {
        let _ = Command::new(super::taskkill_path(std::env::var_os("SystemRoot")))
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
}

/// A full path, so a taskkill.exe in the working folder or on PATH is never run.
#[cfg(any(windows, test))]
fn taskkill_path(system_root: Option<std::ffi::OsString>) -> PathBuf {
    system_root
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("System32")
        .join("taskkill.exe")
}

#[cfg(test)]
mod tests {
    use super::taskkill_path;
    use std::path::PathBuf;

    #[test]
    fn taskkill_path_needs_an_absolute_system_root() {
        let fallback = PathBuf::from(r"C:\Windows")
            .join("System32")
            .join("taskkill.exe");
        for relative in [
            None,
            Some(""),
            Some("Windows"),
            Some("C:"),
            Some(r"Windows\x"),
        ] {
            assert_eq!(
                taskkill_path(relative.map(Into::into)),
                fallback,
                "{relative:?}"
            );
        }
        let absolute = if cfg!(windows) { r"D:\Win" } else { "/win" };
        assert_eq!(
            taskkill_path(Some(absolute.into())),
            PathBuf::from(absolute)
                .join("System32")
                .join("taskkill.exe")
        );
    }
}
