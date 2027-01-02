use std::path::PathBuf;
use std::time::Duration;

use crate::{Env, Os};

const MARKER: &str = "__PEROUN__";
const MARKER_END: &str = "__";
const VARS_START: &[u8] = b"__PEROUN_ENV__\0";
const VARS_END: &[u8] = b"__PEROUN_ENV_END__";
const LOGIN_START: &[u8] = b"__PEROUN_LOGIN__\0";
const LOGIN_END: &[u8] = b"__PEROUN_LOGIN_END__";
const PATH_START: &[u8] = b"__PEROUN_PATH__\0";
const AGENT_PREFIXES: [&str; 2] = ["ANTHROPIC_", "CLAUDE_CODE_"];

/// The most variables a login environment keeps.
pub const MAX_LOGIN_VARS: usize = 2_000;
/// The most a login environment keeps: `name.len() + 1 + value.len()` over the kept variables.
pub const MAX_LOGIN_ENV_BYTES: usize = 1_048_576;

/// What a login shell adds: its PATH, its `ANTHROPIC_*` and `CLAUDE_CODE_*` variables, and its
/// whole environment for other agents' programs (empty until it is read).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct LoginShell {
    pub path: Vec<PathBuf>,
    pub agent_vars: Vec<(String, String)>,
    pub env: Vec<(String, String)>,
}

// Names only, so a value never reaches a log.
impl std::fmt::Debug for LoginShell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names = |vars: &[(String, String)]| -> Vec<String> {
            vars.iter().map(|(k, _)| k.clone()).collect()
        };
        f.debug_struct("LoginShell")
            .field("path", &self.path)
            .field("agent_vars", &names(&self.agent_vars))
            .field("env", &names(&self.env))
            .finish()
    }
}

fn find(output: &[u8], marker: &[u8]) -> Option<usize> {
    output.windows(marker.len()).position(|w| w == marker)
}

// The PATH the probe printed first, between its marker and a NUL, and the offset past that NUL.
fn framed_path(output: &[u8]) -> Option<(&[u8], usize)> {
    let start = find(output, PATH_START)? + PATH_START.len();
    let len = output[start..].iter().position(|b| *b == 0)?;
    Some((&output[start..start + len], start + len + 1))
}

// Where the agent variables block may start: past the framed PATH, when there is one.
fn after_path(output: &[u8]) -> usize {
    framed_path(output).map_or(0, |(_, end)| end)
}

// Where the `env -0` block may start: past the agent variables, which come before it.
fn after_vars(output: &[u8]) -> usize {
    let from = after_path(output);
    let Some(start) = find(&output[from..], VARS_START).map(|at| from + at) else {
        return from;
    };
    let mut at = start + VARS_START.len();
    for record in output[at..].split(|b| *b == 0) {
        at += record.len() + 1;
        if record == VARS_END {
            return at.min(output.len());
        }
    }
    from
}

/// The PATH a probe printed in its own NUL-framed block, which comes before everything else.
pub fn parse_framed_path(output: &[u8], os: Os) -> Vec<PathBuf> {
    let Some((path, _)) = framed_path(output) else {
        return Vec::new();
    };
    let sep = if os == Os::Windows { ';' } else { ':' };
    String::from_utf8_lossy(path)
        .split(sep)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect()
}

// The probe's `env -0` records and the offset just past their end marker; `None` when the block
// is missing or unfinished.
fn login_records(output: &[u8]) -> Option<(Vec<&[u8]>, usize)> {
    let from = after_vars(output);
    let output = &output[from..];
    let start = output
        .windows(LOGIN_START.len())
        .position(|w| w == LOGIN_START)?
        + LOGIN_START.len();
    let mut records = Vec::new();
    let mut at = start;
    for record in output[start..].split(|b| *b == 0) {
        at += record.len() + 1;
        if record == LOGIN_END {
            return Some((records, from + at.min(output.len())));
        }
        records.push(record);
    }
    None
}

fn valid_env_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// The login shell's variables a probe printed, in order, without nested-session markers or bad
/// names; empty when they pass `MAX_LOGIN_VARS` or `MAX_LOGIN_ENV_BYTES`, or were not all read.
pub fn parse_shell_env(output: &[u8]) -> Vec<(String, String)> {
    let Some((records, _)) = login_records(output) else {
        return Vec::new();
    };
    let mut out: Vec<(String, String)> = Vec::new();
    let mut total = 0usize;
    for record in records {
        let Ok(text) = std::str::from_utf8(record) else {
            continue;
        };
        let Some((name, value)) = text.split_once('=') else {
            continue;
        };
        if !valid_env_name(name) || crate::is_nested_session_var(std::ffi::OsStr::new(name)) {
            continue;
        }
        total += name.len() + 1 + value.len();
        if out.len() == MAX_LOGIN_VARS || total > MAX_LOGIN_ENV_BYTES {
            return Vec::new();
        }
        out.push((name.to_string(), value.to_string()));
    }
    out
}

/// The agent variables a probe printed, in order, without nested-session markers or empty values.
pub fn parse_shell_agent_vars(output: &[u8]) -> Vec<(String, String)> {
    let output = &output[after_path(output)..];
    let Some(start) = output
        .windows(VARS_START.len())
        .position(|w| w == VARS_START)
    else {
        return Vec::new();
    };
    let mut out: Vec<(String, String)> = Vec::new();
    for record in output[start + VARS_START.len()..].split(|b| *b == 0) {
        if record == VARS_END {
            return out;
        }
        let Ok(text) = std::str::from_utf8(record) else {
            continue;
        };
        let Some((name, value)) = text.split_once('=') else {
            continue;
        };
        let value = value.strip_suffix('\n').unwrap_or(value);
        let valid = AGENT_PREFIXES.iter().any(|p| name.starts_with(p))
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && !crate::is_nested_session_var(std::ffi::OsStr::new(name))
            && !value.is_empty();
        if valid && !out.iter().any(|(k, _)| k == name) {
            out.push((name.to_string(), value.to_string()));
        }
    }
    Vec::new()
}

pub fn merge_paths(primary: &[PathBuf], extra: &[PathBuf]) -> Vec<PathBuf> {
    let mut merged: Vec<PathBuf> = Vec::with_capacity(primary.len() + extra.len());
    for p in primary.iter().chain(extra) {
        if !merged.contains(p) {
            merged.push(p.clone());
        }
    }
    merged
}

pub fn parse_shell_path(output: &str, os: Os) -> Vec<PathBuf> {
    let Some(start) = output.rfind(MARKER).map(|i| i + MARKER.len()) else {
        return Vec::new();
    };
    // PATH entries may contain "__", so only the line's trailing marker ends the segment.
    let line = output[start..].lines().next().unwrap_or_default();
    let Some(segment) = line.strip_suffix(MARKER_END) else {
        return Vec::new();
    };
    let sep = if os == Os::Windows { ';' } else { ':' };
    segment
        .split(sep)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect()
}

pub fn login_shell_path(env: &Env, timeout: Duration) -> Option<Vec<PathBuf>> {
    read_login_shell(env, timeout).map(|l| l.path)
}

/// Runs the login shell once, bounded by `timeout`, for its PATH and agent variables.
/// `None` when the shell fails, times out or prints no PATH.
pub fn read_login_shell(env: &Env, timeout: Duration) -> Option<LoginShell> {
    if env.os == Os::Windows {
        return None;
    }
    probe::read(env, timeout)
}

// The probe runs /bin/sh and signals a process group, which only Unix has.
#[cfg(not(unix))]
mod probe {
    use super::LoginShell;
    use crate::Env;
    use std::time::Duration;

    pub(super) fn read(_env: &Env, _timeout: Duration) -> Option<LoginShell> {
        None
    }
}

#[cfg(unix)]
mod probe {
    use super::{LoginShell, parse_framed_path, parse_shell_agent_vars, parse_shell_env};
    use crate::{Env, Os};
    use std::io::Read;
    use std::process::{Child, Command, ExitStatus, Stdio};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    // Runs under /bin/sh whatever the login shell is, passed whole as one single-quoted line so
    // that sh-like, fish, csh and nu login shells all hand it over unchanged; it holds no `'`.
    // The PATH comes first in a NUL-framed block, then the agent variables, then the whole
    // environment, so an environment too large to keep still leaves the PATH and those variables.
    const PROBE: &str = concat!(
        r#"printf "__PEROUN_PATH__\000%s\000" "$PATH"; "#,
        r#"printf "__PEROUN_ENV__"; "#,
        r#"for n in $(env | sed -n -e "s/^\(ANTHROPIC_[A-Za-z0-9_]*\)=.*/\1/p" "#,
        r#"-e "s/^\(CLAUDE_CODE_[A-Za-z0-9_]*\)=.*/\1/p"); do "#,
        r#"printf "\000%s=" "$n"; printenv "$n"; done; "#,
        r#"printf "\000__PEROUN_ENV_END__\000"; "#,
        r#"printf "__PEROUN_LOGIN__\000"; env -0; printf "__PEROUN_LOGIN_END__\000""#,
    );

    // Room for the PATH and the agent variables, each no larger than a kept environment, before
    // the environment itself; whatever follows is read and dropped so the shell exits normally.
    const MAX_OUTPUT: usize = 3 * super::MAX_LOGIN_ENV_BYTES + 64 * 1024;
    const POLL: Duration = Duration::from_millis(10);

    pub(super) fn read(env: &Env, timeout: Duration) -> Option<LoginShell> {
        let shell = match env.vars.get("SHELL") {
            Some(s) if !s.is_empty() => s.as_str(),
            _ if env.os == Os::Macos => "/bin/zsh",
            _ => "/bin/sh",
        };
        let deadline = Instant::now() + timeout;
        let mut command = Command::new(shell);
        command
            .args(["-l", "-c", &format!("exec /bin/sh -c '{PROBE}'")])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command.spawn().ok()?;
        let mut stdout = child.stdout.take()?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(read_head(&mut stdout, MAX_OUTPUT));
        });
        let buf = rx.recv_timeout(remaining(deadline)).ok();
        let status = buf.as_ref().and_then(|_| wait_until(&mut child, deadline));
        match settle(status) {
            Settled::Succeeded => {}
            Settled::Failed => return None,
            Settled::Running => {
                kill_group(&mut child);
                return None;
            }
        }
        let buf = buf?;
        let path = parse_framed_path(&buf, env.os);
        (!path.is_empty()).then(|| LoginShell {
            path,
            agent_vars: parse_shell_agent_vars(&buf),
            env: parse_shell_env(&buf),
        })
    }

    // The first `cap` bytes, then everything else read and dropped until the pipe closes.
    pub(super) fn read_head(reader: &mut impl Read, cap: usize) -> Vec<u8> {
        let mut head = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            match reader.read(&mut chunk) {
                Ok(0) => return head,
                Ok(n) => {
                    let room = cap.saturating_sub(head.len()).min(n);
                    head.extend_from_slice(&chunk[..room]);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return head,
            }
        }
    }

    fn remaining(deadline: Instant) -> Duration {
        deadline.saturating_duration_since(Instant::now())
    }

    #[derive(Debug, PartialEq, Eq)]
    pub(super) enum Settled {
        Succeeded,
        Failed,
        Running,
    }

    // A reaped shell's group id may already belong to another process, so only an unreaped shell
    // is signalled.
    pub(super) fn settle(status: Option<ExitStatus>) -> Settled {
        match status {
            Some(s) if s.success() => Settled::Succeeded,
            Some(_) => Settled::Failed,
            None => Settled::Running,
        }
    }

    fn wait_until(child: &mut Child, deadline: Instant) -> Option<ExitStatus> {
        loop {
            match child.try_wait() {
                Ok(Some(status)) => return Some(status),
                Ok(None) if Instant::now() < deadline => std::thread::sleep(POLL),
                _ => return None,
            }
        }
    }

    // Killing the whole group ends grandchildren that would keep the pipe, and the reader, alive.
    fn kill_group(child: &mut Child) {
        if let Ok(pid) = i32::try_from(child.id()) {
            let _ = nix::sys::signal::killpg(
                nix::unistd::Pid::from_raw(pid),
                nix::sys::signal::Signal::SIGKILL,
            );
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

pub fn with_login_path(env: Env, timeout: Duration) -> Env {
    with_login_shell(env, timeout).0
}

type Remembered = Vec<(Vec<PathBuf>, Vec<(String, String)>)>;

// The last few environments `with_login_shell` read, each beside the PATH it merged, so the
// sidecar can be started with one without probing the shell a second time.
static REMEMBERED: std::sync::Mutex<Remembered> = std::sync::Mutex::new(Vec::new());
const REMEMBERED_LIMIT: usize = 4;

/// The whole environment of the login shell `with_login_shell` read when it returned an `Env`
/// whose PATH is `path`; `None` when it read none (Windows, a failed or timed-out probe).
pub fn login_env_for(path: &[PathBuf]) -> Option<Vec<(String, String)>> {
    let remembered = REMEMBERED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    remembered
        .iter()
        .find(|(p, _)| p == path)
        .map(|(_, env)| env.clone())
}

fn remember(path: &[PathBuf], env: Vec<(String, String)>) {
    let mut remembered = REMEMBERED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    remembered.retain(|(p, _)| p != path);
    if !env.is_empty() {
        remembered.insert(0, (path.to_vec(), env));
        remembered.truncate(REMEMBERED_LIMIT);
    }
}

/// Merges the login shell's PATH into `env` and returns the shell's agent variables; the shell's
/// whole environment is then [`login_env_for`] the merged PATH.
///
/// The launch's read from [`start_programs_path`] is used, waiting for it at most `timeout`, when
/// `env` has the launch's `SHELL`, home, PATH and system and that read succeeded; otherwise the
/// shell is read afresh.
pub fn with_login_shell(env: Env, timeout: Duration) -> (Env, Vec<(String, String)>) {
    let login = match kept_login(&env, timeout) {
        Some(kept) => kept,
        None => read_login_shell(&env, timeout),
    };
    merged_with(env, login)
}

/// [`with_login_shell`] that always runs the shell again.
pub fn with_fresh_login_shell(env: Env, timeout: Duration) -> (Env, Vec<(String, String)>) {
    let login = read_login_shell(&env, timeout);
    merged_with(env, login)
}

fn merged_with(mut env: Env, login: Option<LoginShell>) -> (Env, Vec<(String, String)>) {
    match login {
        Some(login) => {
            env.path = merge_paths(&env.path, &login.path);
            remember(&env.path, login.env);
            (env, login.agent_vars)
        }
        None => {
            remember(&env.path, Vec::new());
            (env, Vec::new())
        }
    }
}

/// The PATH for the programs Peroun starts: the login shell's, then the inherited folders it
/// lacks. `None` keeps the inherited PATH: on Windows, after a launch from a terminal, or when
/// the login shell fails or runs past `timeout`.
pub fn programs_path(env: &Env, timeout: Duration) -> Option<std::ffi::OsString> {
    if env.os == Os::Windows || crate::launched_from_terminal(env) {
        return None;
    }
    let login = read_login_shell(env, timeout)?;
    std::env::join_paths(merge_paths(&login.path, &env.path)).ok()
}

// The launch's login shell read, kept whole beside the environment it was read for. `Skipped`
// is a launch that keeps the inherited PATH (Windows, a terminal); a failed read is `Read(_, None)`.
enum Programs {
    Unread,
    Skipped,
    Reading(Env),
    Read(Env, Option<LoginShell>),
}

const CANCEL_CHECK: Duration = Duration::from_millis(100);

static PROGRAMS: std::sync::Mutex<Programs> = std::sync::Mutex::new(Programs::Unread);
static PROGRAMS_READ: std::sync::Condvar = std::sync::Condvar::new();

fn programs_state() -> std::sync::MutexGuard<'static, Programs> {
    PROGRAMS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Reads the login shell once for this launch on its own thread and keeps the whole read; later
/// calls do nothing.
pub fn start_programs_path(env: Env, timeout: Duration) {
    let mut state = programs_state();
    if !matches!(*state, Programs::Unread) {
        return;
    }
    if env.os == Os::Windows || crate::launched_from_terminal(&env) {
        *state = Programs::Skipped;
        return;
    }
    *state = Programs::Reading(env.clone());
    drop(state);
    let kept = env.clone();
    let read = move || {
        let login = read_login_shell(&env, timeout);
        *programs_state() = Programs::Read(env, login);
        PROGRAMS_READ.notify_all();
    };
    if std::thread::Builder::new()
        .name("peroun-login-path".into())
        .spawn(read)
        .is_err()
    {
        *programs_state() = Programs::Read(kept, None);
        PROGRAMS_READ.notify_all();
    }
}

fn read_by(wait: Duration) -> std::sync::MutexGuard<'static, Programs> {
    PROGRAMS_READ
        .wait_timeout_while(programs_state(), wait, |s| {
            matches!(s, Programs::Reading(_))
        })
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .0
}

fn same_launch(a: &Env, b: &Env) -> bool {
    a.os == b.os
        && a.home == b.home
        && a.path == b.path
        && a.vars.get("SHELL") == b.vars.get("SHELL")
}

// The launch's read for an `env` equal to the launch's; a read still running after `wait` counts
// as failed. `None` when there is no such read to use, or the launch's read failed, so the caller
// reads afresh.
fn kept_login(env: &Env, wait: Duration) -> Option<Option<LoginShell>> {
    let same = match &*programs_state() {
        Programs::Reading(launch) | Programs::Read(launch, _) => same_launch(launch, env),
        Programs::Unread | Programs::Skipped => false,
    };
    if !same {
        return None;
    }
    match &*read_by(wait) {
        Programs::Read(_, Some(login)) => Some(Some(login.clone())),
        Programs::Read(_, None) => None,
        _ => Some(None),
    }
}

/// The PATH [`start_programs_path`] read, waiting for the read at most `wait`; `None` when it
/// keeps the inherited PATH, was never started or is still running.
pub fn programs_path_now(wait: Duration) -> Option<std::ffi::OsString> {
    match &*read_by(wait) {
        Programs::Read(launch, Some(login)) => {
            std::env::join_paths(merge_paths(&login.path, &launch.path)).ok()
        }
        _ => None,
    }
}

/// Gives `command` the PATH of [`programs_path_now`] unless its caller set or removed one.
pub fn use_programs_path(command: &mut std::process::Command, wait: Duration) {
    use_programs_path_until(command, wait, &|| false);
}

/// [`use_programs_path`], checking `cancelled` every 100 ms of the wait; false, and no PATH
/// given, once it answers true.
pub fn use_programs_path_until(
    command: &mut std::process::Command,
    wait: Duration,
    cancelled: &dyn Fn() -> bool,
) -> bool {
    let chosen = command
        .get_envs()
        .any(|(name, _)| name.eq_ignore_ascii_case("PATH"));
    if chosen {
        return !cancelled();
    }
    let deadline = std::time::Instant::now() + wait;
    loop {
        if cancelled() {
            return false;
        }
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        let reading = matches!(*read_by(left.min(CANCEL_CHECK)), Programs::Reading(_));
        if !reading || left.is_zero() {
            break;
        }
    }
    if let Some(path) = programs_path_now(Duration::ZERO) {
        command.env("PATH", path);
    }
    true
}

/// `node` on PATH, else in a version manager's or installer's usual folder.
pub fn find_node(env: &Env) -> Option<PathBuf> {
    crate::node::discover(env)
}

/// Folders where version managers put `node` and globally installed tools. Their setup usually
/// lives in an interactive shell's startup file, which the login-shell probe does not read.
pub(crate) fn version_manager_dirs(env: &Env) -> Vec<PathBuf> {
    if !env.has_home() || env.os == Os::Windows {
        return Vec::new();
    }
    let home = &env.home;
    let mut dirs = vec![home.join(".volta").join("bin")];
    dirs.extend(newest_version_dir(
        &home.join(".nvm").join("versions").join("node"),
    ));
    dirs.push(home.join(".local").join("share").join("mise").join("shims"));
    dirs.push(home.join(".asdf").join("shims"));
    let fnm = if env.os == Os::Macos {
        home.join("Library").join("Application Support").join("fnm")
    } else {
        home.join(".local").join("share").join("fnm")
    };
    dirs.push(fnm.join("aliases").join("default").join("bin"));
    dirs
}

/// The `bin` folder of the highest `v<major>.<minor>.<patch>` folder under `root`.
fn newest_version_dir(root: &std::path::Path) -> Option<PathBuf> {
    let version = |name: &str| -> Option<(u64, u64, u64)> {
        let mut parts = name.strip_prefix('v')?.split('.').map(|p| p.parse().ok());
        Some((parts.next()??, parts.next()??, parts.next()??))
    };
    std::fs::read_dir(root)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            Some((version(&name)?, e.path().join("bin")))
        })
        .max_by_key(|(v, _)| *v)
        .map(|(_, dir)| dir)
}

// The parsers are plain text processing, so they are tested on every OS.
#[cfg(test)]
mod parse_tests {
    use super::*;

    #[test]
    fn agent_vars_are_parsed_without_markers_or_blanks() {
        let out = b"motd __PEROUN_ENV__ noise\n__PEROUN_ENV__\0ANTHROPIC_MODEL=m1\n\0\
CLAUDE_CODE_USE_VERTEX=1\n\0CLAUDE_CODE_ENTRYPOINT=cli\n\0ANTHROPIC_EMPTY=\0\
ANTHROPIC_MULTI=a\nb=c\n\0OTHER=x\n\0ANTHROPIC_MODEL=dup\n\0__PEROUN_ENV_END__\0\
__PEROUN__/a__";
        assert_eq!(
            parse_shell_agent_vars(out),
            [
                ("ANTHROPIC_MODEL".to_string(), "m1".to_string()),
                ("CLAUDE_CODE_USE_VERTEX".to_string(), "1".to_string()),
                ("ANTHROPIC_MULTI".to_string(), "a\nb=c".to_string()),
            ]
        );
        assert!(parse_shell_agent_vars(b"__PEROUN_ENV__\0ANTHROPIC_X=1").is_empty());
        assert!(parse_shell_agent_vars(b"__PEROUN__/a__").is_empty());
    }

    #[test]
    fn a_login_value_holding_a_marker_is_only_a_value() {
        let out = b"__PEROUN_PATH__\0/a:__PEROUN_ENV__\0\
__PEROUN_ENV__\0ANTHROPIC_B=__PEROUN_LOGIN__\n\0__PEROUN_ENV_END__\0\
__PEROUN_LOGIN__\0X=__PEROUN_ENV__\0ANTHROPIC_A=fake\0__PEROUN_LOGIN_END__\0";
        assert_eq!(
            parse_shell_agent_vars(out),
            [("ANTHROPIC_B".to_string(), "__PEROUN_LOGIN__".to_string())]
        );
        assert_eq!(parse_shell_env(out).len(), 2);
        assert_eq!(
            parse_framed_path(out, Os::Linux),
            [PathBuf::from("/a"), PathBuf::from("__PEROUN_ENV__")]
        );
        assert!(parse_shell_env(b"__PEROUN_LOGIN__\0X=1\0").is_empty());
    }

    #[test]
    fn underscored_entries_and_marker_noise_survive() {
        let out = "x __PEROUN__ banner\n__PEROUN__/a/__pypackages__:/my__dir__\nbye\n";
        assert_eq!(
            parse_shell_path(out, Os::Linux),
            [
                PathBuf::from("/a/__pypackages__"),
                PathBuf::from("/my__dir")
            ]
        );
        assert!(parse_shell_path("__PEROUN__/a", Os::Linux).is_empty());
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::probe::{Settled, settle};
    use super::*;
    use std::collections::HashMap;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::process::ExitStatus;
    use std::time::Instant;

    fn env_with_shell(body: &str, dir: &std::path::Path) -> Env {
        let script = dir.join("shell");
        fs::write(&script, body).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        Env {
            os: Os::Linux,
            home: dir.to_path_buf(),
            vars: HashMap::from([("SHELL".into(), script.to_string_lossy().into_owned())]),
            path: vec![PathBuf::from("/a")],
        }
    }

    #[test]
    fn login_path_is_parsed_and_merged() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_with_shell(
            "#!/bin/sh\necho noise\nprintf '__PEROUN_PATH__\\000/a:/b\\000'\n",
            tmp.path(),
        );
        let t = Duration::from_secs(5);
        assert_eq!(
            login_shell_path(&env, t),
            Some(vec![PathBuf::from("/a"), PathBuf::from("/b")])
        );
        let merged = with_login_path(env, t);
        assert_eq!(merged.path, [PathBuf::from("/a"), PathBuf::from("/b")]);
    }

    #[test]
    fn failing_or_missing_shell_is_none() {
        let tmp = tempfile::tempdir().unwrap();
        let t = Duration::from_secs(5);
        let failing = env_with_shell(
            "#!/bin/sh\nprintf '__PEROUN_PATH__\\000/b\\000'\nexit 1\n",
            tmp.path(),
        );
        assert_eq!(login_shell_path(&failing, t), None);
        let mut missing = failing.clone();
        missing
            .vars
            .insert("SHELL".into(), "/nonexistent/shell".into());
        assert_eq!(login_shell_path(&missing, t), None);
        assert_eq!(with_login_path(missing.clone(), t), missing);
    }

    #[test]
    fn unset_shell_uses_default() {
        let tmp = tempfile::tempdir().unwrap();
        let mut env = env_with_shell("#!/bin/sh\n", tmp.path());
        env.vars.clear();
        assert!(login_shell_path(&env, Duration::from_secs(5)).is_some());
    }

    #[test]
    fn shell_closing_stdout_but_running_is_bounded() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_with_shell("#!/bin/sh\nexec >&-\nsleep 5\n", tmp.path());
        let start = Instant::now();
        assert_eq!(login_shell_path(&env, Duration::from_millis(200)), None);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn grandchild_holding_pipe_is_killed() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_with_shell(
            "#!/bin/sh\nprintf '__PEROUN_PATH__\\000/b\\000'\nsleep 5 &\nwait\n",
            tmp.path(),
        );
        let start = Instant::now();
        assert_eq!(login_shell_path(&env, Duration::from_millis(200)), None);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn endless_output_is_capped_and_bounded() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_with_shell("#!/bin/sh\nexec yes\n", tmp.path());
        let start = Instant::now();
        assert_eq!(login_shell_path(&env, Duration::from_millis(500)), None);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    fn paths(items: &[&str]) -> Vec<PathBuf> {
        items.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn real_probe_reads_agent_vars_and_path() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_with_shell(
            "#!/bin/sh\nexport ANTHROPIC_PEROUN_TEST='m __PEROUN__x'\n\
export CLAUDE_CODE_PEROUN_TEST=1\nexport CLAUDECODE=1\nexport PEROUN_TEST_OTHER=1\n\
PATH=/p1:/usr/bin:/bin exec /bin/sh -c \"$3\"\n",
            tmp.path(),
        );
        // Only the test's own names, so nothing from the developer's environment is compared.
        let ours = |vars: &[(String, String)]| -> Vec<(String, String)> {
            vars.iter()
                .filter(|(k, _)| k.contains("PEROUN_TEST") || k == "CLAUDECODE")
                .cloned()
                .collect()
        };
        let login = read_login_shell(&env, Duration::from_secs(5)).unwrap();
        assert_eq!(login.path, paths(&["/p1", "/usr/bin", "/bin"]));
        assert_eq!(
            ours(&login.agent_vars),
            [
                (
                    "ANTHROPIC_PEROUN_TEST".to_string(),
                    "m __PEROUN__x".to_string()
                ),
                ("CLAUDE_CODE_PEROUN_TEST".to_string(), "1".to_string()),
            ]
        );
        assert!(!format!("{login:?}").contains("__PEROUN__x"));
        let (merged, vars) = with_login_shell(env, Duration::from_secs(5));
        assert_eq!(merged.path, paths(&["/a", "/p1", "/usr/bin", "/bin"]));
        assert_eq!(ours(&vars).len(), 2);
    }

    #[test]
    fn only_an_unreaped_shell_is_signalled() {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(settle(Some(ExitStatus::from_raw(0))), Settled::Succeeded);
        assert_eq!(settle(Some(ExitStatus::from_raw(1 << 8))), Settled::Failed);
        assert_eq!(settle(None), Settled::Running);
    }

    #[test]
    fn failing_shell_with_a_live_grandchild_is_bounded() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_with_shell("#!/bin/sh\nsleep 5 &\nexit 3\n", tmp.path());
        let start = Instant::now();
        assert_eq!(login_shell_path(&env, Duration::from_millis(300)), None);
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
