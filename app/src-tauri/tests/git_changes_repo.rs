use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_lib::{ChangeStatus, DiffOp, git_changes_with, git_file_diff_with};

fn git_program() -> PathBuf {
    peroun_git::git_program(&peroun_paths::Env::current().path).expect("git not found")
}

fn git(repo: &Path, args: &[&str]) {
    let status = Command::new(git_program())
        .arg("-C")
        .arg(repo)
        .args([
            "-c",
            "user.name=Fake Person",
            "-c",
            "user.email=fake@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

// Git for Windows does not take verbatim `\\?\` paths.
fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map_or(path, PathBuf::from)
}

// A repository with one committed file that is then edited, and one new file.
fn repo() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let repo = plain(fs::canonicalize(tmp.path()).unwrap()).join("demo-repo");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    fs::write(repo.join("notes.txt"), "one\ntwo\nthree\n").unwrap();
    git(&repo, &["add", "notes.txt"]);
    git(&repo, &["commit", "-q", "-m", "first"]);
    fs::write(repo.join("notes.txt"), "one\nTWO\nthree\n").unwrap();
    fs::write(repo.join("fresh.txt"), "new\n").unwrap();
    (tmp, repo)
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[test]
fn changes_in_a_known_repository_are_listed() {
    let (_tmp, repo) = repo();
    let known = vec![repo.clone()];
    let list = git_changes_with(&text(&repo), None, &known, &git_program()).unwrap();
    assert!(list.repo);
    assert!(!list.truncated);
    let mut files: Vec<_> = list
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.status))
        .collect();
    files.sort_by_key(|f| f.0);
    assert_eq!(
        files,
        [
            ("fresh.txt", ChangeStatus::Untracked),
            ("notes.txt", ChangeStatus::Modified)
        ]
    );
    let notes = list.files.iter().find(|f| f.path == "notes.txt").unwrap();
    assert_eq!((notes.additions, notes.deletions), (Some(1), Some(1)));

    let only = git_changes_with(
        &text(&repo),
        Some(vec!["notes.txt".into()]),
        &known,
        &git_program(),
    )
    .unwrap();
    let paths: Vec<_> = only.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["notes.txt"]);
}

#[test]
fn a_file_diff_shows_the_changed_line() {
    let (_tmp, repo) = repo();
    let known = vec![repo.clone()];
    let diff = git_file_diff_with(&text(&repo), "notes.txt", &known, &git_program()).unwrap();
    assert_eq!(diff.path, "notes.txt");
    assert_eq!(diff.status, ChangeStatus::Modified);
    assert!(!diff.binary && !diff.too_large);
    let lines: Vec<_> = diff
        .hunks
        .iter()
        .flat_map(|h| &h.lines)
        .map(|l| (l.op, l.text.as_str()))
        .collect();
    assert!(lines.contains(&(DiffOp::Removed, "two")), "{lines:?}");
    assert!(lines.contains(&(DiffOp::Added, "TWO")), "{lines:?}");

    let err = git_file_diff_with(&text(&repo), "../outside.txt", &known, &git_program());
    assert!(err.is_err(), "{err:?}");
}
