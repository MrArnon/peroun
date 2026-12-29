mod config_common;

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use config_common::*;
use peroun_edit::text::hash_hex;
use peroun_lib::attachments::tree::admit_tree_paths;
use peroun_lib::editor::tree::files_list_with;
use peroun_lib::outside::{NOT_FROM_OUTSIDE, OutsideLog, open_outside_with, paths_from_args};
use peroun_lib::viewer::ViewKind;
use peroun_lib::viewer::access::ViewerState;
use peroun_lib::viewer::diff::git_file_diff_full_with;
use peroun_lib::viewer::read::{file_facts, read_text_as, text_allowed};
use peroun_lib::{AttachmentKind, AttachmentStore, LiveSession, ResolvedPaths, check_open};

fn git_program() -> PathBuf {
    peroun_git::git_program(&peroun_paths::Env::current().path).expect("git not found on PATH")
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

fn commit_all(repo: &Path) {
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", "fake base"]);
}

fn real_dir() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = plain(&fs::canonicalize(tmp.path()).unwrap());
    (tmp, real)
}

// The outside log's path through `outside_files_take` and `viewer_open_outside`, then
// `viewer_text`'s body on the answered id.
fn open_through_the_log(w: &World, args: &[OsString], cwd: &Path, file: &Path, body: &str) {
    let found = paths_from_args(args, cwd);
    assert_eq!(found.folders, 0);
    let log = OutsideLog::default();
    assert_eq!(log.record(found), 1);
    let (taken, folders) = log.take();
    assert_eq!(folders, 0);
    let real = plain(&fs::canonicalize(file).unwrap());
    assert_eq!(taken, vec![real.clone()]);
    let given = taken[0].to_string_lossy().into_owned();

    let opened = open_outside_with(&w.viewer, &log, &given)
        .unwrap_or_else(|e| panic!("the outside open: {e}"));
    assert_eq!(opened.kind, ViewKind::Markdown);
    assert_eq!(opened.repo, None, "a file from outside is its own root");
    let (granted, kind) = w.viewer.granted_as(&opened.id).unwrap();
    assert_eq!(plain(&granted.path), real);
    assert_eq!(granted.root, granted.path);
    text_allowed(&granted, &w.roots(), &w.known).unwrap();
    let text = read_text_as(&granted, kind.as_ref()).unwrap();
    assert_eq!(text.text, body);
    assert_eq!(text.hash, hash_hex(body.as_bytes()));

    assert_eq!(
        open_outside_with(&w.viewer, &log, &given).map(|f| f.id),
        Err(NOT_FROM_OUTSIDE.to_string()),
        "a file from outside opens once"
    );
}

#[test]
fn outside_file_opens_end_to_end() {
    let w = World::new();
    let (_tmp, base) = real_dir();
    let file = base.join("fake-outside.md");
    let body = "# Fake outside\n\nfake text from the file manager\n";
    put(&file, body);
    open_through_the_log(
        &w,
        &[file.into_os_string()],
        &base,
        &base.join("fake-outside.md"),
        body,
    );
}

#[cfg(windows)]
#[test]
fn windows_outside_args_end_to_end() {
    let w = World::new();
    let (_tmp, base) = real_dir();
    let folder = base.join("Fake Docs");
    let file = folder.join("fake notes.md");
    let body = "# Fake notes\n\nfake text opened with Peroun\n";
    put(&file, body);
    // As `"<exe>" "%1"` reaches the program: the program first, the file whole, spaces kept.
    let line = [
        OsString::from(r"C:\Program Files\Peroun\peroun.exe"),
        file.clone().into_os_string(),
    ];
    let args: Vec<OsString> = line.iter().skip(1).cloned().collect();
    let launched_in = base.join("launched-elsewhere");
    fs::create_dir_all(&launched_in).unwrap();
    open_through_the_log(&w, &args, &launched_in, &file, body);
}

#[test]
fn nested_repository_diff_end_to_end() {
    let (_tmp, base) = real_dir();
    let outer = base.join("fake-outer");
    let inner = outer.join("fake-inner");
    put(&outer.join("outer.txt"), "fake outer text\n");
    git(&outer, &["init", "-q"]);
    commit_all(&outer);
    let committed = "line 1\nline 2\nline 3\n";
    put(&inner.join("notes.txt"), committed);
    git(&inner, &["init", "-q"]);
    commit_all(&inner);
    put(
        &inner.join("notes.txt"),
        "line 1\nline 2 changed\nline 3\nline 4\n",
    );
    let known = vec![outer.clone()];

    let list = files_list_with(&outer.to_string_lossy(), "", &known).unwrap();
    let marked: Vec<&str> = list
        .entries
        .iter()
        .filter(|e| e.repo)
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(marked, ["fake-inner"], "{list:?}");

    let viewer = ViewerState::default();
    let path = inner.join("notes.txt");
    let (id, granted) = viewer
        .admit(&path.to_string_lossy(), &ResolvedPaths::new(8), &known)
        .unwrap();
    let file = file_facts(id, &granted, &known).unwrap();
    let repo = file
        .repo
        .expect("the nested file is compared in a repository");
    assert_eq!(
        Path::new(&repo.cwd),
        outer.join(marked[0]),
        "the viewer and the tree agree on the nested folder"
    );
    assert_eq!(repo.path, "notes.txt");

    let diff = git_file_diff_full_with(&repo.cwd, &repo.path, &known, &git_program())
        .unwrap_or_else(|e| panic!("the nested diff: {e}"));
    let (removed, added) = diff
        .hunks
        .iter()
        .flat_map(|h| &h.changes)
        .fold((0, 0), |(r, a), c| (r + c.removed, a + c.added));
    assert_eq!((removed, added), (1, 2), "{diff:?}");
}

fn live(key: &str) -> LiveSession {
    LiveSession {
        key: key.to_string(),
        cwd: "/fake/work".to_string(),
        resume_id: None,
        agent_session_id: None,
        profile_id: None,
        permission_mode: None,
        model: None,
        state: "ready".to_string(),
        agent_id: None,
    }
}

// `attachment_add_tree_paths`'s body without the app handle: the open session, the known
// folders, then the store.
fn add_tree(
    store: &AttachmentStore,
    sessions: &[LiveSession],
    key: &str,
    paths: &[String],
    known: &[PathBuf],
) -> Result<Vec<String>, String> {
    check_open(sessions, key)?;
    let admitted = admit_tree_paths(paths, known)?;
    admitted
        .iter()
        .map(|p| {
            store
                .add_path(key, p)
                .map(|a| {
                    assert_eq!(a.kind, AttachmentKind::File);
                    a.path.unwrap_or_default()
                })
                .map_err(String::from)
        })
        .collect()
}

#[test]
fn tree_drop_attaches_end_to_end() {
    let (_tmp, base) = real_dir();
    let known_dir = base.join("fake-work");
    let elsewhere = base.join("fake-elsewhere");
    let inside = known_dir.join("src").join("fake-app.txt");
    let outside = elsewhere.join("fake-secret.txt");
    put(&inside, "fake app text\n");
    put(&outside, "fake text outside the folder\n");
    let known = vec![known_dir.clone()];
    let store = AttachmentStore::default();
    let sessions = [live("fake-session")];
    let text = |p: &Path| p.to_string_lossy().into_owned();

    let added = add_tree(&store, &sessions, "fake-session", &[text(&inside)], &known).unwrap();
    assert_eq!(added, [text(&inside)]);

    let refused = add_tree(&store, &sessions, "fake-session", &[text(&outside)], &known);
    assert!(refused.is_err(), "{refused:?}");
    let closed = add_tree(&store, &sessions, "fake-closed", &[text(&inside)], &known);
    assert!(closed.is_err(), "no session, no attachment: {closed:?}");
}
