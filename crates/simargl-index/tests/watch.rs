use simargl_index::spawn_watcher;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread::sleep;
use std::time::{Duration, Instant};

const DEBOUNCE: Duration = Duration::from_millis(200);
const SETTLE: Duration = Duration::from_millis(300);

fn canon(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| {
        let parent = p.parent().unwrap().canonicalize().unwrap();
        parent.join(p.file_name().unwrap())
    })
}

fn collect_until(
    rx: &Receiver<Vec<PathBuf>>,
    within: Duration,
    mut done: impl FnMut(&[PathBuf]) -> bool,
) -> Vec<Vec<PathBuf>> {
    let deadline = Instant::now() + within;
    let mut batches = Vec::new();
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        match rx.recv_timeout(deadline - now) {
            Ok(batch) => {
                let batch: Vec<PathBuf> = batch.iter().map(|p| canon(p)).collect();
                batches.push(batch);
                let all: Vec<PathBuf> = batches.iter().flatten().cloned().collect();
                if done(&all) {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    batches
}

#[test]
fn append_reported_within_2s() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    let proj = projects.join("proj");
    fs::create_dir_all(&proj).unwrap();
    let file = proj.join("session.jsonl");
    fs::write(&file, "{\"a\":1}\n").unwrap();
    let (tx, rx) = mpsc::channel();
    let _handle = spawn_watcher(projects.clone(), DEBOUNCE, move |paths| {
        let _ = tx.send(paths);
    })
    .unwrap();
    sleep(SETTLE);
    let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(f, "{{\"a\":2}}").unwrap();
    f.sync_all().unwrap();
    drop(f);
    let want = canon(&file);
    let batches = collect_until(&rx, Duration::from_secs(2), |all| all.contains(&want));
    let all: Vec<PathBuf> = batches.into_iter().flatten().collect();
    assert!(all.contains(&want), "append not reported: {all:?}");
    for p in &all {
        assert!(p.is_absolute(), "path not absolute: {p:?}");
    }
}

#[test]
fn new_nested_subagent_file_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    fs::create_dir_all(projects.join("proj")).unwrap();
    let (tx, rx) = mpsc::channel();
    let _handle = spawn_watcher(projects.clone(), DEBOUNCE, move |paths| {
        let _ = tx.send(paths);
    })
    .unwrap();
    sleep(SETTLE);
    let nested = projects.join("proj").join("session-1").join("subagents");
    fs::create_dir_all(&nested).unwrap();
    sleep(SETTLE);
    let file = nested.join("agent-1.jsonl");
    fs::write(&file, "{\"a\":1}\n").unwrap();
    let want = canon(&file);
    let batches = collect_until(&rx, Duration::from_secs(3), |all| all.contains(&want));
    let all: Vec<PathBuf> = batches.into_iter().flatten().collect();
    assert!(all.contains(&want), "nested file not reported: {all:?}");
}

#[test]
fn non_jsonl_not_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    let proj = projects.join("proj");
    fs::create_dir_all(&proj).unwrap();
    let (tx, rx) = mpsc::channel();
    let _handle = spawn_watcher(projects.clone(), DEBOUNCE, move |paths| {
        let _ = tx.send(paths);
    })
    .unwrap();
    sleep(SETTLE);
    fs::write(proj.join("notes.txt"), "x").unwrap();
    fs::write(proj.join("data.json"), "{}").unwrap();
    fs::write(proj.join("session.jsonl.bak"), "x").unwrap();
    sleep(SETTLE);
    let sentinel = proj.join("sentinel.jsonl");
    fs::write(&sentinel, "{}\n").unwrap();
    let want = canon(&sentinel);
    let batches = collect_until(&rx, Duration::from_secs(2), |all| all.contains(&want));
    let all: Vec<PathBuf> = batches.into_iter().flatten().collect();
    assert!(all.contains(&want), "sentinel not reported: {all:?}");
    for p in &all {
        assert_eq!(
            p.extension().and_then(|e| e.to_str()),
            Some("jsonl"),
            "non-jsonl path reported: {p:?}"
        );
    }
}

#[test]
fn drop_stops_callbacks() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    let proj = projects.join("proj");
    fs::create_dir_all(&proj).unwrap();
    let file = proj.join("session.jsonl");
    fs::write(&file, "{}\n").unwrap();
    let (tx, rx) = mpsc::channel();
    let handle = spawn_watcher(projects.clone(), DEBOUNCE, move |paths| {
        let _ = tx.send(paths);
    })
    .unwrap();
    sleep(SETTLE);
    fs::write(&file, "{\"a\":1}\n").unwrap();
    let want = canon(&file);
    let batches = collect_until(&rx, Duration::from_secs(2), |all| all.contains(&want));
    assert!(
        batches.iter().flatten().any(|p| *p == want),
        "watcher never reported before drop"
    );
    drop(handle);
    sleep(Duration::from_millis(500));
    while rx.try_recv().is_ok() {}
    fs::write(&file, "{\"a\":2}\n").unwrap();
    fs::write(proj.join("other.jsonl"), "{}\n").unwrap();
    assert!(
        rx.recv_timeout(Duration::from_millis(1200)).is_err(),
        "callback fired after drop"
    );
}
