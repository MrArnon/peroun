use std::fs;
use std::path::{Path, PathBuf};

use peroun_index::{Indexer, ListQuery, SessionSource, Store, SyncReport, is_plain_local_folder};
use serde_json::json;

fn line(kind: &str, id: &str, text: &str, ts: &str) -> String {
    let message = if kind == "user" {
        json!({"role":"user","content":text})
    } else {
        json!({"model":"fake-model","content":[{"type":"text","text":text}]})
    };
    json!({"type":kind,"sessionId":id,"timestamp":ts,"cwd":"/fake/work","message":message})
        .to_string()
}

fn write_session(projects: &Path, id: &str) -> PathBuf {
    let path = projects.join("-fake-work").join(format!("{id}.jsonl"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let body = [
        line("user", id, "fake question", "2026-01-01T10:00:00Z"),
        line("assistant", id, "fake answer", "2026-01-01T10:00:05Z"),
    ]
    .join("\n");
    fs::write(&path, body + "\n").unwrap();
    path
}

fn projects() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let projects = dir.path().join("projects");
    write_session(&projects, "fake-alpha");
    write_session(&projects, "fake-beta");
    (dir, projects)
}

fn query(agent: Option<&str>) -> ListQuery {
    ListQuery {
        repo: None,
        limit: 100,
        offset: 0,
        agent: agent.map(str::to_string),
    }
}

fn synced() -> (tempfile::TempDir, Indexer) {
    let (dir, projects) = projects();
    let mut ix = Indexer::new(Store::open_in_memory().unwrap(), projects);
    ix.sync_all().unwrap();
    (dir, ix)
}

#[test]
fn file_rows_carry_their_agent() {
    let (_dir, ix) = synced();
    let rows = ix.store().list(&query(None)).unwrap();
    let mut ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["fake-alpha", "fake-beta"]);
    for row in &rows {
        assert_eq!(row.agent, "claude-code", "{}", row.id);
        assert_eq!(row.agent_session_id, row.id);
        assert!(!row.listed, "{}", row.id);
    }
}

#[test]
fn list_filters_by_agent() {
    let (_dir, ix) = synced();
    assert!(ix.store().list(&query(Some("other"))).unwrap().is_empty());
    let mine = ix.store().list(&query(Some("claude-code"))).unwrap();
    assert_eq!(mine.len(), 2);
    assert_eq!(ix.store().list(&query(None)).unwrap().len(), 2);
}

#[test]
fn indexer_is_a_session_source() {
    let (_dir, projects) = projects();
    let mut direct = Indexer::new(Store::open_in_memory().unwrap(), projects.clone());
    let expected = direct.sync_all().unwrap();

    let mut ix = Indexer::new(Store::open_in_memory().unwrap(), projects);
    let report: SyncReport = {
        let source: &mut dyn SessionSource = &mut ix;
        assert_eq!(source.agent(), "claude-code");
        source.sync().unwrap()
    };
    assert_eq!(report, expected);
    assert_eq!(report.files_seen, 2);
    assert_eq!(report.files_changed, 2);
    let rows = ix.store().list(&query(None)).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.agent == "claude-code" && !r.listed));

    let again = {
        let source: &mut dyn SessionSource = &mut ix;
        source.sync().unwrap()
    };
    assert_eq!(again.files_changed, 0);
}

#[test]
fn plain_local_folders() {
    for cwd in ["/tmp/alpha", r"C:\alpha", "C:/alpha"] {
        assert!(is_plain_local_folder(cwd), "{cwd}");
    }
    for cwd in [
        r"\\host\share",
        r"\\?\C:\alpha",
        r"\\?\UNC\host\x",
        r"\\.\pipe\x",
        r"\??\C:\alpha",
        r"\alpha",
        "C:alpha",
        "alpha",
        "//host/x",
        "",
    ] {
        assert!(!is_plain_local_folder(cwd), "{cwd}");
    }
}
