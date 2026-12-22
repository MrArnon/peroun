use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::{Env, Os, is_candidate};

const MARKER: &str = "__PEROUN__";
const MARKER_END: &str = "__";
const MAX_OUTPUT: u64 = 64 * 1024;
const POLL: Duration = Duration::from_millis(10);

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
    if env.os == Os::Windows {
        return None;
    }
    let shell = match env.vars.get("SHELL") {
        Some(s) if !s.is_empty() => s.as_str(),
        _ if env.os == Os::Macos => "/bin/zsh",
        _ => "/bin/sh",
    };
    let deadline = Instant::now() + timeout;
    let mut command = Command::new(shell);
    command
        .args(["-l", "-c", "printf \"__PEROUN__%s__\" \"$PATH\""])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = (&mut stdout).take(MAX_OUTPUT).read_to_end(&mut buf);
        let _ = tx.send(buf);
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
    let paths = parse_shell_path(&String::from_utf8_lossy(&buf?), env.os);
    (!paths.is_empty()).then_some(paths)
}

fn remaining(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(Instant::now())
}

#[derive(Debug, PartialEq, Eq)]
enum Settled {
    Succeeded,
    Failed,
    Running,
}

// A reaped shell's group id may already belong to another process, so only an unreaped shell
// is signalled.
fn settle(status: Option<ExitStatus>) -> Settled {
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
    #[cfg(unix)]
    if let Ok(pid) = i32::try_from(child.id()) {
        let _ = nix::sys::signal::killpg(
            nix::unistd::Pid::from_raw(pid),
            nix::sys::signal::Signal::SIGKILL,
        );
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub fn with_login_path(mut env: Env, timeout: Duration) -> Env {
    if let Some(login) = login_shell_path(&env, timeout) {
        env.path = merge_paths(&env.path, &login);
    }
    env
}

pub fn find_node(env: &Env) -> Option<PathBuf> {
    let name = if env.os == Os::Windows {
        "node.exe"
    } else {
        "node"
    };
    env.path
        .iter()
        .map(|dir| dir.join(name))
        .find(|candidate| is_candidate(candidate, env.os))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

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
            "#!/bin/sh\necho noise\nprintf '__PEROUN__/a:/b__'\n",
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
        let failing = env_with_shell("#!/bin/sh\nprintf '__PEROUN__/b__'\nexit 1\n", tmp.path());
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
            "#!/bin/sh\nprintf '__PEROUN__/b__'\nsleep 5 &\nwait\n",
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
