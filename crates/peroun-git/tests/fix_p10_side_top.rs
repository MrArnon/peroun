use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_git::{DEFAULT_LIMITS, Side, file_diff_side};

fn find_git() -> Option<PathBuf> {
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

fn sh(git: &Path, dir: &Path, args: &[&str]) {
    let out = Command::new(git)
        .args([
            "-c",
            "user.name=Fake Tester",
            "-c",
            "user.email=fake@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.hooksPath=/dev/null/none",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", dir.join("no-global-config"))
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_side_diff_finds_the_top_however_the_folder_is_spelled() {
    let Some(git) = find_git() else {
        eprintln!("skipped: no git program found");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let top = tmp.path().join("repo");
    let sub = top.join("a").join("b");
    fs::create_dir_all(&sub).unwrap();
    sh(&git, &top, &["init", "-q", "-b", "main"]);
    fs::write(sub.join("f.txt"), "one\n").unwrap();
    sh(&git, &top, &["add", "-A"]);
    sh(&git, &top, &["commit", "-q", "-m", "synthetic commit"]);
    fs::write(sub.join("f.txt"), "two\n").unwrap();

    let spelled = sub.join("..").join("b");
    let diff = file_diff_side(&spelled, &git, "f.txt", Side::Unstaged, DEFAULT_LIMITS)
        .expect("the diff is read");
    assert_eq!(diff.hunks.len(), 1, "{diff:?}");
}
