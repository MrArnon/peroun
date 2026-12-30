use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use peroun_lib::{AppState, ListQuery, index_status, list_sessions};
use peroun_test_tools::{IsolationOptions, isolated_agent_env_with};
use rusqlite::Connection;

struct Machine {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    projects: PathBuf,
    db: PathBuf,
}

// A fresh machine: a temporary home and agent folder, and no projects folder yet.
fn fresh_machine() -> Machine {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let env = isolated_agent_env_with(&base.join("agent"), IsolationOptions { key: false });
    let var = |name: &str| {
        env.iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| PathBuf::from(v))
            .unwrap_or_else(|| panic!("{name} is not set"))
    };
    let home = var("HOME");
    let agent = var("CLAUDE_CONFIG_DIR");
    for dir in [&home, &agent] {
        assert!(
            fs::canonicalize(dir).unwrap().starts_with(&base),
            "{} is outside the test folder",
            dir.display()
        );
    }
    let projects = agent.join("projects");
    assert!(!projects.exists());
    let db = base.join("app-data").join("index.db");
    fs::create_dir_all(db.parent().unwrap()).unwrap();
    Machine {
        _tmp: tmp,
        home,
        projects,
        db,
    }
}

fn started(m: &Machine) -> AppState {
    assert!(m.home.is_dir());
    let state = AppState::new(&m.db, &[("inherit".to_string(), m.projects.clone())]).unwrap();
    state.start_background(|_| {});
    state
}

fn write_session(projects: &Path, id: &str) {
    let proj = projects.join("-tmp-fake-first-start");
    fs::create_dir_all(&proj).unwrap();
    let content = format!(
        "{{\"type\":\"user\",\"sessionId\":\"{id}\",\"timestamp\":\"2026-03-01T10:00:00.000Z\",\"cwd\":\"/tmp/fake-first-start\",\"message\":{{\"role\":\"user\",\"content\":\"hello there\"}}}}\n\
         {{\"type\":\"ai-title\",\"sessionId\":\"{id}\",\"aiTitle\":\"First start\"}}\n"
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
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

#[test]
fn a_missing_projects_folder_is_no_error() {
    let m = fresh_machine();
    let state = started(&m);

    let idle = wait_for(Duration::from_secs(10), || {
        let s = index_status(&state);
        assert_eq!(s.last_error, None, "a missing projects folder set an error");
        (!s.indexing).then_some(s)
    })
    .expect("the index kept saying it was indexing while the folder was missing");
    assert_eq!(idle.sessions, 0);

    // Past at least one of the watcher's checks for the folder.
    let end = Instant::now() + Duration::from_secs(7);
    while Instant::now() < end {
        let s = index_status(&state);
        assert_eq!(s.last_error, None, "a missing projects folder set an error");
        assert!(
            !s.indexing,
            "the index says it is indexing a folder that does not exist"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(!m.projects.exists(), "the index made the projects folder");
    assert_eq!(list_sessions(&state, query()).unwrap(), vec![]);
}

#[test]
fn indexing_starts_when_the_folder_appears() {
    let m = fresh_machine();
    let state = started(&m);
    wait_for(Duration::from_secs(10), || {
        (!index_status(&state).indexing).then_some(())
    })
    .expect("the index never settled while the folder was missing");

    fs::create_dir_all(&m.projects).unwrap();
    write_session(&m.projects, "fake-first-start-1");

    let rows = wait_for(Duration::from_secs(10), || {
        let rows = list_sessions(&state, query()).ok()?;
        (!rows.is_empty()).then_some(rows)
    })
    .expect("a session written after the folder appeared was never indexed");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "fake-first-start-1");
    let s = wait_for(Duration::from_secs(10), || {
        let s = index_status(&state);
        (!s.indexing).then_some(s)
    })
    .expect("the index never became idle");
    assert_eq!(s.last_error, None);
    assert_eq!(s.sessions, 1);
}

#[test]
fn other_index_errors_still_show() {
    let m = fresh_machine();
    write_session(&m.projects, "fake-locked-1");
    {
        let conn = Connection::open(&m.db).unwrap();
        conn.execute_batch("CREATE TABLE keep_me (v TEXT NOT NULL);")
            .unwrap();
    }
    let locker = Connection::open(&m.db).unwrap();
    locker
        .execute_batch("BEGIN EXCLUSIVE; INSERT INTO keep_me VALUES ('pending');")
        .unwrap();
    let state = started(&m);
    let err = wait_for(Duration::from_secs(15), || index_status(&state).last_error)
        .expect("an index that cannot open showed no error");
    assert!(!err.is_empty());
    assert!(
        !err.contains("projects directory not found"),
        "the error names the projects folder: {err}"
    );
    locker.execute_batch("ROLLBACK").unwrap();
}
