use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use peroun_index::{FileState, ListQuery, MatchField, SessionMeta, Store};

fn meta(id: &str, title: &str, updated: i64) -> SessionMeta {
    SessionMeta {
        id: id.to_string(),
        title: title.to_string(),
        file: PathBuf::from(format!("{id}.jsonl")),
        agent: "claude-code".to_string(),
        updated_ms: Some(updated),
        ..SessionMeta::default()
    }
}

fn child(id: &str, parent: &str, title: &str, updated: i64) -> SessionMeta {
    SessionMeta {
        parent_id: Some(parent.to_string()),
        ..meta(id, title, updated)
    }
}

fn st(offset: u64, size: u64) -> FileState {
    FileState { offset, size }
}

fn q(repo: Option<&str>, limit: u32, offset: u32) -> ListQuery {
    ListQuery {
        repo: repo.map(str::to_string),
        limit,
        offset,
        agent: None,
    }
}

fn ids(rows: &[peroun_index::SessionRow]) -> Vec<String> {
    rows.iter().map(|r| r.id.clone()).collect()
}

#[test]
fn put_then_get_roundtrip() {
    let mut store = Store::open_in_memory().unwrap();
    let mut m = meta("s1", "Fix login", 1_700_000_000_000);
    m.cwd = Some("/work/app".to_string());
    m.git_branch = Some("main".to_string());
    m.first_prompt = Some("please fix login".to_string());
    m.started_ms = Some(1_699_999_000_000);
    m.model = Some("model-x".to_string());
    m.input_tokens = 120;
    m.output_tokens = 45;
    m.user_messages = 3;
    m.malformed_lines = 1;
    m.files = BTreeSet::from(["src/a.rs".to_string(), "src/b.rs".to_string()]);
    store
        .put_session(&m, &["please fix login".to_string()], st(10, 20))
        .unwrap();

    assert_eq!(store.get("s1").unwrap(), Some(m));
    assert_eq!(store.get("missing").unwrap(), None);
}

#[test]
fn list_top_level_newest_first() {
    let mut store = Store::open_in_memory().unwrap();
    store
        .put_session(&meta("old", "Old", 100), &[], st(0, 1))
        .unwrap();
    store
        .put_session(&meta("new", "New", 300), &[], st(0, 1))
        .unwrap();
    store
        .put_session(&meta("mid", "Mid", 200), &[], st(0, 1))
        .unwrap();
    store
        .put_session(&child("new/subagents/a", "new", "Sub", 999), &[], st(0, 1))
        .unwrap();

    let rows = store.list(&q(None, 10, 0)).unwrap();
    assert_eq!(ids(&rows), vec!["new", "mid", "old"]);
    assert_eq!(rows[0].title, "New");
    assert_eq!(rows[0].updated_ms, Some(300));

    let page = store.list(&q(None, 1, 1)).unwrap();
    assert_eq!(ids(&page), vec!["mid"]);
}

#[test]
fn list_filters_by_repo() {
    let mut store = Store::open_in_memory().unwrap();
    for (id, cwd, t) in [
        ("a", "/work/one", 1),
        ("b", "/work/two", 2),
        ("c", "/work/one", 3),
    ] {
        let mut m = meta(id, id, t);
        m.cwd = Some(cwd.to_string());
        store.put_session(&m, &[], st(0, 1)).unwrap();
    }
    let rows = store.list(&q(Some("/work/one"), 10, 0)).unwrap();
    assert_eq!(ids(&rows), vec!["c", "a"]);
    assert_eq!(rows[0].cwd.as_deref(), Some("/work/one"));
    assert!(store.list(&q(Some("/work"), 10, 0)).unwrap().is_empty());
}

#[test]
fn child_count_and_children() {
    let mut store = Store::open_in_memory().unwrap();
    let mut p = meta("p", "Parent", 500);
    p.user_messages = 7;
    store.put_session(&p, &[], st(0, 1)).unwrap();
    store
        .put_session(&child("p/subagents/a", "p", "Child A", 400), &[], st(0, 1))
        .unwrap();
    store
        .put_session(&child("p/subagents/b", "p", "Child B", 450), &[], st(0, 1))
        .unwrap();
    store
        .put_session(&meta("q", "Other", 100), &[], st(0, 1))
        .unwrap();

    let rows = store.list(&q(None, 10, 0)).unwrap();
    let prow = rows.iter().find(|r| r.id == "p").unwrap();
    assert_eq!(prow.child_count, 2);
    assert_eq!(prow.user_messages, 7);
    assert_eq!(rows.iter().find(|r| r.id == "q").unwrap().child_count, 0);

    let kids = store.children("p").unwrap();
    let mut got = ids(&kids);
    got.sort();
    assert_eq!(got, vec!["p/subagents/a", "p/subagents/b"]);
    assert!(kids.iter().all(|k| k.parent_id.as_deref() == Some("p")));
    assert!(store.children("q").unwrap().is_empty());
}

#[test]
fn search_title_prompt_file() {
    let mut store = Store::open_in_memory().unwrap();
    store
        .put_session(&meta("t", "Quokka migration", 3), &[], st(0, 1))
        .unwrap();
    store
        .put_session(
            &meta("p", "Unrelated", 2),
            &["investigate the wombat crash".to_string()],
            st(0, 1),
        )
        .unwrap();
    let mut f = meta("f", "Nothing", 1);
    f.files = BTreeSet::from(["src/widgets/gadget.rs".to_string()]);
    store.put_session(&f, &[], st(0, 1)).unwrap();

    let hits = store.search("QUOKKA", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.id, "t");
    assert_eq!(hits[0].matched_in, MatchField::Title);
    assert_eq!(hits[0].via_child, None);

    let hits = store.search("wombat", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.id, "p");
    assert_eq!(hits[0].matched_in, MatchField::Prompt);

    let hits = store.search("gadget", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.id, "f");
    assert_eq!(hits[0].matched_in, MatchField::File);

    assert!(store.search("nonexistentterm", 10).unwrap().is_empty());
    assert!(store.search("   ", 10).unwrap().is_empty());
    assert!(store.search("", 10).unwrap().is_empty());
}

#[test]
fn search_prefix_last_term() {
    let mut store = Store::open_in_memory().unwrap();
    store
        .put_session(
            &meta("s", "Plain", 1),
            &["refactor the authentication module".to_string()],
            st(0, 1),
        )
        .unwrap();

    let hits = store.search("refactor authen", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.id, "s");
    assert!(store.search("authen refactor", 10).unwrap().is_empty());
    assert_eq!(store.search("authentication", 10).unwrap().len(), 1);
}

#[test]
fn subagent_hit_maps_to_parent() {
    let mut store = Store::open_in_memory().unwrap();
    store
        .put_session(&meta("p", "Parent title", 10), &[], st(0, 1))
        .unwrap();
    let cid = "p/subagents/agent-1";
    store
        .put_session(
            &child(cid, "p", "Helper", 9),
            &["hunt the zebra bug".to_string()],
            st(0, 1),
        )
        .unwrap();

    let hits = store.search("zebra", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.id, "p");
    assert_eq!(hits[0].session.child_count, 1);
    assert_eq!(hits[0].via_child.as_deref(), Some(cid));
    assert_eq!(hits[0].matched_in, MatchField::Prompt);

    store
        .put_session(
            &meta("p", "Parent title", 10),
            &["zebra at parent too".to_string()],
            st(1, 2),
        )
        .unwrap();
    let hits = store.search("zebra", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.id, "p");
}

#[test]
fn fts_special_chars_never_error() {
    let mut store = Store::open_in_memory().unwrap();
    store
        .put_session(
            &meta("s", "Title with x and a", 1),
            &["some prompt about col".to_string()],
            st(0, 1),
        )
        .unwrap();
    for text in [
        "\"",
        "-x",
        "a*",
        "col:",
        "(",
        "\"unterminated",
        "a OR",
        "NEAR(",
        "^ ) (",
    ] {
        assert!(store.search(text, 10).is_ok(), "query {text:?} errored");
    }
}

#[test]
fn file_state_roundtrip() {
    let mut store = Store::open_in_memory().unwrap();
    let m = meta("s", "T", 1);
    assert_eq!(store.file_state(Path::new("s.jsonl")).unwrap(), None);
    store.put_session(&m, &[], st(100, 200)).unwrap();
    assert_eq!(
        store.file_state(Path::new("s.jsonl")).unwrap(),
        Some(st(100, 200))
    );
    store.put_session(&m, &[], st(300, 400)).unwrap();
    assert_eq!(
        store.file_state(Path::new("s.jsonl")).unwrap(),
        Some(st(300, 400))
    );
    assert_eq!(store.file_state(Path::new("other.jsonl")).unwrap(), None);

    assert_eq!(store.parser_version().unwrap(), None);
    store.set_parser_version(4).unwrap();
    assert_eq!(store.parser_version().unwrap(), Some(4));
    assert_eq!(Store::SCHEMA_VERSION, 2);
}

#[test]
fn remove_file_cascades_children() {
    let mut store = Store::open_in_memory().unwrap();
    store
        .put_session(&meta("p", "Parent", 10), &["gryphon".to_string()], st(0, 1))
        .unwrap();
    let c = child("p/subagents/a", "p", "Kid", 9);
    store
        .put_session(&c, &["gryphon kid".to_string()], st(0, 1))
        .unwrap();
    store
        .put_session(&meta("keep", "Keep", 5), &[], st(0, 1))
        .unwrap();

    store.remove_file(Path::new("p.jsonl")).unwrap();

    assert_eq!(store.get("p").unwrap(), None);
    assert_eq!(store.get("p/subagents/a").unwrap(), None);
    assert!(store.children("p").unwrap().is_empty());
    assert_eq!(store.file_state(Path::new("p.jsonl")).unwrap(), None);
    assert!(store.search("gryphon", 10).unwrap().is_empty());
    assert_eq!(ids(&store.list(&q(None, 10, 0)).unwrap()), vec!["keep"]);
    assert!(store.get("keep").unwrap().is_some());

    store.remove_file(Path::new("never-seen.jsonl")).unwrap();
}

#[test]
fn reopen_file_db_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("index.db");
    let m = meta("s", "Persistent narwhal", 42);
    {
        let mut store = Store::open(&path).unwrap();
        store
            .put_session(&m, &["narwhal prompt".to_string()], st(7, 9))
            .unwrap();
        store.set_parser_version(2).unwrap();
    }
    assert!(path.exists());
    let mut store = Store::open(&path).unwrap();
    assert_eq!(store.get("s").unwrap(), Some(m));
    assert_eq!(
        store.file_state(Path::new("s.jsonl")).unwrap(),
        Some(st(7, 9))
    );
    assert_eq!(store.parser_version().unwrap(), Some(2));
    assert_eq!(store.search("narwhal", 10).unwrap().len(), 1);

    store.clear().unwrap();
    assert_eq!(store.get("s").unwrap(), None);
    assert!(store.search("narwhal", 10).unwrap().is_empty());
}

#[test]
fn project_cwd_roundtrip() {
    let mut store = Store::open_in_memory().unwrap();
    let mut m = meta("p1", "Project dir", 1_700_000_000_000);
    m.cwd = Some("/work/app/sub".to_string());
    m.project_cwd = Some("/work/app".to_string());
    store.put_session(&m, &[], st(1, 2)).unwrap();
    let got = store.get("p1").unwrap().unwrap();
    assert_eq!(got.project_cwd.as_deref(), Some("/work/app"));
    assert_eq!(got, m);
}
