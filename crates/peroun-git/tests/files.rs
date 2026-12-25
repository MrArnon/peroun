use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use peroun_git::{
    DEFAULT_LIMITS, Entry, EntryKind, FileList, GitError, Limits, WALK_MAX_DEPTH, WALK_MAX_ENTRIES,
    git_program, list_files, rank, run_git,
};

fn find_git() -> Option<PathBuf> {
    let path: Vec<PathBuf> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    let found = git_program(&path).map(|p| p.to_path_buf());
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

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, text).unwrap();
}

fn init_repo(program: &Path, repo: &Path) {
    fs::create_dir_all(repo).unwrap();
    git(program, repo, &["init", "-q", "-b", "main"]);
    git(program, repo, &["config", "user.name", "Test User"]);
    git(program, repo, &["config", "user.email", "test@example.com"]);
    git(program, repo, &["config", "commit.gpgsign", "false"]);
}

fn sample_repo(program: &Path, repo: &Path) {
    init_repo(program, repo);
    write(&repo.join(".gitignore"), ".env\nnode_modules/\n");
    write(&repo.join("a.txt"), "a");
    git(program, repo, &["add", "a.txt", ".gitignore"]);
    git(program, repo, &["commit", "-q", "-m", "first"]);
    write(&repo.join("src/c.ts"), "c");
    git(program, repo, &["add", "src/c.ts"]);
    write(&repo.join("b.txt"), "b");
    write(&repo.join(".env"), "FAKE_TOKEN=not-a-real-value");
    write(&repo.join("node_modules/x.js"), "x");
}

fn file(path: &str) -> Entry {
    Entry {
        path: path.to_string(),
        kind: EntryKind::File,
    }
}

fn folder(path: &str) -> Entry {
    Entry {
        path: path.to_string(),
        kind: EntryKind::Folder,
    }
}

fn as_set(list: &FileList) -> BTreeSet<(String, bool)> {
    list.entries
        .iter()
        .map(|e| (e.path.clone(), e.kind == EntryKind::Folder))
        .collect()
}

fn expected(entries: &[Entry]) -> BTreeSet<(String, bool)> {
    entries
        .iter()
        .map(|e| (e.path.clone(), e.kind == EntryKind::Folder))
        .collect()
}

#[test]
fn lists_tracked_and_untracked_not_ignored() {
    let Some(program) = find_git() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    sample_repo(&program, &repo);

    let list = list_files(&repo, &program, DEFAULT_LIMITS).unwrap();
    assert!(list.repo);
    assert!(!list.truncated);
    assert_eq!(
        list.entries.len(),
        as_set(&list).len(),
        "duplicates: {list:?}"
    );
    assert_eq!(
        as_set(&list),
        expected(&[
            file("a.txt"),
            file("b.txt"),
            file("src/c.ts"),
            file(".gitignore"),
            folder("src"),
        ])
    );
    for entry in &list.entries {
        assert!(!entry.path.starts_with("./"), "{entry:?}");
        assert!(!entry.path.contains('\\'), "{entry:?}");
        assert!(!entry.path.contains(".env"), "{entry:?}");
        assert!(!entry.path.contains("node_modules"), "{entry:?}");
    }
}

#[test]
fn lists_relative_to_a_subfolder() {
    let Some(program) = find_git() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    sample_repo(&program, &repo);

    let list = list_files(&repo.join("src"), &program, DEFAULT_LIMITS).unwrap();
    assert!(list.repo);
    assert_eq!(list.entries, vec![file("c.ts")]);
}

#[test]
fn unicode_paths_stay_whole() {
    let Some(program) = find_git() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    init_repo(&program, &repo);
    write(&repo.join("ünï code.txt"), "u");

    let list = list_files(&repo, &program, DEFAULT_LIMITS).unwrap();
    assert_eq!(list.entries, vec![file("ünï code.txt")]);
}

#[cfg(unix)]
#[test]
fn hooks_and_fsmonitor_never_run() {
    use std::os::unix::fs::PermissionsExt;

    let Some(program) = find_git() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    sample_repo(&program, &repo);

    let marker = tmp.path().join("marker");
    let script = format!("#!/bin/sh\ntouch '{}'\n", marker.display());
    let monitor = tmp.path().join("fsmonitor.sh");
    let hooks = tmp.path().join("hooks");
    write(&monitor, &script);
    for hook in [
        "post-index-change",
        "post-checkout",
        "reference-transaction",
    ] {
        write(&hooks.join(hook), &script);
        fs::set_permissions(hooks.join(hook), fs::Permissions::from_mode(0o755)).unwrap();
    }
    fs::set_permissions(&monitor, fs::Permissions::from_mode(0o755)).unwrap();
    git(
        &program,
        &repo,
        &["config", "core.fsmonitor", &monitor.to_string_lossy()],
    );
    git(
        &program,
        &repo,
        &["config", "core.hooksPath", &hooks.to_string_lossy()],
    );

    let list = list_files(&repo, &program, DEFAULT_LIMITS).unwrap();
    assert!(list.repo);
    assert!(list.entries.contains(&file("a.txt")));
    assert!(!marker.exists(), "a repository program ran");
}

#[test]
fn walks_a_plain_folder() {
    let Some(program) = find_git() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("plain");
    write(&dir.join(".secret/key.txt"), "FAKE-KEY-0000");
    write(&dir.join("node_modules/y.js"), "y");
    write(&dir.join("a/b/c.txt"), "c");

    let list = list_files(&dir, &program, DEFAULT_LIMITS).unwrap();
    assert!(!list.repo);
    assert!(!list.truncated);
    assert_eq!(
        list.entries.len(),
        as_set(&list).len(),
        "duplicates: {list:?}"
    );
    assert_eq!(
        as_set(&list),
        expected(&[folder("a"), folder("a/b"), file("a/b/c.txt")])
    );
}

#[test]
fn walk_limits() {
    let Some(program) = find_git() else { return };
    let tmp = tempfile::tempdir().unwrap();

    let deep = tmp.path().join("deep");
    let mut nested = deep.clone();
    for level in 1..=14 {
        nested.push(format!("d{level}"));
    }
    write(&nested.join("bottom.txt"), "b");
    let list = list_files(&deep, &program, DEFAULT_LIMITS).unwrap();
    assert!(!list.repo);
    assert!(list.entries.contains(&folder("d1")));
    for entry in &list.entries {
        assert!(
            entry.path.split('/').count() <= WALK_MAX_DEPTH,
            "too deep: {}",
            entry.path
        );
    }

    let wide = tmp.path().join("wide");
    fs::create_dir_all(&wide).unwrap();
    for n in 0..WALK_MAX_ENTRIES + 50 {
        fs::write(wide.join(format!("f{n:05}.txt")), "").unwrap();
    }
    let list = list_files(&wide, &program, DEFAULT_LIMITS).unwrap();
    assert!(!list.repo);
    assert!(list.truncated);
    assert_eq!(list.entries.len(), WALK_MAX_ENTRIES);
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_followed() {
    let Some(program) = find_git() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("plain");
    write(&dir.join("f.txt"), "f");
    std::os::unix::fs::symlink("/", dir.join("root")).unwrap();

    let list = list_files(&dir, &program, DEFAULT_LIMITS).unwrap();
    assert!(!list.repo);
    let named: Vec<_> = list.entries.iter().filter(|e| e.path == "root").collect();
    assert_eq!(named.len(), 1, "{list:?}");
    assert!(
        list.entries.iter().all(|e| !e.path.starts_with("root/")),
        "{list:?}"
    );
    assert!(list.entries.contains(&file("f.txt")));
}

#[cfg(unix)]
fn fake_git(dir: &Path, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let program = dir.join("git");
    write(&program, &format!("#!/bin/sh\n{body}\n"));
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    program
}

#[cfg(windows)]
fn fake_git(dir: &Path, body: &str) -> PathBuf {
    let program = dir.join("git.cmd");
    write(&program, &format!("@echo off\r\n{body}\r\n"));
    program
}

#[test]
fn slow_or_noisy_git_is_stopped() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path().join("work");
    fs::create_dir_all(&work).unwrap();

    #[cfg(unix)]
    let (slow, noisy) = ("exec sleep 5", "exec head -c 10485760 /dev/zero");
    #[cfg(windows)]
    let (slow, noisy) = (
        "powershell -NoProfile -Command \"Start-Sleep -Seconds 5\"",
        "powershell -NoProfile -Command \"[Console]::Out.Write('x' * 10MB)\"",
    );

    let sleeper = fake_git(&tmp.path().join("slow"), slow);
    let limits = Limits {
        timeout: Duration::from_millis(200),
        ..DEFAULT_LIMITS
    };
    let started = Instant::now();
    assert_eq!(
        run_git(&sleeper, &work, &["status"], limits),
        Err(GitError::TimedOut)
    );
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );

    let talker = fake_git(&tmp.path().join("noisy"), noisy);
    // A slow shell start on a loaded Windows runner must not turn the size limit into a timeout.
    let limits = Limits {
        max_output: 1024 * 1024,
        timeout: Duration::from_secs(120),
        ..DEFAULT_LIMITS
    };
    assert_eq!(
        run_git(&talker, &work, &["status"], limits),
        Err(GitError::TooLarge)
    );
}

fn sample_list() -> FileList {
    FileList {
        entries: vec![
            file("src/alpha.ts"),
            folder("alpha"),
            file("alpha/readme.md"),
            file("docs/xalpha.md"),
            file("a/l/p/h/a.txt"),
            file("beta.md"),
        ],
        truncated: false,
        repo: true,
    }
}

fn paths(entries: &[Entry]) -> Vec<&str> {
    entries.iter().map(|e| e.path.as_str()).collect()
}

#[test]
fn rank_tiers() {
    let ranked = rank(&sample_list(), "alpha", 50);
    assert_eq!(
        paths(&ranked),
        vec![
            "alpha",
            "src/alpha.ts",
            "docs/xalpha.md",
            "alpha/readme.md",
            "a/l/p/h/a.txt",
        ]
    );
    assert_eq!(paths(&rank(&sample_list(), "  ALPHA ", 50)), paths(&ranked));
}

#[test]
fn rank_with_a_slash_and_an_at() {
    let ranked = rank(&sample_list(), "@src/al", 50);
    assert_eq!(ranked, vec![file("src/alpha.ts")]);
}

#[test]
fn rank_empty_query() {
    let list = FileList {
        entries: vec![
            file("b.md"),
            file("a/z.md"),
            folder("a/b"),
            file("a/b/c.md"),
            folder("z"),
            file("c.md"),
            folder("a"),
        ],
        truncated: false,
        repo: true,
    };
    let order = vec!["a", "z", "a/b", "b.md", "c.md", "a/z.md", "a/b/c.md"];
    assert_eq!(paths(&rank(&list, "", 50)), order);
    assert_eq!(paths(&rank(&list, "@", 50)), order);
}

#[test]
fn rank_limit_is_clamped() {
    let list = FileList {
        entries: (0..300).map(|n| file(&format!("f{n:03}.txt"))).collect(),
        truncated: false,
        repo: false,
    };
    assert_eq!(rank(&list, "", 0).len(), 1);
    assert_eq!(rank(&list, "", 1000).len(), 200);
    assert_eq!(rank(&list, "f", 0).len(), 1);
}
