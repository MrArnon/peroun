use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_git::{
    ChangeStatus, DEFAULT_LIMITS, DiffLine, FileDiff, GitError, Hunk, file_diff, file_diff_full,
};
use tempfile::TempDir;

fn find_git() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["git.exe", "git"]
    } else {
        &["git"]
    };
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .filter(|candidate| candidate.is_file())
        .find(|candidate| {
            Command::new(candidate)
                .arg("--version")
                .output()
                .is_ok_and(|out| out.status.success())
        })
}

macro_rules! git_or_skip {
    () => {
        match find_git() {
            Some(git) => git,
            None => {
                eprintln!("skipped: no git program found");
                return;
            }
        }
    };
}

fn real(path: &Path) -> PathBuf {
    if cfg!(windows) {
        path.to_path_buf()
    } else {
        fs::canonicalize(path).unwrap()
    }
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
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn repo(tmp: &TempDir, git: &Path) -> PathBuf {
    let dir = tmp.path().join("repo");
    fs::create_dir_all(&dir).unwrap();
    let dir = real(&dir);
    sh(git, &dir, &["init", "-q"]);
    dir
}

fn commit_all(git: &Path, dir: &Path) {
    sh(git, dir, &["add", "-A"]);
    sh(git, dir, &["commit", "-q", "-m", "synthetic commit"]);
}

fn write(dir: &Path, rel: &str, body: impl AsRef<[u8]>) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, body).unwrap();
}

fn full(dir: &Path, git: &Path, path: &str) -> FileDiff {
    file_diff_full(dir, git, path, DEFAULT_LIMITS).expect("file_diff_full succeeds")
}

fn numbered(lines: std::ops::RangeInclusive<u32>) -> String {
    lines.map(|i| format!("fake line {i}\n")).collect()
}

fn only_hunk(d: &FileDiff) -> &Hunk {
    assert_eq!(d.hunks.len(), 1, "{d:?}");
    &d.hunks[0]
}

fn old_side(hunk: &Hunk) -> Vec<&DiffLine> {
    hunk.lines.iter().filter(|l| l.op != '+').collect()
}

fn new_side(hunk: &Hunk) -> Vec<&DiffLine> {
    hunk.lines.iter().filter(|l| l.op != '-').collect()
}

fn texts<'a>(lines: &[&'a DiffLine]) -> Vec<&'a str> {
    lines.iter().map(|l| l.text.as_str()).collect()
}

fn assert_numbers_count_up(hunk: &Hunk) {
    let old: Vec<Option<u32>> = old_side(hunk).iter().map(|l| l.old_no).collect();
    let new: Vec<Option<u32>> = new_side(hunk).iter().map(|l| l.new_no).collect();
    let expect = |n: usize| (1..=n as u32).map(Some).collect::<Vec<_>>();
    assert_eq!(old, expect(old.len()), "old numbers in {hunk:?}");
    assert_eq!(new, expect(new.len()), "new numbers in {hunk:?}");
    for l in &hunk.lines {
        match l.op {
            '-' => assert_eq!(l.new_no, None, "{l:?}"),
            '+' => assert_eq!(l.old_no, None, "{l:?}"),
            ' ' => {}
            other => panic!("unexpected op {other:?}"),
        }
    }
}

fn file_lines(body: &str) -> Vec<&str> {
    body.lines().collect()
}

#[test]
fn whole_file_is_one_hunk() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    let before = numbered(1..=30);
    write(&dir, "w.txt", &before);
    commit_all(&git, &dir);
    let after = before
        .replace("fake line 3\n", "fake line THREE\n")
        .replace("fake line 20\n", "fake line TWENTY\n");
    write(&dir, "w.txt", &after);

    let d = full(&dir, &git, "w.txt");
    assert_eq!(d.path, "w.txt");
    assert_eq!(d.status, ChangeStatus::Modified);
    assert!(!d.binary && !d.too_large);
    let hunk = only_hunk(&d);
    assert_eq!(
        (
            hunk.old_start,
            hunk.old_lines,
            hunk.new_start,
            hunk.new_lines
        ),
        (1, 30, 1, 30)
    );
    assert_eq!(hunk.lines.len(), 32);
    assert_eq!(texts(&new_side(hunk)), file_lines(&after));
    assert_eq!(texts(&old_side(hunk)), file_lines(&before));
    let removed: Vec<(u32, &str)> = hunk
        .lines
        .iter()
        .filter(|l| l.op == '-')
        .map(|l| (l.old_no.unwrap(), l.text.as_str()))
        .collect();
    assert_eq!(removed, [(3, "fake line 3"), (20, "fake line 20")]);
    let added: Vec<(u32, &str)> = hunk
        .lines
        .iter()
        .filter(|l| l.op == '+')
        .map(|l| (l.new_no.unwrap(), l.text.as_str()))
        .collect();
    assert_eq!(added, [(3, "fake line THREE"), (20, "fake line TWENTY")]);
    assert_numbers_count_up(hunk);
}

#[test]
fn unchanged_file_has_no_hunks() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "same.txt", numbered(1..=12));
    commit_all(&git, &dir);

    let d = full(&dir, &git, "same.txt");
    assert_eq!(d.path, "same.txt");
    assert_eq!(d.status, ChangeStatus::Modified);
    assert!(!d.binary && !d.too_large);
    assert!(d.hunks.is_empty(), "{d:?}");
    assert_eq!(
        Ok(d),
        file_diff(&dir, &git, "same.txt", DEFAULT_LIMITS),
        "differs from file_diff"
    );
}

fn assert_all_added(d: &FileDiff, body: &str) {
    assert!(!d.binary && !d.too_large, "{d:?}");
    let hunk = only_hunk(d);
    assert!(hunk.lines.iter().all(|l| l.op == '+'), "{hunk:?}");
    assert_eq!(texts(&new_side(hunk)), file_lines(body));
    assert_eq!(hunk.new_start, 1);
    assert_eq!(hunk.new_lines as usize, file_lines(body).len());
    assert_numbers_count_up(hunk);
}

#[test]
fn empty_tree_base() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    let body = numbered(1..=8);
    write(&dir, "first.txt", &body);
    sh(&git, &dir, &["add", "first.txt"]);

    let d = full(&dir, &git, "first.txt");
    assert_eq!(d.path, "first.txt");
    assert_eq!(d.status, ChangeStatus::Added);
    assert_all_added(&d, &body);
}

#[test]
fn untracked_is_all_added() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "kept.txt", "kept\n");
    commit_all(&git, &dir);
    let body = numbered(1..=6);
    write(&dir, "fresh.txt", &body);

    let d = full(&dir, &git, "fresh.txt");
    assert_eq!(d.path, "fresh.txt");
    assert_eq!(d.status, ChangeStatus::Untracked);
    assert_all_added(&d, &body);
}

#[test]
fn renames_keep_the_old_side() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    let before = numbered(1..=12);
    write(&dir, "old-name.txt", &before);
    commit_all(&git, &dir);
    sh(&git, &dir, &["mv", "old-name.txt", "new-name.txt"]);
    let after = before.replace("fake line 7\n", "fake line SEVEN\n");
    write(&dir, "new-name.txt", &after);
    sh(&git, &dir, &["add", "new-name.txt"]);

    let d = full(&dir, &git, "new-name.txt");
    assert_eq!(d.path, "new-name.txt");
    let three = file_diff(&dir, &git, "new-name.txt", DEFAULT_LIMITS).unwrap();
    assert_eq!(d.status, three.status);
    assert!(!d.binary && !d.too_large);
    let hunk = only_hunk(&d);
    assert_eq!(texts(&old_side(hunk)), file_lines(&before));
    assert_eq!(texts(&new_side(hunk)), file_lines(&after));
    let changed: Vec<(char, &str)> = hunk
        .lines
        .iter()
        .filter(|l| l.op != ' ')
        .map(|l| (l.op, l.text.as_str()))
        .collect();
    assert_eq!(changed, [('-', "fake line 7"), ('+', "fake line SEVEN")]);
    assert_numbers_count_up(hunk);
}

#[test]
fn limits_are_the_changes_limits() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    let before: String = (1..=20_001).map(|i| format!("fake row {i}\n")).collect();
    write(&dir, "big.txt", &before);
    commit_all(&git, &dir);
    write(&dir, "big.txt", before.replace("fake row", "FAKE ROW"));

    let d = full(&dir, &git, "big.txt");
    assert_eq!(d.path, "big.txt");
    assert_eq!(d.status, ChangeStatus::Modified);
    assert!(d.too_large, "not marked too large");
    assert!(!d.binary);
    assert!(d.hunks.is_empty());
}

#[test]
fn whole_file_in_a_subfolder() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    let before = numbered(1..=50);
    write(&dir, "root.txt", "root\n");
    write(&dir, "src/shrunk.txt", &before);
    commit_all(&git, &dir);
    let after = numbered(1..=10);
    write(&dir, "src/shrunk.txt", &after);
    write(&dir, "root.txt", "root\nchanged\n");

    let src = dir.join("src");
    let d = full(&src, &git, "shrunk.txt");
    assert_eq!(d.path, "shrunk.txt");
    assert_eq!(d.status, ChangeStatus::Modified);
    assert!(!d.binary && !d.too_large);
    let hunk = only_hunk(&d);
    assert_eq!(
        (
            hunk.old_start,
            hunk.old_lines,
            hunk.new_start,
            hunk.new_lines
        ),
        (1, 50, 1, 10)
    );
    assert_eq!(texts(&old_side(hunk)), file_lines(&before));
    assert_eq!(texts(&new_side(hunk)), file_lines(&after));
    assert_eq!(hunk.lines.iter().filter(|l| l.op == '-').count(), 40);
    assert_eq!(hunk.lines.iter().filter(|l| l.op == '+').count(), 0);
    assert_numbers_count_up(hunk);
}

#[cfg(unix)]
fn marker_script(dir: &Path, name: &str, marker: &Path, tail: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script = dir.join(name);
    let body = format!("#!/bin/sh\ntouch '{}'\n{tail}\n", marker.display());
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[cfg(unix)]
#[test]
fn repository_programs_never_run() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    let tools = real(tmp.path()).join("tools");
    fs::create_dir_all(&tools).unwrap();
    write(&dir, ".gitattributes", "*.txt diff=evil\n");
    write(&dir, "a.txt", "one\n");
    commit_all(&git, &dir);

    let markers = [
        tools.join("external-ran"),
        tools.join("textconv-ran"),
        tools.join("fsmonitor-ran"),
    ];
    let external = marker_script(&tools, "external.sh", &markers[0], "exit 0");
    let textconv = marker_script(&tools, "textconv.sh", &markers[1], "cat \"$1\"");
    let fsmonitor = marker_script(&tools, "fsmonitor.sh", &markers[2], "exit 0");
    for (key, script) in [
        ("diff.external", &external),
        ("diff.evil.textconv", &textconv),
        ("core.fsmonitor", &fsmonitor),
    ] {
        sh(&git, &dir, &["config", key, script.to_str().unwrap()]);
    }
    write(&dir, "a.txt", "one\ntwo\n");
    write(&dir, "u.txt", "untracked\n");

    let d = full(&dir, &git, "a.txt");
    let hunk = only_hunk(&d);
    let lines: Vec<(char, &str)> = hunk.lines.iter().map(|l| (l.op, l.text.as_str())).collect();
    assert_eq!(lines, [(' ', "one"), ('+', "two")]);
    full(&dir, &git, "u.txt");

    for marker in &markers {
        assert!(!marker.exists(), "{} was run", marker.display());
    }
}

#[test]
fn ignored_files_are_refused() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, ".gitignore", ".env\nbuild/\n");
    write(&dir, "a.txt", "one\n");
    commit_all(&git, &dir);
    write(&dir, ".env", "FAKE_TOKEN=not-a-real-secret\n");
    write(&dir, "build/out.txt", "fake build output\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir.join(".env"), fs::Permissions::from_mode(0o000)).unwrap();
    }

    for path in [".env", "build/out.txt"] {
        assert_eq!(
            file_diff_full(&dir, &git, path, DEFAULT_LIMITS),
            Err(GitError::Ignored),
            "{path}"
        );
    }
}

#[test]
fn crlf_lines() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "w.txt", "alpha\r\nbeta\r\ngamma\r\ndelta\r\n");
    commit_all(&git, &dir);
    write(&dir, "w.txt", "alpha\r\nBETA\r\ngamma\r\ndelta\r\n");
    write(&dir, "fresh.txt", "one\r\ntwo\r\n");

    let d = full(&dir, &git, "w.txt");
    let hunk = only_hunk(&d);
    assert!(
        hunk.lines.iter().all(|l| !l.text.contains('\r')),
        "{hunk:?}"
    );
    let lines: Vec<(char, &str)> = hunk.lines.iter().map(|l| (l.op, l.text.as_str())).collect();
    assert_eq!(
        lines,
        [
            (' ', "alpha"),
            ('-', "beta"),
            ('+', "BETA"),
            (' ', "gamma"),
            (' ', "delta"),
        ]
    );

    let fresh = full(&dir, &git, "fresh.txt");
    assert_eq!(texts(&new_side(only_hunk(&fresh))), ["one", "two"]);
}
