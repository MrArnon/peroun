use std::fs;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use peroun_lib::{AppState, ListQuery, SyncReport, index_status, list_sessions};
use rusqlite::Connection;

fn write_session(dir: &Path, id: &str) {
    let proj = dir.join("-tmp-proj");
    fs::create_dir_all(&proj).unwrap();
    let content = format!(
        "{{\"type\":\"user\",\"sessionId\":\"{id}\",\"timestamp\":\"2026-03-01T10:00:00.000Z\",\"cwd\":\"/tmp/proj\",\"message\":{{\"role\":\"user\",\"content\":\"hello there\"}}}}\n\
         {{\"type\":\"ai-title\",\"sessionId\":\"{id}\",\"aiTitle\":\"Startup\"}}\n"
    );
    fs::write(proj.join(format!("{id}.jsonl")), content).unwrap();
}

fn query() -> ListQuery {
    ListQuery {
        repo: None,
        limit: 100,
        offset: 0,
        agent: None,
    }
}

fn wait_for<T>(timeout: Duration, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + timeout;
    while Instant::now() < end {
        if let Some(v) = f() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

fn started(projects: &Path, db: &Path) -> (AppState, mpsc::Receiver<SyncReport>) {
    let state = AppState::new(db, &[("inherit".to_string(), projects.to_path_buf())]).unwrap();
    let (tx, rx) = mpsc::channel();
    state.start_background(move |r| {
        let _ = tx.send(r);
    });
    (state, rx)
}

fn table_exists(db: &Path, name: &str) -> bool {
    let conn = Connection::open(db).unwrap();
    conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [name],
        |r| r.get::<_, i64>(0),
    )
    .unwrap()
        > 0
}

#[test]
fn commands_answer_before_index_opens() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    write_session(&projects, "early");
    let db = tmp.path().join("index.db");
    let state = AppState::new(&db, &[("inherit".to_string(), projects.clone())]).unwrap();
    assert!(!db.exists(), "AppState::new must not create the index file");
    assert_eq!(list_sessions(&state, query()).unwrap(), vec![]);
    assert!(index_status(&state).indexing);
}

#[test]
fn transient_open_error_keeps_files() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    write_session(&projects, "locked");
    let db = tmp.path().join("index.db");
    {
        let conn = Connection::open(&db).unwrap();
        conn.execute_batch(
            "CREATE TABLE keep_me (v TEXT NOT NULL); INSERT INTO keep_me VALUES ('row');",
        )
        .unwrap();
    }
    let locker = Connection::open(&db).unwrap();
    locker
        .execute_batch("BEGIN EXCLUSIVE; INSERT INTO keep_me VALUES ('pending');")
        .unwrap();
    let (state, _rx) = started(&projects, &db);
    let err = wait_for(Duration::from_secs(15), || index_status(&state).last_error)
        .expect("open error was never reported");
    assert!(!err.is_empty());
    locker.execute_batch("ROLLBACK").unwrap();
    drop(locker);
    assert!(table_exists(&db, "keep_me"));
    let conn = Connection::open(&db).unwrap();
    let rows: Vec<String> = conn
        .prepare("SELECT v FROM keep_me")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(rows, ["row"]);
}

#[test]
fn corrupt_db_is_rebuilt() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    write_session(&projects, "fresh");
    let db = tmp.path().join("index.db");
    fs::write(&db, vec![0x5a_u8; 4096]).unwrap();
    let (state, _rx) = started(&projects, &db);
    let rows = wait_for(Duration::from_secs(10), || {
        let rows = list_sessions(&state, query()).ok()?;
        (!rows.is_empty()).then_some(rows)
    })
    .expect("session never listed after rebuild");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "fresh");
    assert_eq!(index_status(&state).last_error, None);
}

#[test]
fn schema_mismatch_is_rebuilt() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    write_session(&projects, "migrated");
    let db = tmp.path().join("index.db");
    {
        let conn = Connection::open(&db).unwrap();
        conn.execute_batch(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO meta VALUES ('schema_version', '999');
             CREATE TABLE keep_me (v TEXT NOT NULL);",
        )
        .unwrap();
    }
    let (state, rx) = started(&projects, &db);
    rx.recv_timeout(Duration::from_secs(20)).unwrap();
    let rows = list_sessions(&state, query()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "migrated");
    assert!(!table_exists(&db, "keep_me"));
}

#[test]
fn the_state_names_its_index_and_keeps_each_projects_folder_once() {
    let tmp = tempfile::tempdir().unwrap();
    let own = tmp.path().join("projects");
    let account = tmp.path().join("account-projects");
    let db = tmp.path().join("index.db");
    let state = AppState::new(&db, &[("inherit".to_string(), own.clone())]).unwrap();
    assert_eq!(state.index_path(), Some(db));

    let file = account.join("-fake-proj").join("fake.jsonl");
    assert_eq!(state.connection_of(&file), "inherit");
    state.add_root("acct-fake-1", &account);
    state.add_root("acct-fake-2", &account);
    assert_eq!(state.connection_of(&file), "acct-fake-1");
    assert_eq!(state.connection_of(&own.join("x.jsonl")), "inherit");
}
