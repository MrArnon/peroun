use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use peroun_index::{Indexer, ListQuery, PARSER_VERSION, Store, SyncReport};
use serde_json::json;

fn user(text: &str, ts: &str) -> String {
    json!({"type":"user","sessionId":"x","timestamp":ts,"cwd":"/work/app","gitBranch":"main",
        "message":{"role":"user","content":text}})
    .to_string()
}

fn assistant(text: &str, ts: &str) -> String {
    json!({"type":"assistant","sessionId":"x","timestamp":ts,"cwd":"/work/app","gitBranch":"main",
        "message":{"model":"model-a","usage":{"input_tokens":10,"output_tokens":5},
        "content":[{"type":"text","text":text}]}})
    .to_string()
}

fn title(t: &str) -> String {
    json!({"type":"ai-title","sessionId":"x","aiTitle":t}).to_string()
}

fn body(lines: &[String]) -> String {
    let mut s = lines.join("\n");
    s.push('\n');
    s
}

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn append(path: &Path, content: &str) {
    let mut f = fs::OpenOptions::new().append(true).open(path).unwrap();
    f.write_all(content.as_bytes()).unwrap();
}

struct Fixture {
    _dir: tempfile::TempDir,
    projects: PathBuf,
    alpha: PathBuf,
    beta: PathBuf,
    sub: PathBuf,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let projects = dir.path().join("projects");
    let alpha = projects.join("proj-a").join("alpha.jsonl");
    let beta = projects.join("proj-b").join("beta.jsonl");
    let sub = projects
        .join("proj-a")
        .join("alpha")
        .join("subagents")
        .join("agent-1.jsonl");
    write(
        &alpha,
        &body(&[
            user("first question", "2026-01-01T10:00:00Z"),
            assistant("first answer", "2026-01-01T10:00:05Z"),
            title("Alpha title"),
        ]),
    );
    write(
        &beta,
        &body(&[
            user("beta question", "2026-01-02T10:00:00Z"),
            assistant("beta answer", "2026-01-02T10:00:05Z"),
            title("Beta title"),
        ]),
    );
    write(
        &sub,
        &body(&[
            user("sub task", "2026-01-01T10:00:10Z"),
            assistant("sub done", "2026-01-01T10:00:15Z"),
        ]),
    );
    Fixture {
        _dir: dir,
        projects,
        alpha,
        beta,
        sub,
    }
}

fn size(p: &Path) -> u64 {
    fs::metadata(p).unwrap().len()
}

fn query() -> ListQuery {
    ListQuery {
        repo: None,
        limit: 100,
        offset: 0,
        agent: None,
    }
}

fn indexer(f: &Fixture) -> Indexer {
    Indexer::new(Store::open_in_memory().unwrap(), f.projects.clone())
}

#[test]
fn indexes_sessions_and_subagents() {
    let f = fixture();
    let mut ix = indexer(&f);
    let report = ix.sync_all().unwrap();
    let total = size(&f.alpha) + size(&f.beta) + size(&f.sub);
    assert_eq!(
        report,
        SyncReport {
            files_seen: 3,
            files_changed: 3,
            files_removed: 0,
            bytes_read: total,
            malformed_lines: 0,
        }
    );
    let rows = ix.store().list(&query()).unwrap();
    assert_eq!(rows.len(), 2);
    let alpha = rows.iter().find(|r| r.id == "alpha").unwrap();
    assert_eq!(alpha.title, "Alpha title");
    assert_eq!(alpha.user_messages, 1);
    assert_eq!(alpha.child_count, 1);
    let beta = rows.iter().find(|r| r.id == "beta").unwrap();
    assert_eq!(beta.title, "Beta title");
    assert_eq!(beta.child_count, 0);
    let children = ix.store().children("alpha").unwrap();
    assert_eq!(children.len(), 1);
    assert_eq!(children[0].id, "alpha/subagents/agent-1");
    assert_eq!(children[0].parent_id.as_deref(), Some("alpha"));
    assert!(ix.store().get("alpha/subagents/agent-1").unwrap().is_some());
}

#[test]
fn second_sync_reads_nothing() {
    let f = fixture();
    let mut ix = indexer(&f);
    ix.sync_all().unwrap();
    let report = ix.sync_all().unwrap();
    assert_eq!(
        report,
        SyncReport {
            files_seen: 3,
            files_changed: 0,
            files_removed: 0,
            bytes_read: 0,
            malformed_lines: 0,
        }
    );
}

#[test]
fn append_updates_only_that_file() {
    let f = fixture();
    let mut ix = indexer(&f);
    ix.sync_all().unwrap();
    let extra = body(&[
        user("second question", "2026-01-01T11:00:00Z"),
        assistant("second answer", "2026-01-01T11:00:05Z"),
    ]);
    append(&f.alpha, &extra);
    let report = ix.sync_all().unwrap();
    assert_eq!(report.files_seen, 3);
    assert_eq!(report.files_changed, 1);
    assert_eq!(report.files_removed, 0);
    assert_eq!(report.bytes_read, extra.len() as u64);
    assert_eq!(report.malformed_lines, 0);
    let rows = ix.store().list(&query()).unwrap();
    let alpha = rows.iter().find(|r| r.id == "alpha").unwrap();
    assert_eq!(alpha.user_messages, 2);
    assert_eq!(alpha.title, "Alpha title");
    let beta = rows.iter().find(|r| r.id == "beta").unwrap();
    assert_eq!(beta.user_messages, 1);
    let state = ix.store().file_state(&f.alpha).unwrap().unwrap();
    assert_eq!(state.offset, size(&f.alpha));
}

#[test]
fn deleted_file_removed() {
    let f = fixture();
    let mut ix = indexer(&f);
    ix.sync_all().unwrap();
    fs::remove_file(&f.beta).unwrap();
    let report = ix.sync_all().unwrap();
    assert_eq!(
        report,
        SyncReport {
            files_seen: 2,
            files_changed: 0,
            files_removed: 1,
            bytes_read: 0,
            malformed_lines: 0,
        }
    );
    assert!(ix.store().get("beta").unwrap().is_none());
    assert!(ix.store().file_state(&f.beta).unwrap().is_none());
    assert_eq!(ix.store().list(&query()).unwrap().len(), 1);
    assert!(ix.store().get("alpha").unwrap().is_some());
}

#[test]
fn truncated_file_rebuilt() {
    let f = fixture();
    let mut ix = indexer(&f);
    ix.sync_all().unwrap();
    let replacement = body(&[title("Rewritten")]);
    assert!((replacement.len() as u64) < size(&f.alpha));
    write(&f.alpha, &replacement);
    let report = ix.sync_all().unwrap();
    assert_eq!(report.files_changed, 1);
    assert_eq!(report.files_removed, 0);
    assert_eq!(report.bytes_read, replacement.len() as u64);
    let rows = ix.store().list(&query()).unwrap();
    let alpha = rows.iter().find(|r| r.id == "alpha").unwrap();
    assert_eq!(alpha.title, "Rewritten");
    assert_eq!(alpha.user_messages, 0);
}

#[test]
fn parser_version_bump_rebuilds() {
    let f = fixture();
    let db = f.projects.parent().unwrap().join("index.db");
    let total = size(&f.alpha) + size(&f.beta) + size(&f.sub);
    {
        let mut ix = Indexer::new(Store::open(&db).unwrap(), f.projects.clone());
        ix.sync_all().unwrap();
    }
    {
        let store = Store::open(&db).unwrap();
        store.set_parser_version(PARSER_VERSION + 1).unwrap();
    }
    let mut ix = Indexer::new(Store::open(&db).unwrap(), f.projects.clone());
    let report = ix.sync_all().unwrap();
    assert_eq!(report.files_seen, 3);
    assert_eq!(report.files_changed, 3);
    assert_eq!(report.bytes_read, total);
    let rows = ix.store().list(&query()).unwrap();
    assert_eq!(rows.len(), 2);
    let again = ix.sync_all().unwrap();
    assert_eq!(again.bytes_read, 0);
    assert_eq!(again.files_changed, 0);
}

#[test]
fn malformed_lines_dont_stop_file() {
    let f = fixture();
    let bad = f.projects.join("proj-a").join("gamma.jsonl");
    let content = body(&[
        user("one", "2026-01-03T10:00:00Z"),
        "{this is not json".to_string(),
        user("two", "2026-01-03T10:01:00Z"),
        "also garbage".to_string(),
        title("Gamma title"),
    ]);
    write(&bad, &content);
    let mut ix = indexer(&f);
    let report = ix.sync_all().unwrap();
    assert_eq!(report.files_seen, 4);
    assert_eq!(report.files_changed, 4);
    assert_eq!(report.malformed_lines, 2);
    let rows = ix.store().list(&query()).unwrap();
    let gamma = rows.iter().find(|r| r.id == "gamma").unwrap();
    assert_eq!(gamma.user_messages, 2);
    assert_eq!(gamma.title, "Gamma title");
}

#[test]
fn sync_paths_ignores_unknown() {
    let f = fixture();
    let mut ix = indexer(&f);
    let outside = f.projects.parent().unwrap().join("elsewhere.jsonl");
    write(&outside, &body(&[user("stray", "2026-01-04T10:00:00Z")]));
    let notes = f.projects.join("proj-a").join("notes.txt");
    write(&notes, "not a session\n");
    let report = ix
        .sync_paths(&[outside, notes, f.projects.join("missing.jsonl")])
        .unwrap();
    assert_eq!(report, SyncReport::default());
    assert!(ix.store().list(&query()).unwrap().is_empty());

    let report = ix.sync_paths(std::slice::from_ref(&f.beta)).unwrap();
    assert_eq!(
        report,
        SyncReport {
            files_seen: 1,
            files_changed: 1,
            files_removed: 0,
            bytes_read: size(&f.beta),
            malformed_lines: 0,
        }
    );
    let rows = ix.store().list(&query()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "beta");

    fs::remove_file(&f.beta).unwrap();
    let report = ix.sync_paths(std::slice::from_ref(&f.beta)).unwrap();
    assert_eq!(report.files_removed, 1);
    assert_eq!(report.files_changed, 0);
    assert!(ix.store().get("beta").unwrap().is_none());
}

#[test]
#[ignore]
fn perf_sync_300mb() {
    let dir = tempfile::tempdir().unwrap();
    let projects = dir.path().join("projects");
    let per_file: usize = 2 * 1024 * 1024;
    let filler = "x".repeat(1500);
    for i in 0..150 {
        let path = projects
            .join(format!("proj-{}", i % 10))
            .join(format!("s{i}.jsonl"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut out = std::io::BufWriter::new(fs::File::create(&path).unwrap());
        let mut written = 0usize;
        let mut n = 0;
        while written < per_file {
            let line = if n % 2 == 0 {
                user(&format!("question {n} {filler}"), "2026-01-01T10:00:00Z")
            } else {
                assistant(&format!("answer {n} {filler}"), "2026-01-01T10:00:01Z")
            };
            out.write_all(line.as_bytes()).unwrap();
            out.write_all(b"\n").unwrap();
            written += line.len() + 1;
            n += 1;
        }
        out.flush().unwrap();
    }
    let mut ix = Indexer::new(Store::open_in_memory().unwrap(), projects);
    let start = Instant::now();
    let report = ix.sync_all().unwrap();
    let first = start.elapsed();
    assert_eq!(report.files_seen, 150);
    assert!(report.bytes_read >= 300 * 1024 * 1024);
    assert!(first.as_secs_f64() < 20.0, "first sync took {first:?}");
    let start = Instant::now();
    let again = ix.sync_all().unwrap();
    let second = start.elapsed();
    assert_eq!(again.bytes_read, 0);
    assert!(second.as_millis() < 300, "re-sync took {second:?}");
}
