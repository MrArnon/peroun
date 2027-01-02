use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use peroun_lib::agent::host::TurnChange;
use peroun_lib::interrupted::InterruptedState;
use serde_json::Value;

const T0: u64 = 1_800_000_000_000;
const HOUR: u64 = 3_600_000;
const FOLDER: &str = "/fake/work";

struct Rig {
    dir: tempfile::TempDir,
    clock: Arc<AtomicU64>,
    writes: Arc<AtomicUsize>,
    fail: Arc<AtomicBool>,
}

impl Rig {
    fn new() -> Rig {
        Rig {
            dir: tempfile::tempdir().expect("temp data folder"),
            clock: Arc::new(AtomicU64::new(T0)),
            writes: Arc::new(AtomicUsize::new(0)),
            fail: Arc::new(AtomicBool::new(false)),
        }
    }

    fn file(&self) -> PathBuf {
        self.dir.path().join("interrupted.json")
    }

    fn state(&self) -> InterruptedState {
        let clock = Arc::clone(&self.clock);
        let writes = Arc::clone(&self.writes);
        let fail = Arc::clone(&self.fail);
        InterruptedState::load_with(
            self.dir.path(),
            Box::new(move || clock.load(Ordering::SeqCst)),
            Box::new(move |path: &Path, bytes: &[u8]| {
                writes.fetch_add(1, Ordering::SeqCst);
                if fail.load(Ordering::SeqCst) {
                    return Err(io::Error::other("fake write failure"));
                }
                fs::write(path, bytes)
            }),
        )
    }

    fn at(&self, ms: u64) {
        self.clock.store(ms, Ordering::SeqCst);
    }

    fn writes(&self) -> usize {
        self.writes.load(Ordering::SeqCst)
    }
}

fn turn(agent: Option<&str>, sid: Option<&str>, folder: &str, from: &str, to: &str) -> TurnChange {
    TurnChange {
        key: "s-1".into(),
        agent_id: agent.map(str::to_string),
        agent_session_id: sid.map(str::to_string),
        cwd: folder.into(),
        profile_id: Some("fake-conn".to_string()),
        from: from.into(),
        to: to.into(),
    }
}

fn run(state: &InterruptedState, sid: &str) {
    state.on_turn(&turn(
        Some("fake-agent"),
        Some(sid),
        FOLDER,
        "ready",
        "running",
    ));
}

fn end(state: &InterruptedState, sid: &str, to: &str) {
    state.on_turn(&turn(Some("fake-agent"), Some(sid), FOLDER, "running", to));
}

fn listed(state: &InterruptedState) -> Vec<Value> {
    match serde_json::to_value(state.list()).expect("records serialize") {
        Value::Array(items) => items,
        other => panic!("list is not an array: {other}"),
    }
}

fn ids(records: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = records
        .iter()
        .map(|r| r["agentSessionId"].as_str().unwrap_or_default().to_string())
        .collect();
    out.sort();
    out
}

// Whatever the file's outer shape, its records are the objects naming a session.
fn collect(value: &Value, out: &mut Vec<Value>) {
    match value {
        Value::Object(map) if map.contains_key("agentSessionId") => out.push(value.clone()),
        Value::Object(map) => map.values().for_each(|v| collect(v, out)),
        Value::Array(items) => items.iter().for_each(|v| collect(v, out)),
        _ => {}
    }
}

fn on_disk(rig: &Rig) -> Vec<Value> {
    let text = fs::read_to_string(rig.file()).expect("interrupted.json");
    let value: Value = serde_json::from_str(&text).expect("the file is JSON");
    let mut out = Vec::new();
    collect(&value, &mut out);
    out
}

fn keys(record: &Value) -> Vec<String> {
    let mut out: Vec<String> = record
        .as_object()
        .expect("a record is an object")
        .keys()
        .cloned()
        .collect();
    out.sort();
    out
}

const SIX: [&str; 6] = [
    "agentId",
    "agentSessionId",
    "folder",
    "profileId",
    "quit",
    "startedAt",
];

#[test]
fn a_running_turn_is_recorded_without_text() {
    let rig = Rig::new();
    let state = rig.state();
    run(&state, "fake-sid-1");

    let records = listed(&state);
    assert_eq!(records.len(), 1, "{records:?}");
    let record = &records[0];
    assert_eq!(keys(record), SIX);
    assert_eq!(record["agentId"], "fake-agent");
    assert_eq!(record["agentSessionId"], "fake-sid-1");
    assert_eq!(record["folder"], FOLDER);
    assert_eq!(record["profileId"], "fake-conn");
    assert_eq!(record["startedAt"].as_u64(), Some(T0));
    assert_eq!(record["quit"], false);

    let disk = on_disk(&rig);
    assert_eq!(disk.len(), 1, "{disk:?}");
    assert_eq!(keys(&disk[0]), SIX);
    assert_eq!(disk[0]["agentSessionId"], "fake-sid-1");
    assert_eq!(disk[0]["quit"], false);
}

#[test]
fn a_turn_without_an_agent_session_id_is_not_recorded() {
    let rig = Rig::new();
    let state = rig.state();
    state.on_turn(&turn(Some("fake-agent"), None, FOLDER, "ready", "running"));
    assert!(listed(&state).is_empty());
    assert_eq!(rig.writes(), 0, "nothing to write");
    assert!(!rig.file().exists());
}

#[test]
fn a_default_agent_turn_is_recorded_as_claude_code() {
    let rig = Rig::new();
    let state = rig.state();
    state.on_turn(&turn(None, Some("fake-sid-1"), FOLDER, "ready", "running"));
    let records = listed(&state);
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0]["agentId"], "claude-code");
    assert_eq!(on_disk(&rig)[0]["agentId"], "claude-code");

    state.dismiss("claude-code", FOLDER, "fake-sid-1");
    assert!(listed(&state).is_empty(), "dismiss uses the same agent id");
}

#[test]
fn the_end_of_a_turn_removes_it() {
    let rig = Rig::new();
    let state = rig.state();
    run(&state, "fake-sid-1");
    run(&state, "fake-sid-2");
    assert_eq!(ids(&listed(&state)), ["fake-sid-1", "fake-sid-2"]);

    end(&state, "fake-sid-1", "ready");
    assert_eq!(ids(&listed(&state)), ["fake-sid-2"]);
    assert_eq!(ids(&on_disk(&rig)), ["fake-sid-2"]);

    end(&state, "fake-sid-2", "closed");
    assert!(listed(&state).is_empty());
    assert!(!rig.file().exists() || on_disk(&rig).is_empty());
}

#[test]
fn waiting_keeps_the_record() {
    let rig = Rig::new();
    let state = rig.state();
    run(&state, "fake-sid-1");
    end(&state, "fake-sid-1", "waiting");
    assert_eq!(ids(&listed(&state)), ["fake-sid-1"]);
    assert_eq!(ids(&on_disk(&rig)), ["fake-sid-1"]);

    rig.at(T0 + 60_000);
    state.on_turn(&turn(
        Some("fake-agent"),
        Some("fake-sid-1"),
        FOLDER,
        "waiting",
        "running",
    ));
    assert_eq!(listed(&state).len(), 1, "an answer keeps one record");
}

#[test]
fn quit_marks_every_record() {
    let rig = Rig::new();
    let state = rig.state();
    run(&state, "fake-sid-1");
    run(&state, "fake-sid-2");
    let before = rig.writes();

    state.mark_quit();
    assert_eq!(rig.writes(), before + 1, "mark_quit writes once");
    let records = listed(&state);
    assert_eq!(records.len(), 2);
    assert!(records.iter().all(|r| r["quit"] == true), "{records:?}");
    let disk = on_disk(&rig);
    assert_eq!(disk.len(), 2);
    assert!(disk.iter().all(|r| r["quit"] == true), "{disk:?}");

    run(&state, "fake-sid-3");
    end(&state, "fake-sid-1", "ready");
    assert_eq!(
        rig.writes(),
        before + 1,
        "the store is frozen after mark_quit"
    );
    assert_eq!(ids(&listed(&state)), ["fake-sid-1", "fake-sid-2"]);
    assert_eq!(ids(&on_disk(&rig)), ["fake-sid-1", "fake-sid-2"]);
}

#[test]
fn a_close_after_quit_keeps_the_record() {
    let rig = Rig::new();
    let state = rig.state();
    run(&state, "fake-sid-1");
    state.mark_quit();
    end(&state, "fake-sid-1", "closed");
    let records = listed(&state);
    assert_eq!(ids(&records), ["fake-sid-1"]);
    assert_eq!(records[0]["quit"], true);
    let disk = on_disk(&rig);
    assert_eq!(ids(&disk), ["fake-sid-1"]);
    assert_eq!(disk[0]["quit"], true);
}

#[test]
fn old_records_are_dropped() {
    let rig = Rig::new();
    let first = rig.state();
    run(&first, "fake-sid-old");
    rig.at(T0 + 2 * HOUR);
    run(&first, "fake-sid-new");
    drop(first);

    rig.at(T0 + 25 * HOUR);
    let later = rig.state();
    assert_eq!(
        ids(&listed(&later)),
        ["fake-sid-new"],
        "25 h old is dropped, 23 h old is kept"
    );
}

#[test]
fn a_bad_file_is_set_aside() {
    let rig = Rig::new();
    fs::write(rig.file(), b"{ not json, fake").expect("bad file");
    let state = rig.state();
    assert!(listed(&state).is_empty());
    let bad = rig.dir.path().join("interrupted.json.bad");
    assert_eq!(
        fs::read(&bad).expect("the set-aside file"),
        b"{ not json, fake"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&bad).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{mode:o}");
    }

    run(&state, "fake-sid-1");
    assert_eq!(
        ids(&listed(&state)),
        ["fake-sid-1"],
        "the store works after it"
    );
}

#[test]
fn a_failed_write_keeps_the_old_file() {
    let rig = Rig::new();
    let state = rig.state();
    run(&state, "fake-sid-1");
    let kept = fs::read(rig.file()).expect("first write");

    rig.fail.store(true, Ordering::SeqCst);
    let before = rig.writes();
    run(&state, "fake-sid-2");
    assert!(rig.writes() > before, "the writer was asked");
    assert_eq!(
        fs::read(rig.file()).expect("file"),
        kept,
        "the file on disk is unchanged"
    );

    end(&state, "fake-sid-1", "ready");
    assert_eq!(fs::read(rig.file()).expect("file"), kept);
}

#[cfg(unix)]
#[test]
fn the_file_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("temp data folder");
    let state = InterruptedState::load(dir.path(), Box::new(|| T0));
    run(&state, "fake-sid-1");
    let file = dir.path().join("interrupted.json");
    let mode = fs::metadata(&file).expect("written").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "{mode:o}");
    let text = fs::read_to_string(&file).expect("read");
    assert!(text.contains("fake-sid-1"));
    let strays: Vec<_> = fs::read_dir(dir.path())
        .expect("list")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n != "interrupted.json")
        .collect();
    assert!(strays.is_empty(), "no temporary file is left: {strays:?}");
}

#[test]
fn dismiss_removes_one() {
    let rig = Rig::new();
    let state = rig.state();
    run(&state, "fake-sid-1");
    run(&state, "fake-sid-2");
    state.on_turn(&turn(
        Some("fake-agent"),
        Some("fake-sid-1"),
        "/fake/other",
        "ready",
        "running",
    ));
    assert_eq!(listed(&state).len(), 3);

    state.dismiss("fake-agent", FOLDER, "fake-sid-1");
    let records = listed(&state);
    assert_eq!(records.len(), 2, "{records:?}");
    assert!(
        records
            .iter()
            .any(|r| r["agentSessionId"] == "fake-sid-1" && r["folder"] == "/fake/other")
    );
    assert!(records.iter().any(|r| r["agentSessionId"] == "fake-sid-2"));
    assert_eq!(on_disk(&rig).len(), 2);

    state.dismiss("another-agent", FOLDER, "fake-sid-2");
    assert_eq!(
        listed(&state).len(),
        2,
        "another agent's id matches nothing"
    );
}
