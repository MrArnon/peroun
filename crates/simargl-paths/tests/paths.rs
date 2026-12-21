use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use simargl_paths::{Env, Os, claude_home, find_claude, projects_dir};

fn env_with(os: Os, home: &Path, path: Vec<PathBuf>) -> Env {
    Env {
        os,
        home: home.to_path_buf(),
        vars: HashMap::new(),
        path,
    }
}

fn host_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

fn touch(path: &Path, executable: bool) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"#!/bin/sh\n").unwrap();
    set_exec(path, executable);
}

#[cfg(unix)]
fn set_exec(path: &Path, executable: bool) {
    use std::os::unix::fs::PermissionsExt;
    let mode = if executable { 0o755 } else { 0o644 };
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(not(unix))]
fn set_exec(_path: &Path, _executable: bool) {}

#[test]
fn claude_home_defaults_to_home_dot_claude() {
    let tmp = tempfile::tempdir().unwrap();
    let env = env_with(Os::Linux, tmp.path(), vec![]);
    assert_eq!(claude_home(&env), tmp.path().join(".claude"));
}

#[test]
fn claude_home_honours_claude_config_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let custom = tmp.path().join("custom-config");
    let mut env = env_with(Os::Macos, tmp.path(), vec![]);
    env.vars.insert(
        "CLAUDE_CONFIG_DIR".to_string(),
        custom.to_string_lossy().into_owned(),
    );
    assert_eq!(claude_home(&env), custom);
}

#[test]
fn empty_claude_config_dir_is_ignored() {
    let tmp = tempfile::tempdir().unwrap();
    let mut env = env_with(Os::Windows, tmp.path(), vec![]);
    env.vars
        .insert("CLAUDE_CONFIG_DIR".to_string(), String::new());
    assert_eq!(claude_home(&env), tmp.path().join(".claude"));
}

#[test]
fn projects_dir_is_under_claude_home() {
    let tmp = tempfile::tempdir().unwrap();
    let default_env = env_with(Os::Linux, tmp.path(), vec![]);
    assert_eq!(
        projects_dir(&default_env),
        tmp.path().join(".claude").join("projects")
    );

    let custom = tmp.path().join("elsewhere");
    let mut env = env_with(Os::Linux, tmp.path(), vec![]);
    env.vars.insert(
        "CLAUDE_CONFIG_DIR".to_string(),
        custom.to_string_lossy().into_owned(),
    );
    assert_eq!(projects_dir(&env), custom.join("projects"));
}

#[test]
fn find_claude_first_path_entry_wins() {
    let tmp = tempfile::tempdir().unwrap();
    let first = tmp.path().join("bin-a");
    let second = tmp.path().join("bin-b");
    touch(&first.join("claude"), true);
    touch(&second.join("claude"), true);
    let env = env_with(host_os_unix(), tmp.path(), vec![first.clone(), second]);
    assert_eq!(find_claude(&env), Some(first.join("claude")));
}

fn host_os_unix() -> Os {
    match host_os() {
        Os::Windows => Os::Linux,
        other => other,
    }
}

#[test]
fn find_claude_windows_prefers_exe_over_cmd() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("bin");
    touch(&dir.join("claude.cmd"), false);
    touch(&dir.join("claude.exe"), false);
    let env = env_with(Os::Windows, tmp.path(), vec![dir.clone()]);
    assert_eq!(find_claude(&env), Some(dir.join("claude.exe")));

    let only_cmd = tmp.path().join("cmd-only");
    touch(&only_cmd.join("claude.cmd"), false);
    let env = env_with(Os::Windows, tmp.path(), vec![only_cmd.clone()]);
    assert_eq!(find_claude(&env), Some(only_cmd.join("claude.cmd")));
}

#[test]
fn find_claude_falls_back_to_local_bin() {
    let tmp = tempfile::tempdir().unwrap();
    let empty = tmp.path().join("empty-bin");
    fs::create_dir_all(&empty).unwrap();
    let local = tmp.path().join(".local").join("bin").join("claude");
    touch(&local, true);
    let env = env_with(host_os_unix(), tmp.path(), vec![empty]);
    assert_eq!(find_claude(&env), Some(local));
}

#[cfg(unix)]
#[test]
fn find_claude_skips_non_executable_on_unix() {
    let tmp = tempfile::tempdir().unwrap();
    let plain = tmp.path().join("plain");
    let good = tmp.path().join("good");
    touch(&plain.join("claude"), false);
    touch(&good.join("claude"), true);
    let env = env_with(Os::Linux, tmp.path(), vec![plain.clone(), good.clone()]);
    assert_eq!(find_claude(&env), Some(good.join("claude")));

    let env = env_with(Os::Macos, tmp.path(), vec![plain]);
    assert_eq!(find_claude(&env), None);
}

#[test]
fn find_claude_returns_none_when_absent() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("bin");
    fs::create_dir_all(dir.join("claude")).unwrap();
    for os in [Os::Macos, Os::Linux, Os::Windows] {
        let env = env_with(
            os,
            tmp.path(),
            vec![dir.clone(), tmp.path().join("missing")],
        );
        assert_eq!(find_claude(&env), None);
    }
}

#[test]
fn home_with_spaces_and_non_ascii_works() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("Jörg Müller 日本");
    fs::create_dir_all(&home).unwrap();
    let env = env_with(host_os_unix(), &home, vec![]);
    assert_eq!(claude_home(&env), home.join(".claude"));
    assert_eq!(projects_dir(&env), home.join(".claude").join("projects"));

    let local = home.join(".local").join("bin").join("claude");
    touch(&local, true);
    assert_eq!(find_claude(&env), Some(local));
}
