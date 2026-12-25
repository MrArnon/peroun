use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::ensure::REDIRECTING_VARS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub timeout: Duration,
    pub max_output: usize,
}

pub const DEFAULT_LIMITS: Limits = Limits {
    timeout: Duration::from_secs(10),
    max_output: 32 * 1024 * 1024,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitError {
    NotFound,
    TimedOut,
    TooLarge,
    Failed(String),
}

impl std::fmt::Display for GitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GitError::NotFound => f.write_str(crate::NO_GIT),
            GitError::TimedOut => f.write_str("git did not answer in time"),
            GitError::TooLarge => f.write_str("git printed more than Peroun reads"),
            GitError::Failed(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for GitError {}

const STDERR_KEPT: u64 = 64 * 1024;
const REASON_MAX_BYTES: usize = 200;

enum Output {
    Done(Vec<u8>),
    Overflow,
}

/// Runs git with the repository's own programs (fsmonitor, prompts) switched off, killing it
/// when it runs past `limits.timeout` and giving up once it prints more than `limits.max_output`.
pub fn run_git(git: &Path, dir: &Path, args: &[&str], limits: Limits) -> Result<Vec<u8>, GitError> {
    let mut cmd = Command::new(git);
    cmd.args([
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.quotepath=off",
        "-C",
    ])
    .arg(dir)
    .args(args)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .env("GIT_OPTIONAL_LOCKS", "0")
    .env("GIT_TERMINAL_PROMPT", "0")
    .env("LC_ALL", "C");
    for var in REDIRECTING_VARS {
        cmd.env_remove(var);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(GitError::NotFound),
        Err(_) => return Err(GitError::Failed("git could not run".to_string())),
    };
    let deadline = Instant::now() + limits.timeout;
    let stdout = read_stdout(child.stdout.take(), limits.max_output);
    let stderr = read_stderr(child.stderr.take());

    let out = match stdout.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(Output::Done(out)) => out,
        Ok(Output::Overflow) => return Err(stop(child, GitError::TooLarge)),
        Err(_) => return Err(stop(child, GitError::TimedOut)),
    };
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            Ok(None) => return Err(stop(child, GitError::TimedOut)),
            Err(_) => {
                return Err(stop(
                    child,
                    GitError::Failed("git could not run".to_string()),
                ));
            }
        }
    };
    if status.success() {
        return Ok(out);
    }
    let left = deadline.saturating_duration_since(Instant::now());
    let err = stderr
        .recv_timeout(left.max(Duration::from_millis(200)))
        .unwrap_or_default();
    Err(GitError::Failed(reason(&err, status.code())))
}

fn stop(mut child: Child, err: GitError) -> GitError {
    let _ = child.kill();
    let _ = child.wait();
    err
}

fn read_stdout(source: Option<impl Read + Send + 'static>, max: usize) -> mpsc::Receiver<Output> {
    let (tx, rx) = mpsc::channel();
    let Some(source) = source else {
        let _ = tx.send(Output::Done(Vec::new()));
        return rx;
    };
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let cap = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
        let read = source.take(cap).read_to_end(&mut buf);
        let _ = tx.send(match read {
            Ok(_) if buf.len() > max => Output::Overflow,
            _ => Output::Done(buf),
        });
    });
    rx
}

fn read_stderr(source: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    if let Some(mut source) = source {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = source.by_ref().take(STDERR_KEPT).read_to_end(&mut buf);
            let _ = std::io::copy(&mut source, &mut std::io::sink());
            let _ = tx.send(buf);
        });
    }
    rx
}

fn reason(stderr: &[u8], code: Option<i32>) -> String {
    let text = String::from_utf8_lossy(stderr);
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let mut clean = String::new();
    for c in line.chars().filter(|&c| !hidden(c)) {
        if clean.len() + c.len_utf8() > REASON_MAX_BYTES {
            break;
        }
        clean.push(c);
    }
    if clean.is_empty() {
        match code {
            Some(code) => format!("git exited with code {code}"),
            None => "git was stopped".to_string(),
        }
    } else {
        clean
    }
}

fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
