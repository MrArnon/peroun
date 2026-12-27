use std::cell::Cell;
use std::path::{Path, PathBuf};

use peroun_agents::Launch;
use peroun_index::{FileState, ListQuery, ListedSession, SessionMeta, Store};
use peroun_lib::LiveSession;
use peroun_lib::agents::history::{forget_in, refresh, refresh_command, should_refresh};
use peroun_lib::agents::types::HistoryReport;
use serde_json::{Value, json};

fn index() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("index.db");
    let mut store = Store::open(&path).unwrap();
    let meta = SessionMeta {
        id: "file-a".to_string(),
        title: "Fake file session".to_string(),
        file: PathBuf::from("/fake/projects/file-a.jsonl"),
        agent: "claude-code".to_string(),
        cwd: Some("/work/fake-one".to_string()),
        project_cwd: Some("/work/fake-one".to_string()),
        updated_ms: Some(100),
        ..SessionMeta::default()
    };
    store
        .put_session(
            &meta,
            &["fake prompt".to_string()],
            FileState { offset: 1, size: 2 },
        )
        .unwrap();
    (dir, path)
}

fn launch(id: &str) -> Launch {
    Launch {
        agent_id: id.to_string(),
        name: "Fake agent".to_string(),
        program: PathBuf::from("/fake/bin/fake-agent"),
        args: vec!["--fake".to_string()],
    }
}

fn entry(id: &str, cwd: &str, title: Option<&str>) -> Value {
    json!({ "sessionId": id, "cwd": cwd, "title": title, "updatedMs": 1_700_000_000_000_i64 })
}

fn listing(sessions: Vec<Value>, truncated: bool, dropped: u32) -> Value {
    json!({ "supported": true, "sessions": sessions, "truncated": truncated, "dropped": dropped })
}

fn unsupported() -> Value {
    json!({ "supported": false, "sessions": [], "truncated": false, "dropped": 0 })
}

fn ids_of(path: &Path, agent: &str) -> Vec<String> {
    let store = Store::open(path).unwrap();
    let q = ListQuery {
        repo: None,
        limit: 100,
        offset: 0,
        agent: Some(agent.to_string()),
    };
    let mut ids: Vec<String> = store.list(&q).unwrap().into_iter().map(|r| r.id).collect();
    ids.sort();
    ids
}

fn put_listed(path: &Path, agent: &str, ids: &[&str]) {
    let rows: Vec<ListedSession> = ids
        .iter()
        .map(|id| ListedSession {
            session_id: id.to_string(),
            cwd: "/work/fake-one".to_string(),
            title: Some(format!("Fake {id}")),
            updated_ms: Some(5),
        })
        .collect();
    Store::open(path)
        .unwrap()
        .replace_listed(agent, &rows)
        .unwrap();
}

#[test]
fn refresh_needs_consent() {
    let (_dir, path) = index();
    put_listed(&path, "custom-1", &["kept-1"]);
    let listed = Cell::new(false);
    let answer = refresh_command(
        Some(&path),
        || Err("The agent was not started".to_string()),
        |_| {
            listed.set(true);
            Ok(listing(
                vec![entry("new-1", "/work/fake-one", Some("New"))],
                false,
                0,
            ))
        },
    );
    assert_eq!(answer, Err("The agent was not started".to_string()));
    assert!(!listed.get());
    assert_eq!(ids_of(&path, "custom-1"), vec!["acp:custom-1:kept-1"]);
}

#[test]
fn refresh_of_an_agent_that_does_not_list_keeps_its_rows() {
    let (_dir, path) = index();
    let first = refresh_command(
        Some(&path),
        || Ok(launch("custom-1")),
        |l| {
            assert_eq!(l.agent_id, "custom-1");
            Ok(listing(
                vec![
                    entry("sess-1", "/work/fake-one", Some("Fake one")),
                    entry("sess-2", "/work/fake-two", None),
                ],
                false,
                0,
            ))
        },
    );
    let expected = HistoryReport {
        supported: true,
        count: 2,
        truncated: false,
        dropped: 0,
    };
    assert_eq!(first, Ok(expected));
    let before = ids_of(&path, "custom-1");
    assert_eq!(before, vec!["acp:custom-1:sess-1", "acp:custom-1:sess-2"]);

    let second = refresh_command(
        Some(&path),
        || Ok(launch("custom-1")),
        |_| Ok(unsupported()),
    );
    assert!(!second.unwrap().supported);
    assert_eq!(ids_of(&path, "custom-1"), before);

    let failed = refresh_command(
        Some(&path),
        || Ok(launch("custom-1")),
        |_| Err("Could not read the agent's sessions: fake failure".to_string()),
    );
    assert_eq!(
        failed,
        Err("Could not read the agent's sessions: fake failure".to_string())
    );
    assert_eq!(ids_of(&path, "custom-1"), before);
    assert_eq!(ids_of(&path, "claude-code"), vec!["file-a"]);
}

#[test]
fn refresh_without_an_index_says_so() {
    let resolved = Cell::new(false);
    let listed = Cell::new(false);
    let answer = refresh_command(
        None,
        || {
            resolved.set(true);
            Ok(launch("custom-1"))
        },
        |_| {
            listed.set(true);
            Ok(unsupported())
        },
    );
    assert_eq!(
        answer,
        Err("The session index is not available".to_string())
    );
    assert!(!resolved.get());
    assert!(!listed.get());
}

#[test]
fn forgetting_removes_one_agents_rows() {
    let (_dir, path) = index();
    put_listed(&path, "custom-1", &["one-a", "one-b"]);
    put_listed(&path, "custom-2", &["two-a"]);

    assert_eq!(forget_in(&path, "custom-2"), Ok(()));

    assert!(ids_of(&path, "custom-2").is_empty());
    assert_eq!(
        ids_of(&path, "custom-1"),
        vec!["acp:custom-1:one-a", "acp:custom-1:one-b"]
    );
    assert_eq!(ids_of(&path, "claude-code"), vec!["file-a"]);
    let store = Store::open(&path).unwrap();
    assert!(store.search("two", 10).unwrap().is_empty());
    assert_eq!(store.search("prompt", 10).unwrap()[0].session.id, "file-a");
}

fn live(key: &str, agent_id: Option<&str>) -> LiveSession {
    LiveSession {
        key: key.to_string(),
        cwd: "/work/fake-one".to_string(),
        resume_id: None,
        agent_session_id: Some("fake-acp-session".to_string()),
        profile_id: None,
        permission_mode: None,
        model: None,
        state: "closed".to_string(),
        agent_id: agent_id.map(str::to_string),
    }
}

#[test]
fn refresh_after_close() {
    let closed = json!({ "kind": "closed", "reason": "fake reason" });
    let only_one = |id: &str| id == "custom-1";

    assert_eq!(
        should_refresh(&live("s-1", Some("custom-1")), &closed, only_one),
        Some("custom-1".to_string())
    );
    assert_eq!(
        should_refresh(&live("s-2", Some("custom-2")), &closed, only_one),
        None
    );
    assert_eq!(should_refresh(&live("s-3", None), &closed, |_| true), None);
    for other in [
        json!({ "kind": "ready" }),
        json!({ "kind": "turnEnd", "isError": false, "durationMs": 5 }),
        json!({ "kind": "error", "message": "fake error" }),
    ] {
        assert_eq!(
            should_refresh(&live("s-1", Some("custom-1")), &other, only_one),
            None,
            "{other}"
        );
    }
}

#[test]
fn history_dto_shapes() {
    let report = HistoryReport {
        supported: true,
        count: 2,
        truncated: true,
        dropped: 3,
    };
    assert_eq!(
        serde_json::to_value(report).unwrap(),
        json!({ "supported": true, "count": 2, "truncated": true, "dropped": 3 })
    );

    let (_dir, path) = index();
    let sessions = vec![
        entry("good-1", "/work/fake-one", Some("Fake good")),
        entry("bad id", "/work/fake-one", Some("Fake spaced")),
        entry("share-1", "\\\\host\\share", Some("Fake share")),
        entry("slashes-1", "//host/x", Some("Fake slashes")),
    ];
    let answer = refresh(&path, &launch("custom-1"), |_| {
        Ok(listing(sessions, true, 2))
    });
    let expected = HistoryReport {
        supported: true,
        count: 1,
        truncated: true,
        dropped: 5,
    };
    assert_eq!(answer, Ok(expected));
    assert_eq!(ids_of(&path, "custom-1"), vec!["acp:custom-1:good-1"]);
}
