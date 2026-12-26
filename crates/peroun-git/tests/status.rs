use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use peroun_git::{
    ChangeStatus, DEFAULT_LIMITS, FileDiff, GitError, MAX_STATUS_ENTRIES, Side, Status,
    StatusEntry, StatusMark, file_diff_side, status,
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

fn run(git: &Path, dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(git)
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
            "-c",
            "merge.conflictStyle=merge",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs")
}

fn sh(git: &Path, dir: &Path, args: &[&str]) -> String {
    let out = run(git, dir, args);
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn repo_on(tmp: &TempDir, git: &Path, branch: &str) -> PathBuf {
    let dir = tmp.path().join("repo");
    fs::create_dir_all(&dir).unwrap();
    let dir = real(&dir);
    sh(git, &dir, &["init", "-q", "-b", branch]);
    dir
}

fn repo(tmp: &TempDir, git: &Path) -> PathBuf {
    repo_on(tmp, git, "main")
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

fn read_status(dir: &Path, git: &Path) -> Status {
    status(dir, git, DEFAULT_LIMITS).expect("status succeeds")
}

fn entry<'a>(got: &'a Status, path: &str) -> &'a StatusEntry {
    got.entries
        .iter()
        .find(|e| e.path == path)
        .unwrap_or_else(|| panic!("{path} missing from {got:?}"))
}

fn paths_of(got: &Status) -> Vec<&str> {
    let mut paths: Vec<&str> = got.entries.iter().map(|e| e.path.as_str()).collect();
    paths.sort_unstable();
    paths
}

fn marks(e: &StatusEntry) -> (Option<StatusMark>, Option<StatusMark>) {
    (e.staged, e.unstaged)
}

fn side(dir: &Path, git: &Path, path: &str, which: Side) -> FileDiff {
    file_diff_side(dir, git, path, which, DEFAULT_LIMITS)
        .unwrap_or_else(|e| panic!("{which:?} diff of {path} failed: {e:?}"))
}

fn changed_lines(d: &FileDiff) -> Vec<(char, String)> {
    d.hunks
        .iter()
        .flat_map(|h| &h.lines)
        .filter(|l| l.op != ' ')
        .map(|l| (l.op, l.text.clone()))
        .collect()
}

fn all_lines(d: &FileDiff) -> Vec<(char, String, Option<u32>, Option<u32>)> {
    d.hunks
        .iter()
        .flat_map(|h| &h.lines)
        .map(|l| (l.op, l.text.clone(), l.old_no, l.new_no))
        .collect()
}

fn added(texts: &[&str]) -> Vec<(char, String)> {
    texts.iter().map(|t| ('+', t.to_string())).collect()
}

fn set_mtime(path: &Path, when: SystemTime) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(when)
        .unwrap();
}

#[test]
fn staged_and_unstaged_marks() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "one\n");
    write(&dir, "gone.txt", "fake gone\n");
    commit_all(&git, &dir);

    write(&dir, "new.txt", "fake new\n");
    sh(&git, &dir, &["add", "new.txt"]);
    write(&dir, "a.txt", "one\ntwo\n");
    sh(&git, &dir, &["rm", "-q", "gone.txt"]);

    let got = read_status(&dir, &git);
    assert!(got.repo);
    assert!(!got.truncated);
    assert_eq!(paths_of(&got), ["a.txt", "gone.txt", "new.txt"]);
    assert_eq!(
        marks(entry(&got, "new.txt")),
        (Some(StatusMark::Added), None)
    );
    assert_eq!(
        marks(entry(&got, "a.txt")),
        (None, Some(StatusMark::Modified))
    );
    assert_eq!(
        marks(entry(&got, "gone.txt")),
        (Some(StatusMark::Deleted), None)
    );
    for e in &got.entries {
        assert!(!e.untracked && !e.ignored && !e.conflicted, "{e:?}");
        assert_eq!(e.old_path, None, "{e:?}");
    }
}

#[test]
fn both_sides_of_one_file() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "f.txt", "one\n");
    commit_all(&git, &dir);
    write(&dir, "f.txt", "one\ntwo\n");
    sh(&git, &dir, &["add", "f.txt"]);
    write(&dir, "f.txt", "one\ntwo\nthree\n");

    let got = read_status(&dir, &git);
    assert_eq!(got.entries.len(), 1, "{got:?}");
    assert_eq!(
        got.entries[0],
        StatusEntry {
            path: "f.txt".to_string(),
            old_path: None,
            staged: Some(StatusMark::Modified),
            unstaged: Some(StatusMark::Modified),
            untracked: false,
            ignored: false,
            conflicted: false,
        }
    );
}

#[test]
fn untracked_and_ignored() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, ".gitignore", "build/\n*.log\n");
    write(&dir, "kept.txt", "fake kept\n");
    commit_all(&git, &dir);

    write(&dir, "new.txt", "fake untracked\n");
    write(&dir, "deep/inner/n.txt", "fake untracked too\n");
    write(&dir, "run.log", "fake log\n");
    for i in 0..1_000 {
        write(&dir, &format!("build/out-{i:04}.o"), "fake object\n");
    }

    let got = read_status(&dir, &git);
    assert_eq!(
        paths_of(&got),
        ["build/", "deep/inner/n.txt", "new.txt", "run.log"]
    );
    for path in ["new.txt", "deep/inner/n.txt"] {
        let e = entry(&got, path);
        assert!(e.untracked && !e.ignored, "{e:?}");
        assert_eq!(marks(e), (None, None), "{e:?}");
    }
    for path in ["build/", "run.log"] {
        let e = entry(&got, path);
        assert!(e.ignored && !e.untracked, "{e:?}");
        assert_eq!(marks(e), (None, None), "{e:?}");
    }
    assert!(!got.truncated);
}

#[test]
fn renames_have_the_old_path() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a", "fake line one\nfake line two\nfake line three\n");
    commit_all(&git, &dir);
    sh(&git, &dir, &["mv", "a", "b"]);

    let got = read_status(&dir, &git);
    assert_eq!(
        got.entries,
        [StatusEntry {
            path: "b".to_string(),
            old_path: Some("a".to_string()),
            staged: Some(StatusMark::Renamed),
            unstaged: None,
            untracked: false,
            ignored: false,
            conflicted: false,
        }]
    );
}

#[test]
fn conflicts_are_marked() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "c.txt", "base\n");
    commit_all(&git, &dir);
    sh(&git, &dir, &["checkout", "-q", "-b", "fake-other"]);
    write(&dir, "c.txt", "theirs\n");
    commit_all(&git, &dir);
    sh(&git, &dir, &["checkout", "-q", "main"]);
    write(&dir, "c.txt", "ours\n");
    commit_all(&git, &dir);
    let merge = run(&git, &dir, &["merge", "-q", "--no-edit", "fake-other"]);
    assert!(!merge.status.success(), "the merge should conflict");

    let got = read_status(&dir, &git);
    assert_eq!(got.branch.as_deref(), Some("main"));
    let c = entry(&got, "c.txt");
    assert!(c.conflicted, "{c:?}");
    assert_eq!(
        marks(c),
        (Some(StatusMark::Modified), Some(StatusMark::Modified))
    );
    assert!(!c.untracked && !c.ignored);
}

#[test]
fn branch_or_detached() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "one\n");
    commit_all(&git, &dir);
    assert_eq!(read_status(&dir, &git).branch.as_deref(), Some("main"));

    let head = sh(&git, &dir, &["rev-parse", "HEAD"]);
    let short = &head.trim()[..7];
    assert!(short.chars().all(|c| c.is_ascii_hexdigit()));
    sh(&git, &dir, &["checkout", "-q", "--detach"]);
    let detached = read_status(&dir, &git);
    assert_eq!(detached.branch, Some(format!("detached at {short}")));

    let fresh_tmp = TempDir::new().unwrap();
    let fresh = repo_on(&fresh_tmp, &git, "fake-first-branch");
    write(&fresh, "n.txt", "fake new\n");
    let got = read_status(&fresh, &git);
    assert!(got.repo);
    assert_eq!(got.branch.as_deref(), Some("fake-first-branch"));
    assert!(entry(&got, "n.txt").untracked);
}

#[test]
fn not_a_repository() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = real(tmp.path()).join("plain");
    fs::create_dir_all(&dir).unwrap();
    write(&dir, "a.txt", "one\n");

    let got = read_status(&dir, &git);
    assert!(!got.repo);
    assert!(got.entries.is_empty(), "{got:?}");
    assert!(!got.truncated);
}

#[test]
fn status_does_not_write_the_index() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "f.txt", "same content\n");
    write(&dir, "g.txt", "other content\n");
    commit_all(&git, &dir);

    let index = dir.join(".git").join("index");
    let hour_ago = SystemTime::now() - Duration::from_secs(3_600);
    set_mtime(&dir.join("f.txt"), hour_ago - Duration::from_secs(60));
    set_mtime(&dir.join("g.txt"), hour_ago - Duration::from_secs(60));
    set_mtime(&index, hour_ago);
    write(&dir, "f.txt", "same content\n");

    let before = fs::metadata(&index).unwrap();
    let bytes = fs::read(&index).unwrap();
    let got = read_status(&dir, &git);
    assert!(got.repo);
    let after = fs::metadata(&index).unwrap();
    assert_eq!(after.len(), before.len());
    assert_eq!(after.modified().unwrap(), before.modified().unwrap());
    assert_eq!(fs::read(&index).unwrap(), bytes);
    assert!(!dir.join(".git").join("index.lock").exists());
}

#[test]
fn status_is_bounded() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "tracked.txt", "one\n");
    commit_all(&git, &dir);
    write(&dir, "tracked.txt", "one\ntwo\n");
    for i in 0..10_050 {
        write(&dir, &format!("u{:02}/f{i:05}.txt", i / 500), "fake\n");
    }

    assert_eq!(MAX_STATUS_ENTRIES, 10_000);
    let got = read_status(&dir, &git);
    assert!(got.truncated);
    assert_eq!(got.entries.len(), MAX_STATUS_ENTRIES);
    assert_eq!(
        marks(entry(&got, "tracked.txt")),
        (None, Some(StatusMark::Modified))
    );
    let untracked = got.entries.iter().filter(|e| e.untracked).count();
    assert_eq!(untracked, MAX_STATUS_ENTRIES - 1);
}

#[test]
fn paths_are_relative_to_the_folder() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, ".gitignore", "*.log\n");
    write(&dir, "r.txt", "root\n");
    write(&dir, "src/x.ts", "export const x = 1;\n");
    write(&dir, "src/inner/y.ts", "export const y = 1;\n");
    write(&dir, "srcfake/z.ts", "export const z = 1;\n");
    commit_all(&git, &dir);
    write(&dir, "r.txt", "root\nchanged\n");
    write(&dir, "u.txt", "untracked at the root\n");
    write(&dir, "root.log", "fake ignored at the root\n");
    write(&dir, "srcfake/z.ts", "export const z = 2;\n");
    write(&dir, "src/x.ts", "export const x = 2;\n");
    write(&dir, "src/inner/y.ts", "export const y = 2;\n");
    sh(&git, &dir, &["add", "src/inner/y.ts"]);
    write(&dir, "src/new.ts", "export const n = 1;\n");
    write(&dir, "src/debug.log", "fake ignored inside\n");

    let got = read_status(&dir.join("src"), &git);
    assert!(got.repo);
    assert_eq!(got.branch.as_deref(), Some("main"));
    assert_eq!(
        paths_of(&got),
        ["debug.log", "inner/y.ts", "new.ts", "x.ts"]
    );
    assert_eq!(
        marks(entry(&got, "x.ts")),
        (None, Some(StatusMark::Modified))
    );
    assert_eq!(
        marks(entry(&got, "inner/y.ts")),
        (Some(StatusMark::Modified), None)
    );
    assert!(entry(&got, "new.ts").untracked);
    assert!(entry(&got, "debug.log").ignored);
}

#[test]
fn staged_diff_is_index_against_head() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "f.txt", "a\n");
    commit_all(&git, &dir);
    write(&dir, "f.txt", "a\nb\n");
    sh(&git, &dir, &["add", "f.txt"]);
    write(&dir, "f.txt", "a\nb\nc\n");

    let staged = side(&dir, &git, "f.txt", Side::Staged);
    assert_eq!(staged.path, "f.txt");
    assert_eq!(staged.status, ChangeStatus::Modified);
    assert!(!staged.binary && !staged.too_large);
    assert_eq!(changed_lines(&staged), added(&["b"]));

    let unstaged = side(&dir, &git, "f.txt", Side::Unstaged);
    assert_eq!(unstaged.path, "f.txt");
    assert_eq!(unstaged.status, ChangeStatus::Modified);
    assert!(!unstaged.binary && !unstaged.too_large);
    assert_eq!(changed_lines(&unstaged), added(&["c"]));
    assert_eq!(
        all_lines(&unstaged),
        [
            (' ', "a".to_string(), Some(1), Some(1)),
            (' ', "b".to_string(), Some(2), Some(2)),
            ('+', "c".to_string(), None, Some(3)),
        ]
    );
}

#[test]
fn staged_diff_before_the_first_commit() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "n.txt", "first\nsecond\n");
    sh(&git, &dir, &["add", "n.txt"]);

    let d = side(&dir, &git, "n.txt", Side::Staged);
    assert_eq!(d.path, "n.txt");
    assert_eq!(d.status, ChangeStatus::Added);
    assert!(!d.binary && !d.too_large);
    assert_eq!(d.hunks.len(), 1);
    assert_eq!(
        all_lines(&d),
        [
            ('+', "first".to_string(), None, Some(1)),
            ('+', "second".to_string(), None, Some(2)),
        ]
    );
}

#[test]
fn untracked_unstaged_diff_is_all_added() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "kept.txt", "fake kept\n");
    commit_all(&git, &dir);
    write(&dir, "notes.txt", "one\ntwo\nthree\n");

    let d = side(&dir, &git, "notes.txt", Side::Unstaged);
    assert_eq!(d.path, "notes.txt");
    assert!(!d.binary && !d.too_large);
    assert_eq!(d.hunks.len(), 1);
    assert_eq!((d.hunks[0].new_start, d.hunks[0].new_lines), (1, 3));
    assert_eq!(
        all_lines(&d),
        [
            ('+', "one".to_string(), None, Some(1)),
            ('+', "two".to_string(), None, Some(2)),
            ('+', "three".to_string(), None, Some(3)),
        ]
    );
}

#[test]
fn side_diffs_keep_the_limits() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    let before: String = (1..=25_000).map(|i| format!("fake line {i}\n")).collect();
    write(&dir, "big.txt", &before);
    write(&dir, "wide.txt", &before);
    commit_all(&git, &dir);
    write(&dir, "big.txt", before.replace("fake", "FAKE"));
    sh(&git, &dir, &["add", "big.txt"]);
    write(&dir, "wide.txt", before.replace("line", "LINE"));

    let staged = side(&dir, &git, "big.txt", Side::Staged);
    assert_eq!(staged.path, "big.txt");
    assert!(staged.too_large);
    assert!(staged.hunks.is_empty());

    let unstaged = side(&dir, &git, "wide.txt", Side::Unstaged);
    assert!(unstaged.too_large);
    assert!(unstaged.hunks.is_empty());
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
    write(&dir, "build/out.txt", "fake output\n");

    for path in [".env", "build/out.txt"] {
        for which in [Side::Staged, Side::Unstaged] {
            assert_eq!(
                file_diff_side(&dir, &git, path, which, DEFAULT_LIMITS),
                Err(GitError::Ignored),
                "{which:?} diff of {path}"
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn repository_programs_never_run() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let base = real(tmp.path());
    let dir = base.join("hostile");
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/editor/make-hostile-repo.sh");
    let made = Command::new("sh")
        .arg(&script)
        .arg(&dir)
        .output()
        .expect("the fixture script runs");
    assert!(
        made.status.success(),
        "fixture failed: {}",
        String::from_utf8_lossy(&made.stderr)
    );

    let delta = dir.join("delta.txt");
    fs::write(&delta, "fake staged\n").unwrap();
    set_mtime(&delta, SystemTime::now() - Duration::from_secs(3_600));
    sh(
        &git,
        &dir,
        &["-c", "core.fsmonitor=false", "add", "delta.txt"],
    );
    let log = base.join("markers.log");
    let _ = fs::remove_file(&log);

    let got = read_status(&dir, &git);
    assert_eq!(got.branch.as_deref(), Some("main"));
    assert_eq!(paths_of(&got), ["beta.txt", "delta.txt", "gamma.txt"]);
    assert_eq!(
        marks(entry(&got, "beta.txt")),
        (None, Some(StatusMark::Modified))
    );
    assert_eq!(
        marks(entry(&got, "delta.txt")),
        (Some(StatusMark::Added), None)
    );
    assert!(entry(&got, "gamma.txt").untracked);

    let staged = side(&dir, &git, "delta.txt", Side::Staged);
    assert_eq!(changed_lines(&staged), added(&["fake staged"]));
    let unstaged = side(&dir, &git, "beta.txt", Side::Unstaged);
    assert_eq!(
        changed_lines(&unstaged),
        [('-', "beta".to_string()), ('+', "beta changed".to_string())]
    );
    let untracked = side(&dir, &git, "gamma.txt", Side::Unstaged);
    assert_eq!(changed_lines(&untracked), added(&["gamma"]));

    let ran = fs::read_to_string(&log).unwrap_or_default();
    assert!(!log.exists(), "repository programs ran: {ran}");
}
