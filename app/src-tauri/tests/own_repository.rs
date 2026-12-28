mod config_common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use config_common::*;
use peroun_git::hunks::{Change, ChangeRef, changes};
use peroun_git::{ChangeStatus, DEFAULT_LIMITS, FileDiff, file_diff_full};
use peroun_lib::ResolvedPaths;
use peroun_lib::viewer::access::ViewerState;
use peroun_lib::viewer::hunks::change_revert_with;
use peroun_lib::viewer::read::{display_path, file_facts, own_repository};
use serde_json::{Value, json};

fn git_program() -> PathBuf {
    peroun_git::git_program(&peroun_paths::Env::current().path).expect("git not found")
}

// Git for Windows does not take verbatim `\\?\` paths.
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\")
        .map_or_else(|| path.to_path_buf(), PathBuf::from)
}

fn git(repo: &Path, args: &[&str]) {
    let out = Command::new(git_program())
        .arg("-C")
        .arg(plain(repo))
        .args([
            "-c",
            "user.name=Fake Person",
            "-c",
            "user.email=fake@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn put_text(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn commit_all(repo: &Path) {
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", "fake base"]);
}

fn numbered(n: u32, line: impl Fn(u32) -> String) -> String {
    (1..=n).map(|i| format!("{}\n", line(i))).collect()
}

fn before_text() -> String {
    numbered(12, |i| format!("fake line {i}"))
}

fn after_text() -> String {
    numbered(12, |i| match i {
        2 | 10 => format!("FAKE CHANGED {i}"),
        _ => format!("fake line {i}"),
    })
}

// `outer` tracks `top.txt` and `plain/a.txt`; `outer/inner` is its own repository whose
// `src/notes.txt` is committed as `before_text` and then written as `after_text`.
fn nested_at(at: &Path) -> (PathBuf, PathBuf) {
    let outer = at.join("outer");
    fs::create_dir_all(&outer).unwrap();
    git(&outer, &["init", "-q"]);
    put_text(&outer.join("top.txt"), "fake top\n");
    put_text(&outer.join("plain").join("a.txt"), "fake plain\n");
    commit_all(&outer);
    let inner = outer.join("inner");
    fs::create_dir_all(&inner).unwrap();
    git(&inner, &["init", "-q"]);
    put_text(&inner.join("src").join("notes.txt"), &before_text());
    commit_all(&inner);
    put_text(&inner.join("src").join("notes.txt"), &after_text());
    (outer, inner)
}

fn base() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    (tmp, real)
}

fn relative(dir: &Path, path: &str) -> String {
    let p = plain(Path::new(path));
    if !p.is_absolute() {
        return path.to_string();
    }
    match p.strip_prefix(dir) {
        Ok(rest) => rest
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/"),
        Err(_) => path.to_string(),
    }
}

fn diff_in(cwd: &str, path: &str) -> Result<FileDiff, String> {
    let dir = plain(Path::new(cwd));
    file_diff_full(&dir, &git_program(), &relative(&dir, path), DEFAULT_LIMITS)
        .map_err(|e| format!("{e:?}"))
}

fn counts(d: &FileDiff) -> (usize, usize) {
    let lines = d.hunks.iter().flat_map(|h| h.lines.iter());
    let added = lines.clone().filter(|l| l.op == '+').count();
    let removed = lines.filter(|l| l.op == '-').count();
    (added, removed)
}

fn facts_of(file: &Path, root: &Path) -> peroun_lib::viewer::ViewerFile {
    let state = ViewerState::default();
    let known = [root.to_path_buf()];
    let (id, granted) = state
        .admit(&s(file), &ResolvedPaths::new(8), &known)
        .unwrap_or_else(|e| panic!("admit refused: {e}"));
    file_facts(id, &granted, &known).unwrap_or_else(|e| panic!("facts refused: {e}"))
}

#[test]
fn nested_repository_files_use_their_own_repository() {
    let (_tmp, at) = base();
    let (outer, inner) = nested_at(&at);
    let notes = inner.join("src").join("notes.txt");
    assert_eq!(own_repository(&notes, &outer), Some(inner.clone()));

    let facts = facts_of(&notes, &outer);
    let repo = facts.repo.expect("a repository for a nested file");
    assert_eq!(repo.cwd, display_path(&inner));
    assert_eq!(repo.path, "src/notes.txt");

    let d = diff_in(&repo.cwd, &repo.path).unwrap_or_else(|e| panic!("diff: {e}"));
    assert_eq!(d.status, ChangeStatus::Modified, "{d:?}");
    assert_eq!(counts(&d), (2, 2), "{d:?}");
}

#[test]
fn files_without_a_nested_repository_keep_the_root() {
    let (_tmp, at) = base();
    let (outer, _inner) = nested_at(&at);
    let a = outer.join("plain").join("a.txt");
    assert_eq!(own_repository(&a, &outer), Some(outer.clone()));
    let repo = facts_of(&a, &outer)
        .repo
        .expect("a repository for a plain file");
    assert_eq!(repo.cwd, display_path(&outer));
    assert_eq!(repo.path, "plain/a.txt");

    let below = outer.join("plain");
    assert_eq!(own_repository(&a, &below), None);
    let repo = facts_of(&a, &below)
        .repo
        .expect("the root when the repository is above it");
    assert_eq!(repo.cwd, display_path(&below));
    assert_eq!(repo.path, "a.txt");

    let nowhere = at.join("nowhere");
    let lone = nowhere.join("lone.txt");
    put_text(&lone, "fake lone\n");
    assert_eq!(own_repository(&lone, &nowhere), None);
    assert!(facts_of(&lone, &nowhere).repo.is_none());
}

#[test]
fn own_repository_stays_inside_the_root() {
    let (_tmp, at) = base();
    let above = at.join("above");
    fs::create_dir_all(above.join(".git")).unwrap();
    let root = above.join("root");
    let deep = root.join("x").join("y").join("deep.txt");
    put_text(&deep, "fake deep\n");
    assert_eq!(own_repository(&deep, &root), None);
    assert_eq!(own_repository(&deep, &root.join("x")), None);

    fs::create_dir_all(root.join(".git")).unwrap();
    assert_eq!(own_repository(&deep, &root), Some(root.clone()));
    let top = root.join("top.txt");
    put_text(&top, "fake top\n");
    assert_eq!(own_repository(&top, &root), Some(root.clone()));

    let linked = root.join("x").join("linked");
    put_text(&linked.join(".git"), "gitdir: ../fake-gitdir\n");
    let inside = linked.join("inside.txt");
    put_text(&inside, "fake inside\n");
    assert_eq!(own_repository(&inside, &root), Some(linked.clone()));

    let elsewhere = at.join("elsewhere");
    fs::create_dir_all(elsewhere.join(".git")).unwrap();
    let stray = elsewhere.join("stray.txt");
    put_text(&stray, "fake stray\n");
    assert_eq!(own_repository(&stray, &root), None);
}

fn reference(c: &Change) -> ChangeRef {
    ChangeRef {
        old_start: c.old_start,
        new_start: c.new_start,
        fingerprint: c.fingerprint.clone(),
    }
}

fn changes_in(cwd: &Path, path: &str) -> Vec<Change> {
    let d = diff_in(&s(cwd), path).unwrap_or_else(|e| panic!("diff of {path}: {e}"));
    d.hunks.iter().flat_map(changes).collect()
}

#[test]
fn reject_uses_the_file_s_repository() {
    let mut w = World::new();
    let (outer, inner) = nested_at(&w.home.join("work"));
    w.known = vec![outer.clone()];
    let notes = inner.join("src").join("notes.txt");
    let (id, granted) = w.grant_known(&notes);
    let facts = file_facts(id.clone(), &granted, &w.known).unwrap();
    let repo = facts.repo.expect("a repository for a nested file");
    assert_eq!(repo.cwd, display_path(&inner));

    let all = changes_in(&inner, "src/notes.txt");
    assert_eq!(all.len(), 2, "{all:?}");
    let asked = Mutex::new(Vec::<String>::new());
    let diff = |cwd: &str, path: &str| {
        asked.lock().unwrap().push(cwd.to_string());
        diff_in(cwd, path)
    };
    let base = hash_of(&notes).unwrap();
    let v: Value = w
        .run(|deps| change_revert_with(deps, &id, &repo.cwd, &reference(&all[1]), &base, &diff))
        .map(|outcome| serde_json::to_value(outcome).unwrap())
        .unwrap_or_else(|e| json!({ "kind": "error", "line": e }));

    assert_eq!(v["kind"], "reverted", "{v}");
    let want = after_text().replace("FAKE CHANGED 10\n", "fake line 10\n");
    assert_eq!(fs::read_to_string(&notes).unwrap(), want);
    assert_eq!(v["base"]["hash"], hash_of(&notes).unwrap(), "{v}");
    let asked = asked.into_inner().unwrap();
    assert!(!asked.is_empty(), "the reject asked no diff");
    for cwd in &asked {
        assert_eq!(plain(Path::new(cwd)), plain(&inner), "{asked:?}");
    }
    let left = changes_in(&inner, "src/notes.txt");
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0].fingerprint, all[0].fingerprint);
}
