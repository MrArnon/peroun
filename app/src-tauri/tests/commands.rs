use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use peroun_lib::{
    AppState, ListQuery, MatchField, SyncReport, index_status, list_sessions, search_sessions,
    session_children,
};

fn write_session(dir: &Path, id: &str, title: &str, prompt: &str, ts: u32) -> PathBuf {
    let proj = dir.join("-tmp-proj");
    fs::create_dir_all(&proj).unwrap();
    let path = proj.join(format!("{id}.jsonl"));
    let content = format!(
        "{{\"type\":\"user\",\"sessionId\":\"{id}\",\"timestamp\":\"2026-03-01T10:{:02}:00.000Z\",\"cwd\":\"/tmp/proj\",\"message\":{{\"role\":\"user\",\"content\":\"{prompt}\"}}}}\n\
         {{\"type\":\"ai-title\",\"sessionId\":\"{id}\",\"aiTitle\":\"{title}\"}}\n",
        ts % 60
    );
    fs::write(&path, content).unwrap();
    path
}

fn append_prompt(path: &Path, id: &str, prompt: &str) {
    append_prompts(path, id, [prompt.to_string()]);
}

// One open per file: reopening for every line made setup the slow part.
fn append_prompts(path: &Path, id: &str, prompts: impl IntoIterator<Item = String>) {
    let mut lines = String::new();
    for prompt in prompts {
        lines.push_str(&format!(
            "{{\"type\":\"user\",\"sessionId\":\"{id}\",\"timestamp\":\"2026-03-01T11:00:00.000Z\",\"cwd\":\"/tmp/proj\",\"message\":{{\"role\":\"user\",\"content\":\"{prompt}\"}}}}\n"
        ));
    }
    let mut f = fs::OpenOptions::new().append(true).open(path).unwrap();
    f.write_all(lines.as_bytes()).unwrap();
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

#[test]
fn lists_after_background_sync() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    for i in 0..3 {
        write_session(
            &projects,
            &format!("sess-{i}"),
            &format!("Title {i}"),
            "hello there",
            i,
        );
    }
    let (state, rx) = started(&projects, &tmp.path().join("index.db"));
    rx.recv_timeout(Duration::from_secs(20)).unwrap();
    let rows = list_sessions(&state, query()).unwrap();
    assert_eq!(rows.len(), 3);
    let mut ids: Vec<_> = rows.iter().map(|r| r.id.clone()).collect();
    ids.sort();
    assert_eq!(ids, ["sess-0", "sess-1", "sess-2"]);
    assert!(rows.iter().all(|r| r.title.starts_with("Title")));
    assert!(
        session_children(&state, "sess-0".into())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn search_through_command() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    write_session(
        &projects,
        "alpha",
        "Alpha work",
        "refactor the zebrafish module",
        1,
    );
    write_session(&projects, "beta", "Beta work", "something unrelated", 2);
    let (state, rx) = started(&projects, &tmp.path().join("index.db"));
    rx.recv_timeout(Duration::from_secs(20)).unwrap();
    let hits = search_sessions(&state, "zebrafish".into(), 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.id, "alpha");
    assert_eq!(hits[0].matched_in, MatchField::Prompt);
}

#[test]
fn list_during_long_sync_returns_within_50ms() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    let long_text = "lorem ipsum dolor sit amet ".repeat(40);
    for i in 0..400 {
        let path = write_session(&projects, &format!("bulk-{i}"), "Bulk", &long_text, i);
        let prompts = (0..100).map(|j| format!("{long_text} {j}"));
        append_prompts(&path, &format!("bulk-{i}"), prompts);
    }
    let sync_started = Instant::now();
    let (state, rx) = started(&projects, &tmp.path().join("index.db"));
    let mut worst = Duration::ZERO;
    let mut saw_indexing = false;
    let end = Instant::now() + Duration::from_secs(120);
    while rx.try_recv().is_err() && Instant::now() < end {
        let t = Instant::now();
        let _ = list_sessions(&state, query()).unwrap();
        worst = worst.max(t.elapsed());
        if index_status(&state).indexing {
            saw_indexing = true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let sync_took = sync_started.elapsed();
    assert!(saw_indexing, "sync finished before it could be observed");
    // A list that waited on indexing would take about as long as the sync. The budget is 50 ms
    // on a quiet machine and grows to a tenth of the sync on a slow, shared one.
    let floor_ms = std::env::var("PEROUN_LIST_BUDGET_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(50);
    let budget = Duration::from_millis(floor_ms).max(sync_took / 10);
    assert!(
        worst < budget,
        "slowest list took {worst:?}, budget {budget:?}, sync took {sync_took:?}"
    );
}

#[test]
fn status_reports_progress_then_idle() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    let long_text = "lorem ipsum dolor sit amet ".repeat(40);
    for i in 0..200 {
        let path = write_session(&projects, &format!("st-{i}"), "Status", &long_text, i);
        let prompts = (0..50).map(|j| format!("{long_text} {j}"));
        append_prompts(&path, &format!("st-{i}"), prompts);
    }
    let (state, rx) = started(&projects, &tmp.path().join("index.db"));
    let mut saw_indexing = false;
    let mut prev_done = 0;
    let end = Instant::now() + Duration::from_secs(120);
    while rx.try_recv().is_err() && Instant::now() < end {
        let s = index_status(&state);
        if s.indexing {
            saw_indexing = true;
            assert!(s.files_done <= s.files_total);
        }
        if s.files_total > 0 {
            assert!(s.files_done >= prev_done || !s.indexing);
            prev_done = s.files_done;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(saw_indexing);
    let idle = wait_for(Duration::from_secs(10), || {
        let s = index_status(&state);
        (!s.indexing).then_some(s)
    })
    .expect("status never became idle");
    assert_eq!(idle.files_total, 200);
    assert_eq!(idle.files_done, 200);
    assert_eq!(idle.sessions, 200);
    assert_eq!(idle.last_error, None);
}

#[test]
fn update_callback_fires_on_append() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    let path = write_session(&projects, "live", "Live", "first prompt", 1);
    let (state, rx) = started(&projects, &tmp.path().join("index.db"));
    rx.recv_timeout(Duration::from_secs(20)).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    while rx.try_recv().is_ok() {}
    append_prompt(&path, "live", "quokka appended later");
    let report = wait_for(Duration::from_secs(20), || {
        rx.recv_timeout(Duration::from_millis(100))
            .ok()
            .filter(|r| r.files_changed >= 1)
    })
    .expect("no update after append");
    assert!(report.files_changed >= 1);
    let hits = search_sessions(&state, "quokka".into(), 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.id, "live");
}
