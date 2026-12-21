use std::fs;
use std::path::Path;

use simargl_index::{FileRole, SessionFile, discover};

fn touch(root: &Path, rel: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "{}\n").unwrap();
}

fn ids(files: &[SessionFile]) -> Vec<&str> {
    files.iter().map(|f| f.id.as_str()).collect()
}

#[test]
fn top_level_session() {
    let tmp = tempfile::tempdir().unwrap();
    touch(tmp.path(), "proj-a/abc-123.jsonl");

    let files = discover(tmp.path()).unwrap();

    assert_eq!(files.len(), 1);
    assert_eq!(files[0].id, "abc-123");
    assert_eq!(files[0].role, FileRole::Session);
    assert_eq!(
        files[0].path,
        tmp.path().join("proj-a").join("abc-123.jsonl")
    );
}

#[test]
fn subagent_direct() {
    let tmp = tempfile::tempdir().unwrap();
    touch(tmp.path(), "proj-a/sess1/subagents/agent-7.jsonl");

    let files = discover(tmp.path()).unwrap();

    assert_eq!(files.len(), 1);
    assert_eq!(files[0].id, "sess1/subagents/agent-7");
    assert_eq!(
        files[0].role,
        FileRole::Subagent {
            parent_session_id: "sess1".to_string()
        }
    );
    assert_eq!(
        files[0].path,
        tmp.path()
            .join("proj-a")
            .join("sess1")
            .join("subagents")
            .join("agent-7.jsonl")
    );
}

#[test]
fn subagent_nested_workflow_dir() {
    let tmp = tempfile::tempdir().unwrap();
    touch(
        tmp.path(),
        "proj-a/sess1/subagents/workflows/wf9/agent-2.jsonl",
    );

    let files = discover(tmp.path()).unwrap();

    assert_eq!(files.len(), 1);
    assert_eq!(files[0].id, "sess1/subagents/workflows/wf9/agent-2");
    assert_eq!(
        files[0].role,
        FileRole::Subagent {
            parent_session_id: "sess1".to_string()
        }
    );
}

#[test]
fn ids_use_forward_slashes_on_every_os() {
    let tmp = tempfile::tempdir().unwrap();
    touch(
        tmp.path(),
        "proj-a/sess1/subagents/workflows/wf9/agent-2.jsonl",
    );
    touch(tmp.path(), "proj-a/sess1/subagents/agent-7.jsonl");

    let files = discover(tmp.path()).unwrap();

    assert_eq!(files.len(), 2);
    for file in &files {
        assert!(!file.id.contains('\\'), "backslash in id {}", file.id);
        assert!(!file.id.ends_with(".jsonl"));
    }
    assert_eq!(
        ids(&files),
        vec![
            "sess1/subagents/agent-7",
            "sess1/subagents/workflows/wf9/agent-2"
        ]
    );
}

#[test]
fn ignores_non_jsonl_and_stray_jsonl() {
    let tmp = tempfile::tempdir().unwrap();
    touch(tmp.path(), "stray-root.jsonl");
    touch(tmp.path(), "proj-a/notes.txt");
    touch(tmp.path(), "proj-a/data.json");
    touch(tmp.path(), "proj-a/sess1/other/deep.jsonl");
    touch(tmp.path(), "proj-a/sess1/subagents/readme.md");
    touch(tmp.path(), "proj-a/sess1/subagents/agent-1.jsonl.bak");
    touch(tmp.path(), "proj-a/real.jsonl");

    let files = discover(tmp.path()).unwrap();

    assert_eq!(ids(&files), vec!["real"]);
    assert_eq!(files[0].role, FileRole::Session);
}

#[test]
fn missing_dir_is_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let missing = tmp.path().join("does-not-exist");

    let files = discover(&missing).unwrap();

    assert!(files.is_empty());
}

#[test]
fn sorted_by_path() {
    let tmp = tempfile::tempdir().unwrap();
    touch(tmp.path(), "proj-b/zzz.jsonl");
    touch(tmp.path(), "proj-a/mmm.jsonl");
    touch(tmp.path(), "proj-b/aaa.jsonl");
    touch(tmp.path(), "proj-a/aaa.jsonl");

    let files = discover(tmp.path()).unwrap();

    assert_eq!(ids(&files), vec!["aaa", "mmm", "aaa", "zzz"]);
    let paths: Vec<_> = files.iter().map(|f| f.path.clone()).collect();
    let mut sorted = paths.clone();
    sorted.sort();
    assert_eq!(paths, sorted);
    assert_eq!(files[0].path, tmp.path().join("proj-a").join("aaa.jsonl"));
    assert_eq!(files[3].path, tmp.path().join("proj-b").join("zzz.jsonl"));
}
