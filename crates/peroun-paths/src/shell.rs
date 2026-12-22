use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use crate::{Env, Os, is_candidate};

const MARKER: &str = "__PEROUN__";
const MARKER_END: &str = "__";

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
    let Some(start) = output.find(MARKER).map(|i| i + MARKER.len()) else {
        return Vec::new();
    };
    let Some(len) = output[start..].find(MARKER_END) else {
        return Vec::new();
    };
    let sep = if os == Os::Windows { ';' } else { ':' };
    output[start..start + len]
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
    let mut child = Command::new(shell)
        .args(["-l", "-c", "printf \"__PEROUN__%s__\" \"$PATH\""])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    // Detached: a grandchild may keep the pipe open after the shell is killed.
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        let _ = tx.send(buf);
    });
    let received = rx.recv_timeout(timeout);
    let Ok(buf) = received else {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    let status = child.wait().ok()?;
    if !status.success() {
        return None;
    }
    let paths = parse_shell_path(&String::from_utf8_lossy(&buf), env.os);
    (!paths.is_empty()).then_some(paths)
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
}
