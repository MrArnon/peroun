use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_git::{
    ChangeList, ChangeStatus, ChangedFile, DEFAULT_LIMITS, DiffLine, FileDiff, GitError, Hunk,
    changes, file_diff, parse_patch,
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

fn list(dir: &Path, git: &Path, paths: Option<&[String]>) -> ChangeList {
    changes(dir, git, paths, DEFAULT_LIMITS).expect("changes succeed")
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn paths_of(list: &ChangeList) -> Vec<&str> {
    list.files.iter().map(|f| f.path.as_str()).collect()
}

fn entry<'a>(list: &'a ChangeList, path: &str) -> &'a ChangedFile {
    list.files
        .iter()
        .find(|f| f.path == path)
        .unwrap_or_else(|| panic!("{path} missing from {list:?}"))
}

fn diff(dir: &Path, git: &Path, path: &str) -> FileDiff {
    file_diff(dir, git, path, DEFAULT_LIMITS).expect("file_diff succeeds")
}

fn ops(hunk: &Hunk) -> Vec<char> {
    hunk.lines.iter().map(|l| l.op).collect()
}

fn line(op: char, text: &str, old_no: Option<u32>, new_no: Option<u32>) -> DiffLine {
    DiffLine {
        op,
        text: text.to_string(),
        old_no,
        new_no,
    }
}

fn numbered(lines: std::ops::RangeInclusive<u32>) -> String {
    lines.map(|i| format!("{i}\n")).collect()
}

#[test]
fn statuses_and_counts() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "one\ntwo\nthree\n");
    write(&dir, "b.txt", "bee\n");
    write(&dir, "c.txt", "sea one\nsea two\nsea three\n");
    commit_all(&git, &dir);

    write(&dir, "a.txt", "one\nthree\nfour\nfive\n");
    write(&dir, "e.txt", "new\n");
    sh(&git, &dir, &["add", "e.txt"]);
    fs::remove_file(dir.join("b.txt")).unwrap();
    sh(&git, &dir, &["mv", "c.txt", "c2.txt"]);
    write(&dir, "f.txt", "x\ny\nz\n");

    let got = list(&dir, &git, None);

    assert!(got.repo);
    assert!(!got.truncated);
    assert!(got.ignored.is_empty());
    assert_eq!(
        paths_of(&got),
        ["a.txt", "b.txt", "c2.txt", "e.txt", "f.txt"]
    );

    let a = entry(&got, "a.txt");
    assert_eq!(a.status, ChangeStatus::Modified);
    assert_eq!((a.additions, a.deletions), (Some(2), Some(1)));
    assert!(!a.binary);
    assert_eq!(a.old_path, None);

    let b = entry(&got, "b.txt");
    assert_eq!(b.status, ChangeStatus::Deleted);
    assert_eq!(b.deletions, Some(1));

    let c = entry(&got, "c2.txt");
    assert_eq!(c.status, ChangeStatus::Renamed);
    assert_eq!(c.old_path.as_deref(), Some("c.txt"));

    let e = entry(&got, "e.txt");
    assert_eq!(e.status, ChangeStatus::Added);
    assert_eq!(e.additions, Some(1));

    let f = entry(&got, "f.txt");
    assert_eq!(f.status, ChangeStatus::Untracked);
    assert_eq!(f.additions, Some(3));
    assert!(!f.binary);
}

#[test]
fn paths_filter_and_ignored() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, ".gitignore", ".env\n");
    write(&dir, "a.txt", "one\n");
    write(&dir, "b.txt", "bee\n");
    commit_all(&git, &dir);

    write(&dir, "a.txt", "one\ntwo\n");
    write(&dir, "b.txt", "bee\nbee\n");
    write(&dir, "f.txt", "x\n");
    write(&dir, ".env", "FAKE_TOKEN=not-a-real-secret\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir.join(".env"), fs::Permissions::from_mode(0o000)).unwrap();
    }

    let asked = strings(&["a.txt", ".env", "f.txt"]);
    let got = list(&dir, &git, Some(&asked));

    assert!(got.repo);
    assert_eq!(paths_of(&got), ["a.txt", "f.txt"]);
    assert_eq!(got.ignored, [".env"]);
    assert_eq!(entry(&got, "a.txt").status, ChangeStatus::Modified);
    assert_eq!(entry(&got, "f.txt").status, ChangeStatus::Untracked);

    assert_eq!(
        file_diff(&dir, &git, ".env", DEFAULT_LIMITS),
        Err(GitError::Ignored)
    );
}

fn assert_refused(dir: &Path, git: &Path, path: &str) {
    let asked = strings(&[path]);
    assert_eq!(
        changes(dir, git, Some(&asked), DEFAULT_LIMITS),
        Err(GitError::InvalidPath),
        "changes accepted {path:?}"
    );
    assert_eq!(
        file_diff(dir, git, path, DEFAULT_LIMITS),
        Err(GitError::InvalidPath),
        "file_diff accepted {path:?}"
    );
}

#[test]
fn paths_must_stay_inside() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "one\n");
    commit_all(&git, &dir);
    write(tmp.path(), "x", "outside\n");
    write(tmp.path(), "outside/secret.txt", "fake secret\n");

    let absolute = if cfg!(windows) {
        "C:\\Windows\\win.ini"
    } else {
        "/etc/hosts"
    };
    for path in ["../x", absolute, "a/../../x"] {
        assert_refused(&dir, &git, path);
    }

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(tmp.path().join("outside"), dir.join("link")).unwrap();
        assert_refused(&dir, &git, "link/secret.txt");
    }
}

#[test]
fn glob_characters_are_literal() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    for name in ["[ab].txt", "a.txt", "b.txt"] {
        write(&dir, name, "one\n");
    }
    commit_all(&git, &dir);
    for name in ["[ab].txt", "a.txt", "b.txt"] {
        write(&dir, name, "one\ntwo\n");
    }

    let star = list(&dir, &git, Some(&strings(&["*.txt"])));
    assert!(star.files.is_empty(), "{star:?}");
    assert!(star.ignored.is_empty());

    let bracket = list(&dir, &git, Some(&strings(&["[ab].txt"])));
    assert_eq!(paths_of(&bracket), ["[ab].txt"]);
    assert_eq!(bracket.files[0].status, ChangeStatus::Modified);
}

#[test]
fn repository_without_commits() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "n.txt", "first\nsecond\n");
    sh(&git, &dir, &["add", "n.txt"]);

    let got = list(&dir, &git, None);
    assert!(got.repo);
    assert_eq!(paths_of(&got), ["n.txt"]);
    assert_eq!(got.files[0].status, ChangeStatus::Added);
    assert_eq!(got.files[0].additions, Some(2));

    let d = diff(&dir, &git, "n.txt");
    assert_eq!(d.path, "n.txt");
    assert_eq!(d.status, ChangeStatus::Added);
    assert!(!d.binary && !d.too_large);
    assert_eq!(d.hunks.len(), 1);
    assert_eq!(
        d.hunks[0].lines,
        [
            line('+', "first", None, Some(1)),
            line('+', "second", None, Some(2)),
        ]
    );
}

#[test]
fn not_a_repository() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = real(tmp.path()).join("plain");
    fs::create_dir_all(&dir).unwrap();
    write(&dir, "a.txt", "one\n");

    assert_eq!(
        list(&dir, &git, None),
        ChangeList {
            repo: false,
            files: vec![],
            ignored: vec![],
            truncated: false,
        }
    );
}

#[test]
fn relative_to_a_subfolder() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "r.txt", "root\n");
    write(&dir, "src/x.ts", "export const x = 1;\n");
    commit_all(&git, &dir);
    write(&dir, "r.txt", "root\nchanged\n");
    write(&dir, "u.txt", "untracked at the root\n");
    write(&dir, "src/x.ts", "export const x = 2;\n");

    let src = dir.join("src");
    let got = list(&src, &git, None);
    assert!(got.repo);
    assert_eq!(paths_of(&got), ["x.ts"]);
    assert_eq!(got.files[0].status, ChangeStatus::Modified);
    assert_eq!(
        (got.files[0].additions, got.files[0].deletions),
        (Some(1), Some(1))
    );

    let d = diff(&src, &git, "x.ts");
    assert_eq!(d.path, "x.ts");
    assert_eq!(d.status, ChangeStatus::Modified);
    assert_eq!(d.hunks.len(), 1);
}

fn printed_headers(git: &Path, dir: &Path, path: &str) -> Vec<String> {
    let out = Command::new(git)
        .args([
            "diff",
            "--no-color",
            "--no-ext-diff",
            "-U3",
            "HEAD",
            "--",
            path,
        ])
        .current_dir(dir)
        .output()
        .expect("git diff runs");
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .filter(|l| l.starts_with("@@"))
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect()
}

#[test]
fn diff_hunks() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "m.txt", numbered(1..=20));
    write(&dir, "w.txt", "alpha\r\nbeta\r\ngamma\r\n");
    commit_all(&git, &dir);
    let edited = numbered(1..=20)
        .replace("\n2\n", "\n22222\n")
        .replace("\n18\n", "\n181818\n");
    write(&dir, "m.txt", edited);
    write(&dir, "w.txt", "alpha\r\nBETA\r\ngamma\r\n");

    let d = diff(&dir, &git, "m.txt");
    assert_eq!(d.status, ChangeStatus::Modified);
    assert!(!d.binary && !d.too_large);
    let headers: Vec<String> = d.hunks.iter().map(|h| h.header.clone()).collect();
    assert_eq!(headers, ["@@ -1,5 +1,5 @@", "@@ -15,6 +15,6 @@"]);
    assert_eq!(headers, printed_headers(&git, &dir, "m.txt"));

    let first = &d.hunks[0];
    assert_eq!(
        (
            first.old_start,
            first.old_lines,
            first.new_start,
            first.new_lines
        ),
        (1, 5, 1, 5)
    );
    assert_eq!(
        first.lines,
        [
            line(' ', "1", Some(1), Some(1)),
            line('-', "2", Some(2), None),
            line('+', "22222", None, Some(2)),
            line(' ', "3", Some(3), Some(3)),
            line(' ', "4", Some(4), Some(4)),
            line(' ', "5", Some(5), Some(5)),
        ]
    );
    let second = &d.hunks[1];
    assert_eq!(
        (
            second.old_start,
            second.old_lines,
            second.new_start,
            second.new_lines
        ),
        (15, 6, 15, 6)
    );
    assert_eq!(ops(second), [' ', ' ', ' ', '-', '+', ' ', ' ']);
    assert_eq!(second.lines[3], line('-', "18", Some(18), None));
    assert_eq!(second.lines[4], line('+', "181818", None, Some(18)));
    assert_eq!(second.lines[6], line(' ', "20", Some(20), Some(20)));

    let crlf = diff(&dir, &git, "w.txt");
    let lines: Vec<&DiffLine> = crlf.hunks.iter().flat_map(|h| &h.lines).collect();
    assert!(lines.iter().all(|l| !l.text.contains('\r')), "{lines:?}");
    let texts: Vec<(char, &str)> = lines.iter().map(|l| (l.op, l.text.as_str())).collect();
    assert_eq!(
        texts,
        [(' ', "alpha"), ('-', "beta"), ('+', "BETA"), (' ', "gamma")]
    );
}

const PNG_BYTES: &[u8] = &[
    0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', 0, 0, 0, 0, b'F', b'A', b'K', b'E', 0, 0, 0,
    0,
];

#[test]
fn untracked_and_binary() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "t.png", PNG_BYTES);
    commit_all(&git, &dir);
    let mut changed = PNG_BYTES.to_vec();
    changed.extend_from_slice(&[0, 1, 2, 3, 0]);
    write(&dir, "t.png", changed);
    write(&dir, "u.png", PNG_BYTES);
    write(&dir, "notes.txt", "one\ntwo\nthree\n");

    let notes = diff(&dir, &git, "notes.txt");
    assert_eq!(notes.status, ChangeStatus::Untracked);
    assert!(!notes.binary && !notes.too_large);
    assert_eq!(notes.hunks.len(), 1);
    assert_eq!(notes.hunks[0].new_start, 1);
    assert_eq!(notes.hunks[0].new_lines, 3);
    assert_eq!(
        notes.hunks[0].lines,
        [
            line('+', "one", None, Some(1)),
            line('+', "two", None, Some(2)),
            line('+', "three", None, Some(3)),
        ]
    );

    for (path, status) in [
        ("t.png", ChangeStatus::Modified),
        ("u.png", ChangeStatus::Untracked),
    ] {
        let d = diff(&dir, &git, path);
        assert_eq!(d.status, status, "{path}");
        assert!(d.binary, "{path} not binary");
        assert!(d.hunks.is_empty(), "{path} has hunks");
    }

    let got = list(&dir, &git, None);
    let t = entry(&got, "t.png");
    assert!(t.binary);
    assert_eq!((t.additions, t.deletions), (None, None));
    assert!(entry(&got, "u.png").binary);
    assert_eq!(entry(&got, "notes.txt").additions, Some(3));
}

#[test]
fn large_diffs_are_marked() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    let before: String = (1..=25_000).map(|i| format!("line {i}\n")).collect();
    write(&dir, "big.txt", &before);
    commit_all(&git, &dir);
    write(&dir, "big.txt", before.replace("line", "LINE"));

    let d = diff(&dir, &git, "big.txt");
    assert_eq!(d.status, ChangeStatus::Modified);
    assert!(d.too_large);
    assert!(d.hunks.is_empty());

    let got = list(&dir, &git, None);
    let big = entry(&got, "big.txt");
    assert_eq!((big.additions, big.deletions), (Some(25_000), Some(25_000)));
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

    let got = list(&dir, &git, None);
    assert_eq!(paths_of(&got), ["a.txt", "u.txt"]);
    let d = diff(&dir, &git, "a.txt");
    assert_eq!(ops(&d.hunks[0]), [' ', '+']);
    assert_eq!(d.hunks[0].lines[1].text, "two");
    diff(&dir, &git, "u.txt");

    for marker in &markers {
        assert!(!marker.exists(), "{} was run", marker.display());
    }
}

#[test]
fn parse_patch_fixture() {
    let patch = include_str!("fixtures/two-hunks.patch");
    let hunks = parse_patch(patch);

    assert_eq!(hunks.len(), 2);
    assert_eq!(
        hunks[0],
        Hunk {
            id: hunks[0].id.clone(),
            old_start: 1,
            old_lines: 4,
            new_start: 1,
            new_lines: 5,
            header: "@@ -1,4 +1,5 @@".to_string(),
            lines: vec![
                line(' ', "first line", Some(1), Some(1)),
                line('-', "second line", Some(2), None),
                line('+', "second line, edited", None, Some(2)),
                line('+', "inserted line", None, Some(3)),
                line(' ', "third line", Some(3), Some(4)),
                line(' ', "fourth line", Some(4), Some(5)),
            ],
        }
    );
    assert_eq!(
        hunks[1],
        Hunk {
            id: hunks[1].id.clone(),
            old_start: 10,
            old_lines: 3,
            new_start: 11,
            new_lines: 2,
            header: "@@ -10,3 +11,2 @@ section heading".to_string(),
            lines: vec![
                line(' ', "tenth line", Some(10), Some(11)),
                line('-', "eleventh line", Some(11), None),
                line('-', "twelfth line", Some(12), None),
                line('+', "twelfth line, edited", None, Some(12)),
            ],
        }
    );
    assert!(
        hunks
            .iter()
            .flat_map(|h| &h.lines)
            .all(|l| !l.text.contains("No newline"))
    );
}
