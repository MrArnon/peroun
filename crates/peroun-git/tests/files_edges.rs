use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use peroun_git::{DEFAULT_LIMITS, EntryKind, Limits, git_program, list_files, run_git};

fn find_git() -> Option<PathBuf> {
    let path: Vec<PathBuf> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    let found = git_program(&path);
    if found.is_none() {
        eprintln!("skipped: git was not found");
    }
    found
}

fn git(program: &Path, dir: &Path, args: &[&str]) {
    let out = Command::new(program)
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", dir.join("no-such-global-config"))
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn init_repo(program: &Path, repo: &Path) {
    fs::create_dir_all(repo).unwrap();
    git(program, repo, &["init", "-q", "-b", "main"]);
    git(program, repo, &["config", "user.name", "Test User"]);
    git(program, repo, &["config", "user.email", "test@example.com"]);
    git(program, repo, &["config", "commit.gpgsign", "false"]);
}

#[test]
fn a_nested_repository_is_a_folder() {
    let Some(program) = find_git() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("outer");
    init_repo(&program, &repo);
    let inner = repo.join("inner");
    init_repo(&program, &inner);
    fs::write(inner.join("x.txt"), "x").unwrap();
    git(&program, &inner, &["add", "x.txt"]);
    git(&program, &inner, &["commit", "-q", "-m", "first"]);

    let list = list_files(&repo, &program, DEFAULT_LIMITS).unwrap();
    let inner_entries: Vec<_> = list.entries.iter().filter(|e| e.path == "inner").collect();
    assert_eq!(inner_entries.len(), 1, "{:?}", list.entries);
    assert_eq!(inner_entries[0].kind, EntryKind::Folder);
}

#[test]
fn a_listing_past_the_output_limit_is_cut_not_refused() {
    let Some(program) = find_git() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    init_repo(&program, &repo);
    let names: Vec<String> = (0..10).map(|i| format!("file-{i:02}.txt")).collect();
    for name in &names {
        fs::write(repo.join(name), "x").unwrap();
    }
    let limits = Limits {
        timeout: Duration::from_secs(10),
        max_output: 40,
    };

    let list = list_files(&repo, &program, limits).unwrap();
    assert!(list.truncated);
    assert!(list.repo);
    assert!(!list.entries.is_empty());
    assert!(list.entries.len() < names.len());
    for entry in &list.entries {
        assert!(names.contains(&entry.path), "partial path {:?}", entry.path);
    }
}

#[test]
fn a_canonical_folder_is_listed_as_a_repository() {
    let Some(program) = find_git() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    init_repo(&program, &repo);
    fs::write(repo.join("a.txt"), "a").unwrap();

    let list = list_files(&fs::canonicalize(&repo).unwrap(), &program, DEFAULT_LIMITS).unwrap();
    assert!(list.repo);
    assert!(list.entries.iter().any(|e| e.path == "a.txt"));
}

#[test]
fn a_huge_timeout_does_not_panic() {
    let Some(program) = find_git() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let limits = Limits {
        timeout: Duration::MAX,
        max_output: 1024,
    };
    let out = run_git(&program, tmp.path(), &["--version"], limits).unwrap();
    assert!(String::from_utf8_lossy(&out).starts_with("git version"));
}

#[cfg(unix)]
#[test]
fn names_with_a_quote_are_not_listed() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("work");
    fs::create_dir_all(dir.join("a\" @~").join(".ssh")).unwrap();
    fs::write(dir.join("a\" @~").join(".ssh").join("id_rsa \"b"), "x").unwrap();
    fs::write(dir.join("say \"hi\".txt"), "x").unwrap();
    fs::write(dir.join("plain.txt"), "x").unwrap();
    let only_plain = |paths: Vec<String>| {
        assert!(paths.iter().all(|p| !p.contains('"')), "{paths:?}");
        assert!(paths.contains(&"plain.txt".to_string()), "{paths:?}");
    };

    let walked = peroun_git::walk_files(&dir).unwrap();
    only_plain(walked.entries.into_iter().map(|e| e.path).collect());

    let Some(program) = find_git() else { return };
    init_repo(&program, &dir);
    git(&program, &dir, &["add", "-A"]);
    git(&program, &dir, &["commit", "-q", "-m", "first"]);
    let listed = list_files(&dir, &program, DEFAULT_LIMITS).unwrap();
    assert!(listed.repo);
    only_plain(listed.entries.into_iter().map(|e| e.path).collect());
}

#[cfg(target_os = "linux")]
#[test]
fn names_that_are_not_utf8_are_not_listed() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("work");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(OsStr::from_bytes(b"caf\xe9.txt")), "x").unwrap();
    fs::write(dir.join("plain.txt"), "x").unwrap();
    let paths = |list: peroun_git::FileList| -> Vec<String> {
        list.entries.into_iter().map(|e| e.path).collect()
    };
    assert_eq!(paths(peroun_git::walk_files(&dir).unwrap()), ["plain.txt"]);
    let Some(program) = find_git() else { return };
    init_repo(&program, &dir);
    let listed = list_files(&dir, &program, DEFAULT_LIMITS).unwrap();
    assert_eq!(paths(listed), ["plain.txt"]);
}

#[cfg(unix)]
fn fake_git(dir: &Path, stderr: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(format!("git-{}", stderr.len()));
    fs::write(
        &path,
        format!("#!/bin/sh\necho \"{stderr}\" >&2\nexit 128\n"),
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[cfg(unix)]
#[test]
fn a_repository_git_cannot_read_is_never_walked() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("work");
    fs::create_dir_all(dir.join("config")).unwrap();
    fs::write(dir.join("config").join("secrets.yml"), "x").unwrap();
    let git = fake_git(
        tmp.path(),
        "fatal: detected dubious ownership in repository at '/x'",
    );
    let err = list_files(&dir, &git, DEFAULT_LIMITS).unwrap_err();
    assert!(err.to_string().contains("dubious ownership"), "{err}");

    let outside = fake_git(
        tmp.path(),
        "fatal: not a git repository (or any of the parent directories): .git",
    );
    let walked = list_files(&dir, &outside, DEFAULT_LIMITS).unwrap();
    assert!(!walked.repo);
    assert!(
        walked
            .entries
            .iter()
            .any(|e| e.path == "config/secrets.yml")
    );
}
