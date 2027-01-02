//! Running one git step that changes the repository: by argument list, timed, stoppable.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use process_wrap::std::{ChildWrapper, CommandWrap};

use crate::ensure::{REDIRECTING_VARS, plain};
use crate::run::{DEFAULT_LIMITS, GitError, run_git};

pub const STEP_TIME: Duration = Duration::from_secs(120);
pub const LONG_STEP_TIME: Duration = Duration::from_secs(600);
pub const STEP_OUTPUT_MAX: usize = 131_072;

const POLL: Duration = Duration::from_millis(10);
// After git ends, a program it left behind may still hold the pipe open.
const DRAIN_TIME: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StepOutput {
    pub success: bool,
    pub output: String,
    pub timed_out: bool,
    pub cancelled: bool,
    pub lock_left: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct StepCancel(Arc<AtomicBool>);

impl StepCancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    /// Whether both are the same cancel, not just equal in state.
    pub fn is_same(&self, other: &StepCancel) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Where git keeps the index lock of the repository at `top`.
pub fn lock_path(git: &Path, top: &Path) -> Option<PathBuf> {
    let args = ["rev-parse", "--git-path", "index.lock"];
    let out = run_git(git, top, &args, DEFAULT_LIMITS).ok()?;
    let text = String::from_utf8_lossy(&out);
    let line = text.lines().next()?.trim_end_matches('\r');
    (!line.is_empty()).then(|| top.join(line))
}

fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookStep {
    Commit,
    Push,
    Switch,
}

impl HookStep {
    pub fn hooks(self) -> &'static [&'static str] {
        match self {
            HookStep::Commit => &[
                "pre-commit",
                "prepare-commit-msg",
                "commit-msg",
                "post-commit",
            ],
            HookStep::Push => &["pre-push"],
            HookStep::Switch => &["post-checkout"],
        }
    }
}

/// The step's hooks git would run, from the folder `git rev-parse --git-path hooks` names.
pub fn hooks_present(git: &Path, top: &Path, step: HookStep) -> Vec<String> {
    let Ok(out) = run_git(
        git,
        top,
        &["rev-parse", "--git-path", "hooks"],
        DEFAULT_LIMITS,
    ) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out);
    let Some(line) = text.lines().next().map(|l| l.trim_end_matches('\r')) else {
        return Vec::new();
    };
    if line.is_empty() {
        return Vec::new();
    }
    let folder = top.join(line);
    step.hooks()
        .iter()
        .filter(|name| runnable(&folder.join(name)))
        .map(|name| name.to_string())
        .collect()
}

#[cfg(unix)]
fn runnable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

// Git for Windows runs a hook of that name through its own shell.
#[cfg(not(unix))]
fn runnable(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file())
}

fn could_not_run() -> GitError {
    GitError::Failed("git could not run".to_string())
}
/// Runs git in `top` with `args`, its output and errors read together in the order printed.
/// Past `time`, or once `cancel` is set, git and every program it started are ended.
pub fn run_step(
    git: &Path,
    top: &Path,
    args: &[&str],
    input: Option<&[u8]>,
    time: Duration,
    network: bool,
    cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    if cancel.is_cancelled() {
        return Ok(StepOutput {
            cancelled: true,
            ..StepOutput::default()
        });
    }
    let (reader, writer) = std::io::pipe().map_err(|_| could_not_run())?;
    let writer_err = writer.try_clone().map_err(|_| could_not_run())?;
    let mut cmd = Command::new(git);
    cmd.args(["--no-pager", "-c", "core.fsmonitor=false"])
        .args(["-c", "core.quotepath=off", "-C"])
        .arg(plain(top.to_path_buf()))
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(writer)
        .stderr(writer_err)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_MERGE_AUTOEDIT", "no")
        .env("GIT_EDITOR", "true")
        .env("LC_ALL", "C")
        .env_remove("GIT_OPTIONAL_LOCKS");
    for var in REDIRECTING_VARS {
        cmd.env_remove(var);
    }
    let waited = peroun_paths::shell::use_programs_path_until(
        &mut cmd,
        crate::run::LOGIN_PATH_WAIT,
        &|| cancel.is_cancelled(),
    );
    if !waited || cancel.is_cancelled() {
        return Ok(StepOutput {
            cancelled: true,
            ..StepOutput::default()
        });
    }
    let lock = lock_path(git, top);
    let lock_before = lock.as_deref().is_some_and(exists);
    if network {
        cmd.env("SSH_ASKPASS_REQUIRE", "never");
    }
    // The command holds the pipe's writing ends; they close with it once git has them.
    let mut child = match spawn(cmd) {
        Ok(child) => child,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(GitError::NotFound),
        Err(_) => return Err(could_not_run()),
    };
    if let (Some(input), Some(mut stdin)) = (input, child.stdin().take()) {
        let input = input.to_vec();
        std::thread::spawn(move || {
            let _ = stdin.write_all(&input);
        });
    }
    let (read, done) = read_all(reader);
    let deadline = Instant::now().checked_add(time);
    let (mut timed_out, mut cancelled) = (false, false);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(_) => {
                end(child.as_mut());
                break None;
            }
        }
        cancelled = cancel.is_cancelled();
        timed_out = !cancelled && deadline.is_some_and(|d| Instant::now() >= d);
        if cancelled || timed_out {
            end(child.as_mut());
            break None;
        }
        std::thread::sleep(POLL);
    };
    let _ = done.recv_timeout(DRAIN_TIME);
    let raw = read.lock().map(|r| r.clone()).unwrap_or_default();
    let lock_left = lock
        .filter(|p| (timed_out || cancelled) && !lock_before && exists(p))
        .map(|p| plain(p).to_string_lossy().into_owned());
    Ok(StepOutput {
        success: status.is_some_and(|s| s.success()),
        output: shown(&raw),
        timed_out,
        cancelled,
        lock_left,
    })
}
#[cfg(unix)]
fn spawn(cmd: Command) -> std::io::Result<Box<dyn ChildWrapper>> {
    let mut wrap = CommandWrap::from(cmd);
    wrap.wrap(process_wrap::std::ProcessSession);
    wrap.spawn()
}

#[cfg(windows)]
fn spawn(cmd: Command) -> std::io::Result<Box<dyn ChildWrapper>> {
    use std::os::windows::process::CommandExt;
    const CREATE_SUSPENDED: u32 = 0x0000_0004;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut wrap = CommandWrap::from(cmd);
    wrap.wrap(process_wrap::std::JobObject);
    wrap.spawn_with(|command| {
        command.creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW);
        command.spawn()
    })
}

fn end(child: &mut dyn ChildWrapper) {
    let _ = child.start_kill();
    let _ = child.wait();
}

// A bounded tail of what was read; the cut to STEP_OUTPUT_MAX comes after colour codes go.
fn read_all(mut source: impl Read + Send + 'static) -> (Arc<Mutex<Vec<u8>>>, mpsc::Receiver<()>) {
    let kept = Arc::new(Mutex::new(Vec::new()));
    let (tx, rx) = mpsc::channel();
    let into = Arc::clone(&kept);
    std::thread::spawn(move || {
        let mut chunk = [0u8; 16 * 1024];
        while let Ok(n @ 1..) = source.read(&mut chunk) {
            if let Ok(mut buf) = into.lock() {
                buf.extend_from_slice(&chunk[..n]);
                if buf.len() > STEP_OUTPUT_MAX * 4 {
                    let cut = buf.len() - STEP_OUTPUT_MAX * 2;
                    buf.drain(..cut);
                }
            }
        }
        let _ = tx.send(());
    });
    (kept, rx)
}

/// `raw` without colour codes, its last [`STEP_OUTPUT_MAX`] bytes, as text.
pub(crate) fn shown(raw: &[u8]) -> String {
    let clean = strip_colour(raw);
    let mut start = clean.len().saturating_sub(STEP_OUTPUT_MAX);
    while start > 0 && start < clean.len() && (clean[start] & 0xC0) == 0x80 {
        start += 1;
    }
    String::from_utf8_lossy(&clean[start..]).into_owned()
}

fn strip_colour(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == 0x1b && raw.get(i + 1) == Some(&b'[') {
            let mut j = i + 2;
            while j < raw.len() && (0x20..=0x3f).contains(&raw[j]) {
                j += 1;
            }
            if j < raw.len() && (0x40..=0x7e).contains(&raw[j]) {
                i = j + 1;
                continue;
            }
        }
        out.push(raw[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_codes_are_removed() {
        assert_eq!(shown(b"\x1b[31mred\x1b[m plain\x1b[1;32m"), "red plain");
    }

    #[test]
    fn the_end_is_kept_on_a_character_boundary() {
        let mut raw = vec![b'a'; STEP_OUTPUT_MAX];
        raw.extend_from_slice("é".as_bytes());
        let out = shown(&raw);
        assert!(out.ends_with('é') && out.len() <= STEP_OUTPUT_MAX);
    }

    #[test]
    fn a_cancel_set_before_starts_no_git() {
        let cancel = StepCancel::default();
        cancel.cancel();
        let missing = Path::new("/nonexistent-fake-dir/fake-git");
        let out = run_step(
            missing,
            Path::new("."),
            &["status"],
            None,
            POLL,
            false,
            &cancel,
        )
        .expect("answered without running");
        assert!(out.cancelled && !out.success);
    }
}
