use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_git::{EnsureRepo, ensure_repo, ensure_repo_with_git};
use tempfile::TempDir;

fn git(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs")
}

fn folder(tmp: &TempDir, name: &str) -> PathBuf {
    let dir = tmp.path().join(name);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn is_skipped(result: &EnsureRepo) -> bool {
    matches!(result, EnsureRepo::Skipped(_))
}

#[test]
fn existing_repo_left_alone() {
    let tmp = TempDir::new().unwrap();
    let repo = folder(&tmp, "repo");
    assert!(git(&repo, &["init", "-q"]).status.success());
    let head_before = fs::read_to_string(repo.join(".git").join("HEAD")).unwrap();

    assert_eq!(ensure_repo(&repo, &[]), EnsureRepo::Existing);

    assert_eq!(
        fs::read_to_string(repo.join(".git").join("HEAD")).unwrap(),
        head_before
    );
    assert!(repo.join(".git").is_dir());
}

#[test]
fn plain_folder_initialised_without_commit() {
    let tmp = TempDir::new().unwrap();
    let dir = folder(&tmp, "plain");
    fs::write(dir.join("notes.txt"), "synthetic").unwrap();

    assert_eq!(ensure_repo(&dir, &[]), EnsureRepo::Created);

    assert!(dir.join(".git").exists());
    assert!(!git(&dir, &["rev-parse", "HEAD"]).status.success());
    let status = git(&dir, &["status", "--porcelain"]);
    assert!(status.status.success());
    let text = String::from_utf8_lossy(&status.stdout);
    assert!(
        text.lines()
            .all(|l| !l.starts_with('A') && !l.starts_with('M')),
        "nothing may be staged: {text}"
    );
}

#[test]
fn subfolder_of_repo_is_existing() {
    let tmp = TempDir::new().unwrap();
    let repo = folder(&tmp, "repo");
    assert!(git(&repo, &["init", "-q"]).status.success());
    let sub = repo.join("src").join("inner");
    fs::create_dir_all(&sub).unwrap();

    assert_eq!(ensure_repo(&sub, &[]), EnsureRepo::Existing);

    assert!(!sub.join(".git").exists());
}

#[test]
fn home_root_and_temp_refused() {
    let tmp = TempDir::new().unwrap();
    let home = folder(&tmp, "home");
    let temp_root = folder(&tmp, "tmproot");
    let refused = vec![home.clone(), temp_root.clone()];

    assert!(is_skipped(&ensure_repo(&home, &refused)));
    assert!(is_skipped(&ensure_repo(&temp_root, &refused)));
    assert!(!home.join(".git").exists());
    assert!(!temp_root.join(".git").exists());

    let root = if cfg!(windows) {
        PathBuf::from("C:\\")
    } else {
        PathBuf::from("/")
    };
    assert!(is_skipped(&ensure_repo(&root, &[])));
}

#[test]
fn missing_git_is_skipped() {
    let tmp = TempDir::new().unwrap();
    let dir = folder(&tmp, "plain");
    let program = tmp.path().join("no-such-git-program");

    let result = ensure_repo_with_git(&dir, &[], program.to_str().unwrap());

    match result {
        EnsureRepo::Skipped(reason) => assert!(!reason.is_empty()),
        other => panic!("expected Skipped, got {other:?}"),
    }
    assert!(!dir.join(".git").exists());
}
