use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_lib::editor::git::{git_file_diff_side_with, git_status_with};
use peroun_lib::editor::{DiffSide, StatusEntry, StatusList, StatusMark};
use serde_json::{Value, json};

const REFUSED: &str = "Not a folder Peroun knows";
const OUTSIDE: &str = "This path is outside the folder";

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

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

// A repository on `main` with one committed file that is then edited.
fn repo() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let repo = plain(fs::canonicalize(tmp.path()).unwrap()).join("demo-repo");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    fs::write(repo.join("notes.txt"), "one\ntwo\nthree\n").unwrap();
    git(&repo, &["add", "notes.txt"]);
    git(&repo, &["commit", "-q", "-m", "first"]);
    fs::write(repo.join("notes.txt"), "one\nTWO\nthree\n").unwrap();
    (tmp, repo)
}

fn refused<T>(result: Result<T, String>, message: &str, what: &str) {
    match result {
        Err(got) => assert_eq!(got, message, "{what}"),
        Ok(_) => panic!("{what} was accepted"),
    }
}

#[test]
fn status_needs_a_known_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let base = plain(fs::canonicalize(tmp.path()).unwrap());
    let repo = base.join("repo");
    let other = base.join("other");
    fs::create_dir_all(&repo).unwrap();
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("a.txt"), "fake outside\n").unwrap();
    let known: Vec<PathBuf> = vec![repo.clone()];
    let no_git = base.join("no-such-fake-git");

    #[cfg_attr(windows, allow(unused_mut))]
    let mut outside = vec![text(&other), text(&repo.join("..").join("other"))];
    #[cfg(unix)]
    {
        let link = repo.join("link");
        std::os::unix::fs::symlink(&other, &link).unwrap();
        outside.push(text(&link));
    }

    for cwd in &outside {
        refused(
            git_status_with(cwd, &known, &no_git),
            REFUSED,
            &format!("status of {cwd}"),
        );
        for side in [DiffSide::Staged, DiffSide::Unstaged] {
            refused(
                git_file_diff_side_with(cwd, "a.txt", side, &known, &no_git),
                REFUSED,
                &format!("side diff in {cwd}"),
            );
        }
    }
}

#[test]
fn paths_must_stay_inside() {
    let (_tmp, repo) = repo();
    let known = vec![repo.clone()];
    let base = repo.parent().unwrap().to_path_buf();
    fs::write(base.join("x"), "fake outside\n").unwrap();
    fs::create_dir_all(base.join("elsewhere")).unwrap();
    fs::write(base.join("elsewhere").join("secret.txt"), "fake secret\n").unwrap();

    #[cfg_attr(windows, allow(unused_mut))]
    let mut paths = vec![
        "../x".to_string(),
        "a/../../x".to_string(),
        text(&base.join("x")),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(base.join("elsewhere"), repo.join("link")).unwrap();
        paths.push("link/secret.txt".to_string());
    }

    for path in &paths {
        for side in [DiffSide::Staged, DiffSide::Unstaged] {
            refused(
                git_file_diff_side_with(&text(&repo), path, side, &known, &git_program()),
                OUTSIDE,
                &format!("side diff of {path}"),
            );
        }
    }

    let diff = git_file_diff_side_with(
        &text(&repo),
        "notes.txt",
        DiffSide::Unstaged,
        &known,
        &git_program(),
    )
    .expect("a path inside is accepted");
    assert_eq!(diff.path, "notes.txt");
}

fn status_entry(path: &str) -> StatusEntry {
    StatusEntry {
        path: path.to_string(),
        old_path: None,
        staged: None,
        unstaged: None,
        untracked: false,
        ignored: false,
        conflicted: false,
    }
}

fn entry_json(path: &str, old_path: Option<&str>, staged: Value, unstaged: Value) -> Value {
    json!({
        "path": path, "oldPath": old_path, "staged": staged, "unstaged": unstaged,
        "untracked": false, "ignored": false, "conflicted": false,
    })
}

#[test]
fn status_dto_shapes() {
    let mut added = status_entry("src/new.ts");
    added.staged = Some(StatusMark::Added);
    let mut both = status_entry("src/app.ts");
    both.staged = Some(StatusMark::Modified);
    both.unstaged = Some(StatusMark::Modified);
    let mut deleted = status_entry("old.txt");
    deleted.staged = Some(StatusMark::Deleted);
    let mut renamed = status_entry("src/b.ts");
    renamed.old_path = Some("src/a.ts".to_string());
    renamed.staged = Some(StatusMark::Renamed);
    let mut type_changed = status_entry("run.sh");
    type_changed.unstaged = Some(StatusMark::TypeChanged);
    let mut untracked = status_entry("notes.txt");
    untracked.untracked = true;
    let mut ignored = status_entry("build/");
    ignored.ignored = true;
    let mut conflicted = status_entry("c.txt");
    conflicted.staged = Some(StatusMark::Modified);
    conflicted.unstaged = Some(StatusMark::Modified);
    conflicted.conflicted = true;
    let list = StatusList {
        repo: true,
        branch: Some("detached at 1a2b3c4".to_string()),
        entries: vec![
            added,
            both,
            deleted,
            renamed,
            type_changed,
            untracked,
            ignored,
            conflicted,
        ],
        truncated: true,
    };

    let mut untracked_json = entry_json("notes.txt", None, Value::Null, Value::Null);
    untracked_json["untracked"] = json!(true);
    let mut ignored_json = entry_json("build/", None, Value::Null, Value::Null);
    ignored_json["ignored"] = json!(true);
    let mut conflicted_json = entry_json("c.txt", None, json!("modified"), json!("modified"));
    conflicted_json["conflicted"] = json!(true);
    assert_eq!(
        serde_json::to_value(&list).unwrap(),
        json!({
            "repo": true,
            "branch": "detached at 1a2b3c4",
            "entries": [
                entry_json("src/new.ts", None, json!("added"), Value::Null),
                entry_json("src/app.ts", None, json!("modified"), json!("modified")),
                entry_json("old.txt", None, json!("deleted"), Value::Null),
                entry_json("src/b.ts", Some("src/a.ts"), json!("renamed"), Value::Null),
                entry_json("run.sh", None, Value::Null, json!("typeChanged")),
                untracked_json,
                ignored_json,
                conflicted_json,
            ],
            "truncated": true,
        })
    );

    let (_tmp, repo) = repo();
    fs::write(repo.join(".gitignore"), "*.log\n").unwrap();
    fs::write(repo.join("a.txt"), "fake one\nfake two\nfake three\n").unwrap();
    fs::write(repo.join("t.txt"), "fake target\n").unwrap();
    git(&repo, &["add", ".gitignore", "a.txt", "t.txt"]);
    git(&repo, &["commit", "-q", "-m", "second"]);
    git(&repo, &["mv", "a.txt", "b.txt"]);
    fs::write(repo.join("u.txt"), "fake untracked\n").unwrap();
    fs::write(repo.join("x.log"), "fake ignored\n").unwrap();
    #[cfg(unix)]
    {
        fs::remove_file(repo.join("t.txt")).unwrap();
        std::os::unix::fs::symlink("notes.txt", repo.join("t.txt")).unwrap();
    }

    let known = vec![repo.clone()];
    let answer = git_status_with(&text(&repo), &known, &git_program()).expect("status answers");
    let value = serde_json::to_value(&answer).unwrap();
    assert_eq!(value["repo"], json!(true));
    assert_eq!(value["branch"], json!("main"));
    assert_eq!(value["truncated"], json!(false));
    let entries = value["entries"].as_array().expect("entries");
    let find = |path: &str| -> Value {
        entries
            .iter()
            .find(|e| e["path"] == path)
            .unwrap_or_else(|| panic!("{path} missing from {entries:?}"))
            .clone()
    };
    assert_eq!(
        find("b.txt"),
        entry_json("b.txt", Some("a.txt"), json!("renamed"), Value::Null)
    );
    assert_eq!(
        find("notes.txt"),
        entry_json("notes.txt", None, Value::Null, json!("modified"))
    );
    let mut u = entry_json("u.txt", None, Value::Null, Value::Null);
    u["untracked"] = json!(true);
    assert_eq!(find("u.txt"), u);
    let mut x = entry_json("x.log", None, Value::Null, Value::Null);
    x["ignored"] = json!(true);
    assert_eq!(find("x.log"), x);
    #[cfg(unix)]
    {
        assert_eq!(
            find("t.txt"),
            entry_json("t.txt", None, Value::Null, json!("typeChanged"))
        );
    }
}
