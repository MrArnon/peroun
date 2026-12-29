use std::fs;
use std::path::{Path, PathBuf};

use peroun_git::{ChangeStatus, ChangedFile, DiffLine, GitError, Hunk};
use peroun_lib::{ChangeList, FileDiff, git_changes_with, git_error_message, git_file_diff_with};
use serde_json::json;

const REFUSED: &str = "Not a folder Peroun knows";

fn refused<T>(result: Result<T, String>, what: &str) {
    match result {
        Err(message) => assert_eq!(message, REFUSED, "{what}"),
        Ok(_) => panic!("{what} was accepted"),
    }
}

#[test]
fn unknown_folders_are_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    let other = tmp.path().join("other");
    fs::create_dir_all(&repo).unwrap();
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("a.txt"), "outside\n").unwrap();
    let known: Vec<PathBuf> = vec![repo.clone()];
    let git = Path::new("git");

    #[cfg_attr(windows, allow(unused_mut))]
    let mut outside = vec![
        other.to_string_lossy().into_owned(),
        repo.join("..").join("other").to_string_lossy().into_owned(),
    ];
    #[cfg(unix)]
    {
        let link = repo.join("link");
        std::os::unix::fs::symlink(&other, &link).unwrap();
        outside.push(link.to_string_lossy().into_owned());
    }

    for cwd in &outside {
        refused(
            git_changes_with(cwd, None, &known, git),
            &format!("changes in {cwd}"),
        );
        refused(
            git_changes_with(cwd, Some(vec!["a.txt".to_string()]), &known, git),
            &format!("changes of a.txt in {cwd}"),
        );
        refused(
            git_file_diff_with(cwd, "a.txt", &known, git),
            &format!("diff in {cwd}"),
        );
    }
}

fn changed(path: &str, old_path: Option<&str>, status: ChangeStatus) -> ChangedFile {
    ChangedFile {
        path: path.to_string(),
        old_path: old_path.map(str::to_string),
        status,
        additions: None,
        deletions: None,
        binary: false,
    }
}

#[test]
fn dto_shapes() {
    let mut renamed = changed("src/b.ts", Some("src/a.ts"), ChangeStatus::Renamed);
    renamed.additions = Some(1);
    renamed.deletions = Some(0);
    let mut type_changed = changed("run.sh", None, ChangeStatus::TypeChanged);
    type_changed.binary = true;
    let list = peroun_git::ChangeList {
        repo: true,
        files: vec![renamed, type_changed],
        ignored: vec![".env".to_string()],
        truncated: false,
    };

    assert_eq!(
        serde_json::to_value(ChangeList::from(list)).unwrap(),
        json!({
            "repo": true,
            "files": [
                { "path": "src/b.ts", "oldPath": "src/a.ts", "status": "renamed",
                  "additions": 1, "deletions": 0, "binary": false },
                { "path": "run.sh", "oldPath": null, "status": "typeChanged",
                  "additions": null, "deletions": null, "binary": true },
            ],
            "ignored": [".env"],
            "truncated": false,
        })
    );

    let line = |op: char, text: &str, old_no: Option<u32>, new_no: Option<u32>| DiffLine {
        op,
        text: text.to_string(),
        old_no,
        new_no,
    };
    let diff = peroun_git::FileDiff {
        path: "a.txt".to_string(),
        status: ChangeStatus::Modified,
        binary: false,
        too_large: false,
        hunks: vec![Hunk {
            id: "0123456789abcdef".to_string(),
            old_start: 1,
            old_lines: 2,
            new_start: 1,
            new_lines: 2,
            header: "@@ -1,2 +1,2 @@".to_string(),
            lines: vec![
                line(' ', "same", Some(1), Some(1)),
                line('-', "old", Some(2), None),
                line('+', "new", None, Some(2)),
            ],
        }],
    };

    assert_eq!(
        serde_json::to_value(FileDiff::from(diff)).unwrap(),
        json!({
            "path": "a.txt",
            "status": "modified",
            "binary": false,
            "tooLarge": false,
            "hunks": [{
                "id": "0123456789abcdef",
                "oldStart": 1, "oldLines": 2, "newStart": 1, "newLines": 2,
                "header": "@@ -1,2 +1,2 @@",
                "lines": [
                    { "op": " ", "text": "same", "oldNo": 1, "newNo": 1 },
                    { "op": "-", "text": "old", "oldNo": 2, "newNo": null },
                    { "op": "+", "text": "new", "oldNo": null, "newNo": 2 },
                ],
                "changes": [{
                    "index": 1, "oldStart": 2, "newStart": 2, "removed": 1, "added": 1,
                    "fingerprint":
                        "2094220c8bb082e95e4fb8b48cf17c6a0f76e28a9359b721ef944353945aacb0",
                }],
            }],
        })
    );

    for (status, word) in [
        (ChangeStatus::Added, "added"),
        (ChangeStatus::Modified, "modified"),
        (ChangeStatus::Deleted, "deleted"),
        (ChangeStatus::Renamed, "renamed"),
        (ChangeStatus::Untracked, "untracked"),
        (ChangeStatus::TypeChanged, "typeChanged"),
    ] {
        let one = peroun_git::FileDiff {
            path: "x".to_string(),
            status,
            binary: true,
            too_large: false,
            hunks: vec![],
        };
        let value = serde_json::to_value(FileDiff::from(one)).unwrap();
        assert_eq!(value["status"], word);
        assert_eq!(value["hunks"], json!([]));
    }
}

#[test]
fn errors_are_fixed_phrases() {
    for (error, message) in [
        (GitError::InvalidPath, "This path is outside the folder"),
        (GitError::Ignored, "This file is ignored by git"),
        (GitError::TimedOut, "Git took too long"),
        (GitError::TooLarge, "Too large to show"),
        (GitError::NotFound, "Git was not found"),
        (
            GitError::Failed("fatal: synthetic failure".to_string()),
            "Git failed: fatal: synthetic failure",
        ),
        (
            GitError::Failed(
                "fatal: synthetic failure\u{7}\u{1b}\r\nsecond line\nthird".to_string(),
            ),
            "Git failed: fatal: synthetic failure",
        ),
    ] {
        assert_eq!(git_error_message(&error), message, "{error:?}");
    }
}
