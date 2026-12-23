#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use peroun_git::pick_git;

fn tool(dir: &Path, mode: u32) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let git = dir.join("git");
    fs::write(&git, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(mode)).unwrap();
    git
}

#[test]
fn developer_tools_mean_git_by_name() {
    assert_eq!(
        pick_git(true, &[], Path::new("/nowhere/git")),
        Some(PathBuf::from("git"))
    );
}

#[test]
fn without_developer_tools_the_stub_is_never_chosen() {
    let tmp = tempfile::tempdir().unwrap();
    let stub_dir = tmp.path().join("system");
    let stub = tool(&stub_dir, 0o755);
    let linked = tmp.path().join("linked");
    fs::create_dir_all(&linked).unwrap();
    std::os::unix::fs::symlink(&stub, linked.join("git")).unwrap();

    assert_eq!(
        pick_git(false, &[stub_dir.clone(), linked.clone()], &stub),
        None
    );
}

#[test]
fn without_developer_tools_another_git_on_path_is_used() {
    let tmp = tempfile::tempdir().unwrap();
    let stub_dir = tmp.path().join("system");
    let stub = tool(&stub_dir, 0o755);
    let not_runnable = tmp.path().join("plain");
    tool(&not_runnable, 0o644);
    let real = tool(&tmp.path().join("tools"), 0o755);

    let path = [
        stub_dir,
        not_runnable,
        tmp.path().join("missing"),
        real.parent().unwrap().into(),
    ];
    assert_eq!(pick_git(false, &path, &stub), Some(real));
}
