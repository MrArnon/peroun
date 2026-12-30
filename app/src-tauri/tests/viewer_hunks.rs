mod config_common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;

use config_common::*;
use peroun_git::hunks::{Change, ChangeRef, changes};
use peroun_git::{ChangeStatus, DEFAULT_LIMITS, FileDiff, file_diff_full};
use peroun_lib::editor::WriteEnds;
use peroun_lib::editor::save::editor_save_with;
use peroun_lib::viewer::hunks::change_revert_with;
use peroun_lib::viewer::limits::{REVERT_NEW_FILE, REVERT_OUTSIDE};
use serde_json::{Value, json};

const IN_GIT: &str = "Files inside .git are not edited here";
const LOSSY: &str = "Some characters could not be read; editing is off so the file is not damaged";
const NOT_SAVED_HERE: &str = "Not saved";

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

fn write_bytes(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

// A repository whose files are committed as `before`, then written as `after`.
fn repo_at(dir: &Path, before: &[(&str, &[u8])], after: &[(&str, &[u8])]) {
    fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q"]);
    for (name, bytes) in before {
        write_bytes(&dir.join(name), bytes);
    }
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "fake base"]);
    for (name, bytes) in after {
        write_bytes(&dir.join(name), bytes);
    }
}

// A world whose known folders are the named repositories, beside the home's project.
fn world_with(names: &[&str]) -> (World, Vec<PathBuf>) {
    let mut w = World::new();
    let repos: Vec<PathBuf> = names.iter().map(|n| w.home.join("work").join(n)).collect();
    for repo in &repos {
        fs::create_dir_all(repo).unwrap();
    }
    w.known = repos.clone();
    (w, repos)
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

// What the app passes as `diff`: the whole-file diff with Plan 4's limits.
fn diff_in(cwd: &str, path: &str) -> Result<FileDiff, String> {
    let dir = plain(Path::new(cwd));
    file_diff_full(&dir, &git_program(), &relative(&dir, path), DEFAULT_LIMITS)
        .map_err(|e| format!("{e:?}"))
}

fn diff_of(repo: &Path, name: &str) -> FileDiff {
    diff_in(&s(repo), name).unwrap_or_else(|e| panic!("diff of {name}: {e}"))
}

fn changes_of(repo: &Path, name: &str) -> Vec<Change> {
    let d = diff_of(repo, name);
    assert!(!d.binary, "{name}: {d:?}");
    assert!(d.hunks.len() <= 1, "{name}: one whole-file hunk: {d:?}");
    d.hunks.iter().flat_map(changes).collect()
}

fn reference(c: &Change) -> ChangeRef {
    ChangeRef {
        old_start: c.old_start,
        new_start: c.new_start,
        fingerprint: c.fingerprint.clone(),
    }
}

fn nowhere() -> ChangeRef {
    ChangeRef {
        old_start: 1,
        new_start: 1,
        fingerprint: "0".repeat(64),
    }
}

fn revert(w: &World, id: &str, cwd: &Path, change: &ChangeRef, base: &str) -> Value {
    w.run(|deps| change_revert_with(deps, id, &s(cwd), change, base, &diff_in))
        .map(|outcome| serde_json::to_value(outcome).unwrap())
        .unwrap_or_else(|e| json!({ "kind": "error", "line": e }))
}

fn hash(path: &Path) -> String {
    hash_of(path).unwrap_or_else(|| panic!("no file {}", path.display()))
}

fn bytes(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn assert_reverted(v: &Value, path: &Path, want: &[u8]) {
    assert_eq!(v["kind"], "reverted", "{v}");
    assert_eq!(bytes(path), want, "{}", path.display());
    assert_eq!(v["base"]["hash"], hash(path), "{v}");
}

fn assert_refused_line(v: &Value, line: &str) {
    assert_eq!(v, &json!({ "kind": "refused", "line": line }));
}

fn numbered(n: u32, line: impl Fn(u32) -> String) -> String {
    (1..=n).map(|i| format!("{}\n", line(i))).collect()
}

fn utf16le_bom(text: &str) -> Vec<u8> {
    let mut out = vec![0xff, 0xfe];
    for unit in text.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

fn three_texts() -> (String, String) {
    let before = numbered(20, |i| format!("line {i}"));
    let after = numbered(20, |i| match i {
        3 => "third changed".to_string(),
        10 => "tenth changed".to_string(),
        _ => format!("line {i}"),
    })
    .replace("line 17\n", "");
    (before, after)
}

#[test]
fn reject_rebuilds_only_that_change() {
    let (w, repos) = world_with(&["three-repo"]);
    let repo = &repos[0];
    let (before, after) = three_texts();
    repo_at(
        repo,
        &[("three.txt", before.as_bytes())],
        &[("three.txt", after.as_bytes())],
    );
    let path = repo.join("three.txt");
    let (id, _) = w.grant_known(&path);
    let all = changes_of(repo, "three.txt");
    assert_eq!(all.len(), 3, "{all:?}");

    let v = revert(&w, &id, repo, &reference(&all[1]), &hash(&path));
    let want = after.replace("tenth changed\n", "line 10\n");
    assert_reverted(&v, &path, want.as_bytes());

    let left = changes_of(repo, "three.txt");
    assert_eq!(left.len(), 2, "{left:?}");
    for (got, was) in left.iter().zip([&all[0], &all[2]]) {
        assert_eq!(got.fingerprint, was.fingerprint);
        assert_eq!(
            (got.old_start, got.new_start),
            (was.old_start, was.new_start)
        );
        assert_eq!((got.removed, got.added), (was.removed, was.added));
    }

    let again = revert(&w, &id, repo, &reference(&all[1]), &hash(&path));
    assert_eq!(again, json!({ "kind": "moved" }));
    assert_eq!(
        bytes(&path),
        want.as_bytes(),
        "a moved change writes nothing"
    );

    let v = revert(&w, &id, repo, &reference(&left[1]), &hash(&path));
    let want = want.replace("line 16\nline 18\n", "line 16\nline 17\nline 18\n");
    assert_reverted(&v, &path, want.as_bytes());
    assert_eq!(changes_of(repo, "three.txt").len(), 1);
}

#[test]
fn reject_keeps_line_ends_and_encoding() {
    let (w, repos) = world_with(&["crlf-repo", "wide-repo", "plain-wide-repo"]);

    let crlf = &repos[0];
    let committed: &[u8] = b"one\r\ntwo\r\nthree\r\nfour\r\n";
    repo_at(
        crlf,
        &[("crlf.txt", committed)],
        &[("crlf.txt", b"one\r\nTWO\r\nthree\r\nfour\r\nfive\r\n")],
    );
    let path = crlf.join("crlf.txt");
    let (id, _) = w.grant_known(&path);
    let all = changes_of(crlf, "crlf.txt");
    assert_eq!(all.len(), 2, "{all:?}");
    let v = revert(&w, &id, crlf, &reference(&all[0]), &hash(&path));
    assert_reverted(&v, &path, b"one\r\ntwo\r\nthree\r\nfour\r\nfive\r\n");
    let left = changes_of(crlf, "crlf.txt");
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0].fingerprint, all[1].fingerprint);
    let v = revert(&w, &id, crlf, &reference(&left[0]), &hash(&path));
    assert_reverted(&v, &path, committed);

    let attributes: &[u8] = b"*.txt working-tree-encoding=UTF-16LE-BOM\n";
    let wide = &repos[1];
    let old = utf16le_bom("alpha\nbeta\ngamma\n");
    let new = utf16le_bom("alpha\nBETA\ngamma\n");
    repo_at(
        wide,
        &[(".gitattributes", attributes), ("utf16.txt", &old)],
        &[("utf16.txt", &new)],
    );
    let path = wide.join("utf16.txt");
    let (id, _) = w.grant_known(&path);
    let all = changes_of(wide, "utf16.txt");
    assert_eq!(all.len(), 1, "the attribute makes git diff text: {all:?}");
    let v = revert(&w, &id, wide, &reference(&all[0]), &hash(&path));
    assert_reverted(&v, &path, &old);
    assert!(changes_of(wide, "utf16.txt").is_empty());

    let plain_wide = &repos[2];
    repo_at(plain_wide, &[("utf16.txt", &old)], &[("utf16.txt", &new)]);
    let path = plain_wide.join("utf16.txt");
    let (id, _) = w.grant_known(&path);
    let d = diff_of(plain_wide, "utf16.txt");
    assert!(d.binary && d.hunks.is_empty(), "{d:?}");
    let v = revert(&w, &id, plain_wide, &nowhere(), &hash(&path));
    assert_eq!(v["kind"], "refused", "{v}");
    let line = v["line"].as_str().unwrap_or_default();
    assert!(!line.is_empty(), "{v}");
    assert_ne!(line, REVERT_NEW_FILE);
    assert_ne!(line, REVERT_OUTSIDE);
    assert_eq!(bytes(&path), new, "a binary file is not written");
}

fn one_apart() -> (String, String) {
    let before = numbered(7, |i| format!("line {i}"));
    let after = numbered(7, |i| match i {
        2 | 4 => format!("CHANGED {i}"),
        _ => format!("line {i}"),
    });
    (before, after)
}

#[test]
fn changed_files_are_refused() {
    let (w, repos) = world_with(&["changed-repo"]);
    let repo = &repos[0];
    let (before, after) = one_apart();
    repo_at(
        repo,
        &[("notes.txt", before.as_bytes())],
        &[("notes.txt", after.as_bytes())],
    );
    let path = repo.join("notes.txt");
    let (id, _) = w.grant_known(&path);
    let all = changes_of(repo, "notes.txt");
    assert_eq!(all.len(), 2);
    let read = hash(&path);

    let edited = format!("{after}fake line added since\n");
    fs::write(&path, &edited).unwrap();
    let v = revert(&w, &id, repo, &reference(&all[0]), &read);
    assert_eq!(v, json!({ "kind": "changed" }));
    assert_eq!(bytes(&path), edited.as_bytes(), "nothing is written");

    let v = revert(
        &w,
        &id,
        repo,
        &reference(&all[0]),
        "fake-hash-not-the-files",
    );
    assert_eq!(v, json!({ "kind": "changed" }));
    assert_eq!(bytes(&path), edited.as_bytes());
}

fn with_hook(command: &str) -> String {
    let value = json!({ "hooks": { "PreToolUse": hook_group(command) } });
    format!("{}\n", serde_json::to_string_pretty(&value).unwrap())
}

#[test]
fn config_files_reject_through_the_config_rule() {
    let w = World::new();
    let path = w.settings_of("project");
    let committed = with_hook("echo fake-rejected-hook");
    let working = with_hook("echo fake-kept-hook");
    repo_at(
        &w.project,
        &[(".claude/settings.json", committed.as_bytes())],
        &[(".claude/settings.json", working.as_bytes())],
    );
    let (id, _) = w.grant_known(&path);
    let all = changes_of(&w.project, ".claude/settings.json");
    assert_eq!(all.len(), 1, "{all:?}");

    w.consent.refuse_code.store(true, Ordering::SeqCst);
    w.consent.clear();
    let v = revert(&w, &id, &w.project, &reference(&all[0]), &hash(&path));
    assert_refused_line(&v, NOT_SAVED_HERE);
    assert_eq!(read(&path), working, "a cancel writes nothing");
    asked_once_with(&w, "echo fake-rejected-hook");

    w.consent.refuse_code.store(false, Ordering::SeqCst);
    w.consent.clear();
    let v = revert(&w, &id, &w.project, &reference(&all[0]), &hash(&path));
    assert_reverted(&v, &path, committed.as_bytes());
    asked_once_with(&w, "echo fake-rejected-hook");
}

fn lossy_bytes() -> Vec<u8> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/editor/text/invalid-utf8.txt");
    bytes(&path)
}

#[test]
fn read_only_and_lossy_files_refuse() {
    let (w, repos) = world_with(&["guarded-repo"]);
    let repo = &repos[0];
    let lossy = lossy_bytes();
    repo_at(
        repo,
        &[("lossy.txt", b"fake readable text\n")],
        &[("lossy.txt", &lossy)],
    );

    let inside_git = repo.join(".git").join("description");
    if !inside_git.exists() {
        put(&inside_git, "fake description\n");
    }
    let held = bytes(&inside_git);
    let (id, _) = w.grant_known(&inside_git);
    let v = revert(&w, &id, repo, &nowhere(), &hash(&inside_git));
    assert_refused_line(&v, IN_GIT);
    assert_eq!(bytes(&inside_git), held);

    let path = repo.join("lossy.txt");
    let (id, _) = w.grant_known(&path);
    let change = diff_of(repo, "lossy.txt")
        .hunks
        .iter()
        .flat_map(changes)
        .next()
        .map_or_else(nowhere, |c| reference(&c));
    let v = revert(&w, &id, repo, &change, &hash(&path));
    assert_refused_line(&v, LOSSY);
    assert_eq!(bytes(&path), lossy, "a lossy file is not written");
}

#[test]
fn files_outside_a_repository_refuse() {
    assert_eq!(
        REVERT_OUTSIDE,
        "This file is not in a repository Peroun knows"
    );
    assert_eq!(REVERT_NEW_FILE, "A new file cannot be rejected here");
    let (w, repos) = world_with(&["known-repo"]);
    let known = &repos[0];
    repo_at(
        known,
        &[("kept.txt", b"fake kept\n")],
        &[("added.txt", b"fake new one\nfake new two\n")],
    );
    let elsewhere = w.base.join("unknown-repo");
    let (before, after) = one_apart();
    repo_at(
        &elsewhere,
        &[("notes.txt", before.as_bytes())],
        &[("notes.txt", after.as_bytes())],
    );
    let path = elsewhere.join("notes.txt");
    let (id, _) = w
        .viewer
        .admit_picked(&path)
        .unwrap_or_else(|e| panic!("admit_picked refused: {e}"));
    w.viewer.record_kind(&id, view_kind(&path));
    let change = reference(&changes_of(&elsewhere, "notes.txt")[0]);

    for cwd in [&elsewhere, known] {
        let v = revert(&w, &id, cwd, &change, &hash(&path));
        assert_refused_line(&v, REVERT_OUTSIDE);
        assert_eq!(bytes(&path), after.as_bytes(), "{}", cwd.display());
    }

    let added = known.join("added.txt");
    let (id, _) = w.grant_known(&added);
    let all = changes_of(known, "added.txt");
    assert_eq!(all.len(), 1, "{all:?}");
    let v = revert(&w, &id, known, &reference(&all[0]), &hash(&added));
    assert_refused_line(&v, REVERT_NEW_FILE);
    assert_eq!(bytes(&added), b"fake new one\nfake new two\n");
}

#[test]
fn a_diff_the_change_cannot_come_from_is_refused() {
    const BINARY: &str = "A binary file cannot be rejected here";
    const TOO_LARGE: &str = "Too large to show";
    let (w, repos) = world_with(&["fake-diff-repo"]);
    let repo = &repos[0];
    let (before, after) = one_apart();
    repo_at(
        repo,
        &[("notes.txt", before.as_bytes())],
        &[("notes.txt", after.as_bytes())],
    );
    let path = repo.join("notes.txt");
    let (id, _) = w.grant_known(&path);
    let real = diff_of(repo, "notes.txt");
    let change = reference(&changes_of(repo, "notes.txt")[0]);
    let base = hash(&path);
    let with = |diff: Result<FileDiff, String>| -> Value {
        let answer = w
            .run(|deps| {
                change_revert_with(deps, &id, &s(repo), &change, &base, &|_, _| diff.clone())
            })
            .map(|outcome| serde_json::to_value(outcome).unwrap())
            .unwrap_or_else(|e| json!({ "kind": "error", "line": e }));
        assert_eq!(bytes(&path), after.as_bytes(), "{answer}");
        answer
    };

    assert_refused_line(&with(Err("fake diff failure".into())), "fake diff failure");
    let binary = FileDiff {
        binary: true,
        ..real.clone()
    };
    assert_refused_line(&with(Ok(binary)), BINARY);
    for status in [ChangeStatus::Added, ChangeStatus::Untracked] {
        let new = FileDiff {
            status,
            ..real.clone()
        };
        assert_refused_line(&with(Ok(new)), REVERT_NEW_FILE);
    }
    let large = FileDiff {
        too_large: true,
        ..real.clone()
    };
    assert_refused_line(&with(Ok(large)), TOO_LARGE);
    let none = FileDiff {
        hunks: Vec::new(),
        ..real.clone()
    };
    assert_eq!(with(Ok(none)), json!({ "kind": "moved" }));
}

#[test]
fn reject_answers_the_text_before() {
    let (w, repos) = world_with(&["undo-repo"]);
    let repo = &repos[0];
    let (before, after) = one_apart();
    repo_at(
        repo,
        &[("notes.txt", before.as_bytes())],
        &[("notes.txt", after.as_bytes())],
    );
    let path = repo.join("notes.txt");
    let (id, _) = w.grant_known(&path);
    let all = changes_of(repo, "notes.txt");
    assert_eq!(all.len(), 2);

    let v = revert(&w, &id, repo, &reference(&all[1]), &hash(&path));
    assert_reverted(
        &v,
        &path,
        after.replace("CHANGED 4\n", "line 4\n").as_bytes(),
    );
    assert_eq!(v["before"], after, "{v}");

    let base = v["base"]["hash"].as_str().unwrap().to_string();
    let undo = editor_save_with(&w.viewer, &id, &after, &base, WriteEnds::Lf, &w.known)
        .map(|o| serde_json::to_value(o).unwrap())
        .unwrap_or_else(|e| panic!("undo refused: {e}"));
    assert_eq!(undo["kind"], "saved", "{undo}");
    assert_eq!(bytes(&path), after.as_bytes(), "the undo restores the file");
    assert_eq!(changes_of(repo, "notes.txt").len(), 2);

    let stale = editor_save_with(&w.viewer, &id, &after, &base, WriteEnds::Lf, &w.known)
        .map(|o| serde_json::to_value(o).unwrap())
        .unwrap_or_else(|e| panic!("stale undo refused: {e}"));
    assert_eq!(stale["kind"], "conflict", "{stale}");
    assert_eq!(bytes(&path), after.as_bytes());
}
