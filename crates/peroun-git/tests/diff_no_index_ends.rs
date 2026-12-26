#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use peroun_git::{DEFAULT_LIMITS, diff_no_index, git_program};
use tempfile::TempDir;

/// A git that runs with `config` as if the user's own configuration set it.
fn configured_git(real: &Path, dir: &Path, config: &[&str]) -> PathBuf {
    let mut script = String::from("#!/bin/sh\nexec '");
    script.push_str(&real.to_string_lossy());
    script.push('\'');
    for c in config {
        script.push_str(&format!(" -c '{c}'"));
    }
    script.push_str(" \"$@\"\n");
    let path = dir.join("fake-git");
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[test]
fn a_line_end_change_shows_whatever_the_user_configures() {
    let path: Vec<PathBuf> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    let Some(git) = git_program(&path) else {
        eprintln!("skipped: no git program found");
        return;
    };
    let tmp = TempDir::new().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    let dir = root.join("work");
    fs::create_dir_all(&dir).unwrap();
    let disk = dir.join("disk.txt");
    let mine = dir.join("mine.txt");
    fs::write(&disk, "fake one\r\nfake two\r\n").unwrap();
    fs::write(&mine, "fake one\nfake two\n").unwrap();
    let attrs = root.join("fake-attributes");
    fs::write(&attrs, "* text eol=lf\n").unwrap();
    let attrs_file = format!("core.attributesFile={}", attrs.display());
    for config in [vec!["core.autocrlf=true"], vec![attrs_file.as_str()]] {
        let wrapped = configured_git(&git, &root, &config);
        let d = diff_no_index(&wrapped, &dir, &disk, &mine, DEFAULT_LIMITS).expect("git runs");
        assert!(!d.hunks.is_empty(), "{config:?}: {d:?}");
    }
}
