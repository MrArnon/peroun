use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_lib::git_file_diff_with;
use peroun_lib::viewer::diff::git_file_diff_full_with;
use serde_json::Value;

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

fn numbered(lines: std::ops::RangeInclusive<u32>) -> String {
    lines.map(|i| format!("fake line {i}\n")).collect()
}

// A repository with a committed 12-line file whose ninth line is then edited.
fn repo() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let repo = plain(fs::canonicalize(tmp.path()).unwrap()).join("demo-repo");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    let before = numbered(1..=12);
    fs::write(repo.join("notes.txt"), &before).unwrap();
    git(&repo, &["add", "notes.txt"]);
    git(&repo, &["commit", "-q", "-m", "first"]);
    let after = before.replace("fake line 9\n", "fake line NINE\n");
    fs::write(repo.join("notes.txt"), after).unwrap();
    (tmp, repo)
}

#[test]
fn full_diff_needs_a_known_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    let other = tmp.path().join("other");
    fs::create_dir_all(&repo).unwrap();
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("a.txt"), "outside\n").unwrap();
    let known: Vec<PathBuf> = vec![repo.clone()];
    let git = Path::new("git");

    #[cfg_attr(windows, allow(unused_mut))]
    let mut outside = vec![text(&other), text(&repo.join("..").join("other"))];
    #[cfg(unix)]
    {
        let link = repo.join("link");
        std::os::unix::fs::symlink(&other, &link).unwrap();
        outside.push(text(&link));
    }

    for cwd in &outside {
        match git_file_diff_full_with(cwd, "a.txt", &known, git) {
            Err(message) => assert_eq!(message, "Not a folder Peroun knows", "{cwd}"),
            Ok(diff) => panic!("{cwd} was accepted: {diff:?}"),
        }
    }
}

#[test]
fn paths_must_stay_inside() {
    let (_tmp, repo) = repo();
    let known = vec![repo.clone()];
    let base = repo.parent().unwrap().to_path_buf();
    fs::write(base.join("outside.txt"), "fake outside\n").unwrap();
    fs::create_dir_all(base.join("elsewhere")).unwrap();
    fs::write(base.join("elsewhere").join("secret.txt"), "fake secret\n").unwrap();

    #[cfg_attr(windows, allow(unused_mut))]
    let mut paths = vec![
        "../outside.txt".to_string(),
        text(&base.join("outside.txt")),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(base.join("elsewhere"), repo.join("link")).unwrap();
        paths.push("link/secret.txt".to_string());
    }

    for path in &paths {
        match git_file_diff_full_with(&text(&repo), path, &known, &git_program()) {
            Err(message) => assert_eq!(message, "This path is outside the folder", "{path}"),
            Ok(diff) => panic!("{path} was accepted: {diff:?}"),
        }
    }
}

fn field_names(value: &Value, at: &str, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                let path = format!("{at}.{key}");
                out.insert(path.clone());
                field_names(inner, &path, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                field_names(item, &format!("{at}[]"), out);
            }
        }
        _ => {}
    }
}

fn names(value: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    field_names(value, "", &mut out);
    out
}

fn lines(value: &Value) -> Vec<Value> {
    value["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|h| h["lines"].as_array().unwrap().clone())
        .collect()
}

fn ops(value: &Value) -> BTreeSet<String> {
    lines(value)
        .iter()
        .map(|l| l["op"].as_str().expect("op is a string").to_string())
        .collect()
}

fn changed(value: &Value) -> Vec<Value> {
    lines(value)
        .into_iter()
        .filter(|l| l["op"] != " ")
        .collect()
}

#[test]
fn dto_matches_git_file_diff() {
    let (_tmp, repo) = repo();
    let known = vec![repo.clone()];
    let cwd = text(&repo);
    let full = git_file_diff_full_with(&cwd, "notes.txt", &known, &git_program()).unwrap();
    let three = git_file_diff_with(&cwd, "notes.txt", &known, &git_program()).unwrap();
    let full = serde_json::to_value(&full).unwrap();
    let three = serde_json::to_value(&three).unwrap();

    assert_eq!(names(&full), names(&three));
    for name in [
        ".path",
        ".status",
        ".binary",
        ".tooLarge",
        ".hunks",
        ".hunks[].oldStart",
        ".hunks[].header",
        ".hunks[].lines[].op",
        ".hunks[].lines[].oldNo",
        ".hunks[].lines[].newNo",
    ] {
        assert!(names(&full).contains(name), "{name} missing from {full}");
    }
    let expected: BTreeSet<String> = [" ", "-", "+"].map(String::from).into();
    assert_eq!(ops(&full), expected);
    assert_eq!(ops(&three), expected);

    for key in ["path", "status", "binary", "tooLarge"] {
        assert_eq!(full[key], three[key], "{key}");
    }
    assert_eq!(full["status"], "modified");
    assert_eq!(changed(&full), changed(&three));
    assert_eq!(
        changed(&full),
        [
            serde_json::json!({ "op": "-", "text": "fake line 9", "oldNo": 9, "newNo": null }),
            serde_json::json!({ "op": "+", "text": "fake line NINE", "oldNo": null, "newNo": 9 }),
        ]
    );
    assert_eq!(full["hunks"].as_array().unwrap().len(), 1);
    assert_eq!(lines(&full).len(), 13);
}
