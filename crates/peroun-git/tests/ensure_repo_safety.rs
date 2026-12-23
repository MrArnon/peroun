use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_git::{EnsureRepo, ensure_repo};
use tempfile::TempDir;

const CHILD_DIR: &str = "PEROUN_ENSURE_CHILD_DIR";

fn folder(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn git_init(dir: &Path) {
    let ok = Command::new("git")
        .args(["init", "-q"])
        .current_dir(dir)
        .status()
        .unwrap()
        .success();
    assert!(ok);
}

fn skipped_without_path(result: EnsureRepo, path: &Path) {
    match result {
        EnsureRepo::Skipped(reason) => {
            assert!(!reason.is_empty());
            assert!(!reason.contains(&*path.to_string_lossy()), "{reason}");
        }
        other => panic!("expected Skipped, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn symlink_to_a_refused_folder_is_skipped() {
    let tmp = TempDir::new().unwrap();
    let home = folder(tmp.path(), "home");
    let link = tmp.path().join("link-to-home");
    std::os::unix::fs::symlink(&home, &link).unwrap();
    let root_link = tmp.path().join("link-to-root");
    std::os::unix::fs::symlink("/", &root_link).unwrap();

    assert!(matches!(
        ensure_repo(&link, std::slice::from_ref(&home)),
        EnsureRepo::Skipped(_)
    ));
    assert!(matches!(
        ensure_repo(&root_link, &[]),
        EnsureRepo::Skipped(_)
    ));
    assert!(!home.join(".git").exists());
}

#[test]
fn unreadable_git_entries_are_skipped() {
    let tmp = TempDir::new().unwrap();
    let bogus = folder(tmp.path(), "bogus");
    fs::write(bogus.join(".git"), "gitdir: /nonexistent/peroun-test\n").unwrap();
    let garbage = folder(tmp.path(), "garbage");
    fs::write(garbage.join(".git"), "not a gitfile\n").unwrap();
    let empty = folder(tmp.path(), "empty");
    fs::create_dir(empty.join(".git")).unwrap();

    for dir in [&bogus, &garbage, &empty] {
        skipped_without_path(ensure_repo(dir, &[]), dir);
    }
    assert!(bogus.join(".git").is_file());
    assert!(garbage.join(".git").is_file());
    assert_eq!(fs::read_dir(empty.join(".git")).unwrap().count(), 0);
}

#[test]
fn inside_a_git_directory_is_skipped() {
    let tmp = TempDir::new().unwrap();
    let repo = folder(tmp.path(), "repo");
    git_init(&repo);
    let git_dir = repo.join(".git");

    skipped_without_path(ensure_repo(&git_dir, &[]), &git_dir);
    assert!(!git_dir.join(".git").exists());
}

#[test]
fn folder_starting_with_a_dash_is_initialised_in_place() {
    let tmp = TempDir::new().unwrap();
    let dir = folder(tmp.path(), "-quiet");

    assert_eq!(ensure_repo(&dir, &[]), EnsureRepo::Created);
    assert!(dir.join(".git").is_dir());
    assert!(!tmp.path().join(".git").exists());
}

#[test]
fn missing_folder_is_skipped() {
    let tmp = TempDir::new().unwrap();
    let gone = tmp.path().join("gone");

    assert!(matches!(ensure_repo(&gone, &[]), EnsureRepo::Skipped(_)));
    assert!(!gone.exists());
}

// Runs the check below in a child process, so the redirecting variables never touch this one.
#[test]
fn redirecting_environment_is_ignored() {
    let tmp = TempDir::new().unwrap();
    let decoy = folder(tmp.path(), "decoy");
    git_init(&decoy);
    let plain = folder(tmp.path(), "plain");
    let repo = folder(tmp.path(), "repo");
    git_init(&repo);
    folder(&repo, "sub");

    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_with_redirects", "--include-ignored"])
        .env(CHILD_DIR, tmp.path())
        .env("GIT_DIR", decoy.join(".git"))
        .env("GIT_WORK_TREE", &plain)
        .env("GIT_INDEX_FILE", decoy.join("index-elsewhere"))
        .env("GIT_CEILING_DIRECTORIES", &repo)
        .env("GIT_NAMESPACE", "elsewhere")
        .status()
        .unwrap();
    assert!(status.success(), "the child check failed");
    assert!(plain.join(".git").is_dir());
    assert!(!repo.join("sub").join(".git").exists());
}

#[test]
#[ignore = "run by redirecting_environment_is_ignored"]
fn child_with_redirects() {
    let Some(root) = std::env::var_os(CHILD_DIR) else {
        return;
    };
    let root = PathBuf::from(root);
    assert_eq!(ensure_repo(&root.join("plain"), &[]), EnsureRepo::Created);
    assert_eq!(
        ensure_repo(&root.join("repo").join("sub"), &[]),
        EnsureRepo::Existing
    );
}
