use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use peroun_index::{
    FileState, ListQuery, Listed, ListedSession, MAX_LISTED_PER_AGENT, MatchField, SessionMeta,
    SessionRow, SessionSource, Store, SyncReport,
};
use rusqlite::Connection;

const BETA: &str = "beta-agent";
const GAMMA: &str = "gamma-agent";

fn db() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("index.db");
    (dir, path)
}

fn ls(id: &str, cwd: &str, title: Option<&str>, updated: i64) -> ListedSession {
    ListedSession {
        session_id: id.to_string(),
        cwd: cwd.to_string(),
        title: title.map(str::to_string),
        updated_ms: Some(updated),
    }
}

fn file_meta(id: &str, title: &str, updated: i64) -> SessionMeta {
    SessionMeta {
        id: id.to_string(),
        title: title.to_string(),
        file: PathBuf::from(format!("/fake/projects/{id}.jsonl")),
        agent: "claude-code".to_string(),
        cwd: Some("/work/fake-one".to_string()),
        project_cwd: Some("/work/fake-one".to_string()),
        updated_ms: Some(updated),
        ..SessionMeta::default()
    }
}

fn put_file_row(store: &mut Store, id: &str, title: &str, prompt: &str) {
    store
        .put_session(
            &file_meta(id, title, 100),
            &[prompt.to_string()],
            FileState {
                offset: 10,
                size: 20,
            },
        )
        .unwrap();
}

fn query(agent: Option<&str>) -> ListQuery {
    ListQuery {
        repo: None,
        limit: 100,
        offset: 0,
        agent: agent.map(str::to_string),
    }
}

fn rows_of(store: &Store, agent: &str) -> Vec<SessionRow> {
    store.list(&query(Some(agent))).unwrap()
}

fn ids_of(store: &Store, agent: &str) -> Vec<String> {
    let mut ids: Vec<String> = rows_of(store, agent).into_iter().map(|r| r.id).collect();
    ids.sort();
    ids
}

fn default_rows(store: &Store) -> String {
    format!("{:?}", store.list(&query(Some("claude-code"))).unwrap())
}

fn files_table(path: &Path) -> Vec<(String, i64, i64)> {
    let conn = Connection::open(path).unwrap();
    let mut stmt = conn
        .prepare("SELECT path, offset, size FROM files ORDER BY path")
        .unwrap();
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn sync_through_trait<S: SessionSource>(source: &mut S) -> (String, SyncReport) {
    let report = source.sync().unwrap();
    (source.agent().to_string(), report)
}

#[test]
fn listed_is_a_session_source() {
    let (_dir, path) = db();
    let mut source = Listed {
        agent: BETA.to_string(),
        rows: vec![
            ls("sess-1", "/work/fake-one", Some("Fake first"), 300),
            ls("sess-2", "/work/fake-two", Some("Fake second"), 200),
        ],
        store: Store::open(&path).unwrap(),
    };
    let (agent, report) = sync_through_trait(&mut source);
    assert_eq!(agent, BETA);
    assert_ne!(report, SyncReport::default());

    let other = Store::open(&path).unwrap();
    assert_eq!(
        ids_of(&other, BETA),
        vec!["acp:beta-agent:sess-1", "acp:beta-agent:sess-2"]
    );
}

#[test]
fn replace_listed_swaps_one_agents_rows() {
    let (_dir, path) = db();
    let mut store = Store::open(&path).unwrap();
    let first = [
        ls("old-1", "/work/fake-one", Some("Old one"), 1),
        ls("old-2", "/work/fake-one", Some("Old two"), 2),
    ];
    assert_eq!(store.replace_listed(BETA, &first).unwrap(), 2);
    let gamma = [ls("g-1", "/work/fake-two", Some("Gamma one"), 3)];
    assert_eq!(store.replace_listed(GAMMA, &gamma).unwrap(), 1);

    let second = [ls("new-1", "/work/fake-one", Some("New one"), 4)];
    assert_eq!(store.replace_listed(BETA, &second).unwrap(), 1);

    assert_eq!(ids_of(&store, BETA), vec!["acp:beta-agent:new-1"]);
    assert_eq!(ids_of(&store, GAMMA), vec!["acp:gamma-agent:g-1"]);
    assert_eq!(store.get("acp:beta-agent:old-1").unwrap(), None);
    assert!(store.search("Old", 10).unwrap().is_empty());
    assert_eq!(store.search("Gamma", 10).unwrap().len(), 1);

    assert_eq!(store.replace_listed(BETA, &[]).unwrap(), 0);
    assert!(ids_of(&store, BETA).is_empty());
    assert_eq!(ids_of(&store, GAMMA), vec!["acp:gamma-agent:g-1"]);
}

#[test]
fn listed_rows_never_touch_file_rows() {
    let (_dir, path) = db();
    let mut store = Store::open(&path).unwrap();
    put_file_row(
        &mut store,
        "file-a",
        "File alpha",
        "fake prompt about otters",
    );
    put_file_row(
        &mut store,
        "file-b",
        "File beta",
        "fake prompt about herons",
    );
    let before_rows = default_rows(&store);
    assert!(before_rows.contains("file-a") && before_rows.contains("file-b"));
    let before_a = store.get("file-a").unwrap();
    let before_files = files_table(&path);
    assert_eq!(before_files.len(), 2);

    let rows = [ls("sess-1", "/work/fake-one", Some("Listed alpha"), 500)];
    assert_eq!(store.replace_listed(BETA, &rows).unwrap(), 1);
    assert_eq!(store.replace_listed(BETA, &[]).unwrap(), 0);
    assert_eq!(store.replace_listed(BETA, &rows).unwrap(), 1);

    assert_eq!(default_rows(&store), before_rows);
    assert_eq!(store.get("file-a").unwrap(), before_a);
    assert_eq!(files_table(&path), before_files);
    assert_eq!(store.search("otters", 10).unwrap()[0].session.id, "file-a");

    for refused in ["claude-code", "a/b", "", "bad agent"] {
        assert!(
            store.replace_listed(refused, &rows).is_err(),
            "agent {refused:?} was accepted"
        );
    }
    assert_eq!(default_rows(&store), before_rows);
    assert_eq!(files_table(&path), before_files);
    assert_eq!(ids_of(&store, BETA), vec!["acp:beta-agent:sess-1"]);
    assert!(ids_of(&store, "a/b").is_empty());
}

#[test]
fn listed_titles_are_searchable() {
    let (_dir, path) = db();
    let mut store = Store::open(&path).unwrap();
    let rows = [ls(
        "sess-quokka",
        "/work/zanzibar",
        Some("Fake capybara refactor"),
        10,
    )];
    store.replace_listed(BETA, &rows).unwrap();

    let hits = store.search("capybara", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.id, "acp:beta-agent:sess-quokka");
    assert_eq!(hits[0].matched_in, MatchField::Title);
    assert!(hits[0].session.listed);

    assert!(store.search("zanzibar", 10).unwrap().is_empty());
    assert!(store.search("quokka", 10).unwrap().is_empty());
}

#[test]
fn untitled_rows_get_the_placeholder() {
    let (_dir, path) = db();
    let mut store = Store::open(&path).unwrap();
    store
        .replace_listed(BETA, &[ls("sess-1", "/work/fake-one", None, 10)])
        .unwrap();
    let rows = rows_of(&store, BETA);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, "(untitled)");
    let meta = store.get("acp:beta-agent:sess-1").unwrap().unwrap();
    assert_eq!(meta.title, "(untitled)");
}

#[test]
fn listed_rows_carry_agent_and_agent_session_id() {
    let (_dir, path) = db();
    let mut store = Store::open(&path).unwrap();
    put_file_row(&mut store, "file-a", "File alpha", "fake prompt");
    store
        .replace_listed(BETA, &[ls("sess-1", "/work/fake-one", Some("Listed"), 700)])
        .unwrap();

    let rows = rows_of(&store, BETA);
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.id, "acp:beta-agent:sess-1");
    assert_eq!(row.agent, BETA);
    assert_eq!(row.agent_session_id, "sess-1");
    assert!(row.listed);
    assert_eq!(row.cwd.as_deref(), Some("/work/fake-one"));
    assert_eq!(row.updated_ms, Some(700));
    assert_eq!(row.user_messages, 0);
    assert_eq!(row.child_count, 0);
    assert!(store.children(&row.id).unwrap().is_empty());

    let json = serde_json::to_value(row).unwrap();
    assert_eq!(json["agent"], BETA);
    assert_eq!(json["agentSessionId"], "sess-1");
    assert_eq!(json["listed"], true);

    let meta = store.get(&row.id).unwrap().unwrap();
    assert_eq!(meta.agent, BETA);
    assert_eq!(meta.file, PathBuf::from("listed:beta-agent"));
    assert_eq!(meta.project_cwd.as_deref(), Some("/work/fake-one"));
    assert_eq!(meta.started_ms, Some(700));
    assert_eq!((meta.input_tokens, meta.output_tokens), (0, 0));
    assert_eq!((meta.user_messages, meta.malformed_lines), (0, 0));
    assert!(meta.files.is_empty());

    let file_rows = rows_of(&store, "claude-code");
    assert_eq!(file_rows.len(), 1);
    assert_eq!(file_rows[0].agent, "claude-code");
    assert_eq!(file_rows[0].agent_session_id, "file-a");
    assert!(!file_rows[0].listed);
}

#[test]
fn listed_rows_are_capped() {
    let (_dir, path) = db();
    let mut store = Store::open(&path).unwrap();
    assert_eq!(MAX_LISTED_PER_AGENT, 5_000);
    let rows: Vec<ListedSession> = (0..=MAX_LISTED_PER_AGENT)
        .map(|n| {
            ls(
                &format!("sess-{n}"),
                "/work/fake-one",
                Some("Fake"),
                n as i64,
            )
        })
        .collect();
    assert_eq!(rows.len(), 5_001);
    assert_eq!(store.replace_listed(BETA, &rows).unwrap(), 5_000);
    assert!(store.get("acp:beta-agent:sess-0").unwrap().is_some());
    assert!(store.get("acp:beta-agent:sess-4999").unwrap().is_some());
    assert_eq!(store.get("acp:beta-agent:sess-5000").unwrap(), None);
}

#[test]
fn listed_rows_skip_network_folders_and_bad_ids() {
    let (_dir, path) = db();
    let mut store = Store::open(&path).unwrap();
    let rows = [
        ls("good-unix", "/work/fake-one", Some("Fake unix"), 1),
        ls("good-drive", "C:\\work\\fake-two", Some("Fake drive"), 2),
        ls("share", "\\\\host\\x", Some("Fake share"), 3),
        ls("slashes", "//host/x", Some("Fake slashes"), 4),
        ls("bad id", "/work/fake-one", Some("Fake spaced"), 5),
    ];
    assert_eq!(store.replace_listed(BETA, &rows).unwrap(), 2);
    assert_eq!(
        ids_of(&store, BETA),
        vec!["acp:beta-agent:good-drive", "acp:beta-agent:good-unix"]
    );
    assert!(store.search("share", 10).unwrap().is_empty());
    assert!(store.search("spaced", 10).unwrap().is_empty());
}

#[test]
fn clear_keeps_listed_rows() {
    let (_dir, path) = db();
    let mut store = Store::open(&path).unwrap();
    put_file_row(
        &mut store,
        "file-a",
        "File gryphon",
        "fake prompt about gryphons",
    );
    store
        .replace_listed(
            BETA,
            &[ls("sess-1", "/work/fake-one", Some("Listed walrus"), 9)],
        )
        .unwrap();

    store.clear().unwrap();

    assert_eq!(store.get("file-a").unwrap(), None);
    assert!(rows_of(&store, "claude-code").is_empty());
    assert!(store.search("gryphon", 10).unwrap().is_empty());
    assert_eq!(ids_of(&store, BETA), vec!["acp:beta-agent:sess-1"]);
    let hits = store.search("walrus", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.id, "acp:beta-agent:sess-1");
}

#[test]
fn a_refresh_waits_for_the_indexer() {
    let (_dir, path) = db();
    let mut first = Store::open(&path).unwrap();
    first
        .replace_listed(BETA, &[ls("old-1", "/work/fake-one", Some("Old"), 1)])
        .unwrap();
    drop(first);
    let reader = Store::open(&path).unwrap();
    let mut refresher = Store::open(&path).unwrap();

    let (held, is_held) = mpsc::channel();
    let holder_path = path.clone();
    let holder = thread::spawn(move || {
        let conn = Connection::open(&holder_path).unwrap();
        conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        held.send(()).unwrap();
        thread::sleep(Duration::from_millis(200));
        conn.execute_batch("COMMIT").unwrap();
    });
    is_held.recv().unwrap();
    let started = Instant::now();
    let refresh = thread::spawn(move || {
        let rows = [ls("new-1", "/work/fake-one", Some("New"), 2)];
        let answer = refresher
            .replace_listed(BETA, &rows)
            .map_err(|e| e.to_string());
        (answer, started.elapsed())
    });

    thread::sleep(Duration::from_millis(50));
    assert_eq!(ids_of(&reader, BETA), vec!["acp:beta-agent:old-1"]);

    let (answer, waited) = refresh.join().unwrap();
    holder.join().unwrap();
    assert_eq!(answer, Ok(1));
    assert!(waited >= Duration::from_millis(150), "waited {waited:?}");
    assert_eq!(ids_of(&reader, BETA), vec!["acp:beta-agent:new-1"]);
}
