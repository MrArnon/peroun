use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_paths::{Env, Os, find_claude, find_node};

fn env_with(os: Os, home: &Path, vars: &[(&str, &str)]) -> Env {
    Env {
        os,
        home: home.to_path_buf(),
        vars: vars
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect::<HashMap<_, _>>(),
        path: Vec::new(),
    }
}

fn touch(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"#!/bin/sh\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn nvm_bin(home: &Path, version: &str) -> PathBuf {
    home.join(".nvm/versions/node").join(version).join("bin")
}

#[test]
fn node_from_the_newest_nvm_version_when_path_has_none() {
    let tmp = tempfile::tempdir().unwrap();
    for v in ["v9.11.2", "v22.12.0", "v22.4.1", "not-a-version"] {
        touch(&nvm_bin(tmp.path(), v).join("node"));
    }
    let env = env_with(Os::Linux, tmp.path(), &[]);
    assert_eq!(
        find_node(&env),
        Some(nvm_bin(tmp.path(), "v22.12.0").join("node"))
    );
}

#[test]
fn path_wins_over_version_managers() {
    let tmp = tempfile::tempdir().unwrap();
    touch(&tmp.path().join(".volta/bin/node"));
    let on_path = tmp.path().join("bin/node");
    touch(&on_path);
    let mut env = env_with(Os::Macos, tmp.path(), &[]);
    env.path = vec![tmp.path().join("bin")];
    assert_eq!(find_node(&env), Some(on_path));
}

#[test]
fn claude_installed_under_volta_is_found() {
    let tmp = tempfile::tempdir().unwrap();
    let claude = tmp.path().join(".volta/bin/claude");
    touch(&claude);
    let env = env_with(Os::Macos, tmp.path(), &[]);
    assert_eq!(find_claude(&env), Some(claude));
}

#[test]
fn windows_node_from_program_files() {
    let tmp = tempfile::tempdir().unwrap();
    let pf = tmp.path().join("Program Files");
    let node = pf.join("nodejs").join("node.exe");
    touch(&node);
    let env = env_with(
        Os::Windows,
        tmp.path(),
        &[("PROGRAMFILES", pf.to_str().unwrap())],
    );
    assert_eq!(find_node(&env), Some(node));
}

#[test]
fn nothing_installed_finds_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    for os in [Os::Macos, Os::Linux, Os::Windows] {
        let env = env_with(os, tmp.path(), &[]);
        // The system's own folders may hold a node; only the fixture's count here.
        let found = find_node(&env).filter(|node| node.starts_with(tmp.path()));
        assert_eq!(found, None);
    }
}
