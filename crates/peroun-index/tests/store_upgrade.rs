use std::collections::BTreeSet;
use std::path::PathBuf;

use peroun_index::{FileState, ListQuery, SessionMeta, Store};
use rusqlite::Connection;

const V1_SCHEMA: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
INSERT INTO meta VALUES ('schema_version', '1');
CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
    parent_id TEXT,
    provider TEXT NOT NULL,
    file TEXT NOT NULL,
    cwd TEXT,
    git_branch TEXT,
    title TEXT NOT NULL,
    first_prompt TEXT,
    started_ms INTEGER,
    updated_ms INTEGER,
    model TEXT,
    input_tokens INTEGER NOT NULL,
    output_tokens INTEGER NOT NULL,
    files TEXT NOT NULL,
    user_messages INTEGER NOT NULL,
    malformed_lines INTEGER NOT NULL
);
CREATE INDEX sessions_cwd ON sessions(cwd, updated_ms);
CREATE TABLE files (path TEXT PRIMARY KEY, offset INTEGER NOT NULL, size INTEGER NOT NULL);
INSERT INTO sessions VALUES ('old', NULL, 'claude', '/x/old.jsonl', '/x', NULL, 't', NULL,
    NULL, NULL, NULL, 0, 0, '[]', 1, 0);
";

#[test]
fn schema_one_index_is_rebuilt() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("index.db");
    Connection::open(&db)
        .unwrap()
        .execute_batch(V1_SCHEMA)
        .unwrap();

    let mut store = Store::open_or_rebuild(&db).unwrap();
    let meta = SessionMeta {
        id: "new".to_string(),
        parent_id: None,
        agent: "claude".to_string(),
        file: PathBuf::from("/x/new.jsonl"),
        cwd: Some("/x".to_string()),
        project_cwd: Some("/x".to_string()),
        git_branch: None,
        title: "fresh".to_string(),
        first_prompt: None,
        started_ms: None,
        updated_ms: Some(1),
        model: None,
        input_tokens: 0,
        output_tokens: 0,
        files: BTreeSet::new(),
        user_messages: 1,
        malformed_lines: 0,
    };
    store
        .put_session(&meta, &[], FileState { offset: 1, size: 1 })
        .unwrap();
    let q = ListQuery {
        repo: None,
        limit: 10,
        offset: 0,
        agent: None,
    };
    let ids: Vec<String> = store.list(&q).unwrap().into_iter().map(|r| r.id).collect();
    assert_eq!(ids, ["new"]);
}
