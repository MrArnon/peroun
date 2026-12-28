use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::ResolvedPaths;
use peroun_lib::viewer::access::{Granted, ViewerState};
use peroun_lib::viewer::isolated::{ReaderPool, ReaderSpec, open_isolated};
use peroun_lib::viewer::limits::{READER_EVICTED, READER_FAILED, READER_MISSING};
use peroun_lib::viewer::tables::{CellRef, TableOps, TableState};
use peroun_reader_protocol::Op;
use peroun_reader_protocol::limits::{READER_WINDOWS_ENV, READERS_MAX};
use peroun_tables::{IsolatedFormat, Row, TableFilter};
use serde_json::{Value, json};

const TEST: &str = r#"{"test": true}"#;
const WAIT: Duration = Duration::from_secs(30);

type Now = Arc<dyn Fn() -> Instant + Send + Sync>;

fn real_clock() -> Now {
    Arc::new(Instant::now)
}

struct Clock(Arc<Mutex<Instant>>);

impl Clock {
    fn new() -> Clock {
        Clock(Arc::new(Mutex::new(Instant::now())))
    }

    fn now(&self) -> Now {
        let at = Arc::clone(&self.0);
        Arc::new(move || *at.lock().unwrap())
    }

    fn advance(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }
}

fn reader() -> PathBuf {
    match std::env::var_os("PEROUN_READER") {
        Some(path) => PathBuf::from(path),
        None => panic!("PEROUN_READER is unset: run these tests through `cargo xtask check`"),
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers-4b/tables")
        .join(name)
}

fn row(values: &[&str]) -> Row {
    values
        .iter()
        .map(|v| (!v.is_empty()).then(|| (*v).to_string()))
        .collect()
}

fn wait_for(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let started = Instant::now();
    loop {
        if done() {
            return true;
        }
        if started.elapsed() > limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn failed<T>(answer: Result<T, String>) -> String {
    match answer {
        Ok(_) => panic!("expected an error"),
        Err(error) => error,
    }
}

// A copy of the reader under a name of its own, so a test sees only its own processes.
struct Lab {
    _tmp: tempfile::TempDir,
    files: PathBuf,
    program: PathBuf,
    name: String,
}

impl Lab {
    fn new(tag: &str) -> Lab {
        let tmp = tempfile::tempdir().unwrap();
        let dir = fs::canonicalize(tmp.path()).unwrap();
        let name = format!("peroun-reader-{tag}{}", std::env::consts::EXE_SUFFIX);
        let program = dir.join(&name);
        fs::copy(reader(), &program).unwrap();
        let files = dir.join("files");
        fs::create_dir(&files).unwrap();
        Lab {
            _tmp: tmp,
            files,
            program,
            name,
        }
    }

    fn spec(&self, limits: Option<&str>) -> ReaderSpec {
        ReaderSpec {
            program: Some(self.program.clone()),
            limits_env: limits.map(str::to_string),
        }
    }

    fn pool(&self, limits: Option<&str>) -> ReaderPool {
        ReaderPool::new(self.spec(limits), real_clock())
    }

    fn file(&self, fixture_name: &str, name: &str) -> PathBuf {
        let path = self.files.join(name);
        fs::copy(fixture(fixture_name), &path).unwrap();
        path
    }

    #[cfg(unix)]
    fn running(&self) -> Vec<u32> {
        let out = Command::new("ps")
            .args(["-A", "-o", "pid=,stat=,args="])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let pid = parts.next()?.parse().ok()?;
                let stat = parts.next()?;
                let program = parts.next()?;
                (!stat.starts_with('Z') && Path::new(program) == self.program).then_some(pid)
            })
            .collect()
    }

    #[cfg(windows)]
    fn running(&self) -> Vec<u32> {
        let filter = format!("IMAGENAME eq {}", self.name);
        let out = Command::new("tasklist")
            .args(["/FI", &filter, "/FO", "CSV", "/NH"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|line| {
                let mut fields = line.split("\",\"");
                let image = fields.next()?.trim_start_matches('"');
                let pid = fields.next()?.parse().ok()?;
                image.eq_ignore_ascii_case(&self.name).then_some(pid)
            })
            .collect()
    }

    fn wait_running(&self, count: usize) -> Vec<u32> {
        let mut pids = Vec::new();
        let settled = wait_for(Duration::from_secs(10), || {
            pids = self.running();
            pids.len() == count
        });
        assert!(
            settled,
            "{count} readers of {} expected: {pids:?}",
            self.name
        );
        pids
    }
}

fn kill(pid: u32) {
    #[cfg(unix)]
    let status = Command::new("kill").args(["-9", &pid.to_string()]).status();
    #[cfg(windows)]
    let status = Command::new("taskkill")
        .args(["/F", "/PID", &pid.to_string()])
        .status();
    assert!(status.unwrap().success(), "could not end {pid}");
}

#[cfg(unix)]
fn signal(pid: u32, which: &str) {
    let status = Command::new("kill")
        .args([which, &pid.to_string()])
        .status();
    assert!(status.unwrap().success(), "could not send {which} to {pid}");
}

fn grant(path: &Path, root: &Path) -> Granted {
    let state = ViewerState::default();
    let known = [root.to_path_buf()];
    let (_id, granted) = state
        .admit(path.to_str().unwrap(), &ResolvedPaths::new(8), &known)
        .unwrap();
    granted
}

fn open_table(
    tables: &TableState,
    pool: &ReaderPool,
    path: &Path,
    root: &Path,
    format: IsolatedFormat,
) -> (String, Value) {
    let info = open_isolated(tables, pool, &grant(path, root), format)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let info = serde_json::to_value(info).unwrap();
    let id = info["tableId"].as_str().expect("a table id").to_string();
    (id, info)
}

fn page(tables: &TableState, id: &str, offset: u64, limit: u32) -> Value {
    serde_json::to_value(tables.rows_with(id, offset, limit).unwrap()).unwrap()
}

fn cell(row: u64, column: u32) -> CellRef {
    serde_json::from_value(json!({ "row": row, "column": column })).unwrap()
}

fn found(answer: Result<Option<CellRef>, String>) -> Value {
    serde_json::to_value(answer.unwrap()).unwrap()
}

#[test]
fn isolated_tables_page_sort_and_find() {
    let lab = Lab::new("pages");
    let pool = lab.pool(None);
    let tables = TableState::default();
    let path = lab.file("phi.xls", "phi.xls");
    let (id, info) = open_table(&tables, &pool, &path, &lab.files, IsolatedFormat::Xls);
    assert_eq!(info["format"], "xls");
    assert_eq!(info["isolated"], true);
    assert_eq!(info["sheets"], json!(["alpha", "beta"]));
    assert_eq!(info["header"], true);
    assert_eq!(info["rows"], 3);
    assert_eq!(pool.live(), 1);

    let first = page(&tables, &id, 0, 10);
    assert_eq!(
        first["rows"],
        json!([
            ["fake-one", "12.5", "2026-01-02", "TRUE"],
            ["fake-two", "-3", "2026-02-03", "FALSE"],
            ["fake-three", "1000000", "2026-03-04", "TRUE"]
        ])
    );
    assert_eq!(first["numbers"], json!([0, 1, 2]));

    let sorted = serde_json::to_value(tables.sort_with(&id, Some(1), true).unwrap()).unwrap();
    assert_eq!(sorted["sort"], json!({ "column": 1, "descending": true }));
    assert_eq!(sorted["isolated"], true);
    let shown = page(&tables, &id, 0, 10);
    let names: Vec<&str> = shown["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r[0].as_str().unwrap())
        .collect();
    assert_eq!(names, ["fake-three", "fake-one", "fake-two"]);
    assert_eq!(
        shown["numbers"],
        json!([2, 0, 1]),
        "the file's rows after the sort"
    );
    assert_eq!(page(&tables, &id, 1, 2)["numbers"], json!([0, 1]));

    let two = json!({ "row": 2, "column": 0 });
    assert_eq!(found(tables.find_with(&id, "FAKE-TWO", None, false)), two);
    assert_eq!(found(tables.find_with(&id, "fake", None, true)), two);
    assert_eq!(
        found(tables.find_with(&id, "fake", Some(cell(0, 0)), false)),
        json!({ "row": 1, "column": 0 })
    );
    assert_eq!(
        found(tables.find_with(&id, "no such fake value", None, false)),
        Value::Null
    );

    let beta = serde_json::to_value(tables.select_sheet_with(&id, 1).unwrap()).unwrap();
    assert_eq!(beta["sheet"], 1);
    assert_eq!(beta["rows"], 1);
    assert_eq!(page(&tables, &id, 0, 10)["rows"], json!([["x", "y"]]));
    let plain = serde_json::to_value(tables.set_header_with(&id, false).unwrap()).unwrap();
    assert_eq!(plain["header"], false);
    assert_eq!(plain["rows"], 2);
    let both = page(&tables, &id, 0, 10);
    assert_eq!(both["rows"], json!([["only", "text"], ["x", "y"]]));
    assert_eq!(both["numbers"], json!([0, 1]));

    let wide = lab.file("wide.parquet", "wide.parquet");
    let (columns, info) = open_table(&tables, &pool, &wide, &lab.files, IsolatedFormat::Parquet);
    assert_eq!(info["format"], "parquet");
    assert_eq!(info["isolated"], true);
    assert_eq!(info["rows"], 1600);
    assert_eq!(info["columns"].as_array().unwrap().len(), 40);
    let across = page(&tables, &columns, 398, 4);
    assert_eq!(across["rows"].as_array().unwrap().len(), 4);
    assert_eq!(across["numbers"], json!([398, 399, 400, 401]));
    assert_eq!(pool.live(), 2);

    tables.close_with(&id);
    tables.close_with(&columns);
    assert!(wait_for(WAIT, || pool.live() == 0));
    lab.wait_running(0);
}

#[test]
fn a_crashed_reader_answers_the_fixed_line() {
    let lab = Lab::new("crash");
    let pool = lab.pool(Some(TEST));
    let started = Instant::now();
    assert_eq!(failed(pool.one_shot(Op::TestCrash, WAIT)), READER_FAILED);
    assert!(started.elapsed() < Duration::from_secs(20));
    assert_eq!(pool.live(), 0);
    lab.wait_running(0);

    let path = lab.file("phi.xls", "phi.xls");
    let mut table = pool.open(&path, &lab.files, IsolatedFormat::Xls).unwrap();
    assert_eq!(table.rows(0, 10).unwrap().rows.len(), 3);
    let pids = lab.wait_running(1);
    kill(pids[0]);
    lab.wait_running(0);
    assert_eq!(failed(table.rows(0, 10)), READER_FAILED);
    assert_eq!(pool.live(), 0);
}

#[test]
fn the_app_goes_on_after_a_reader_crash() {
    let lab = Lab::new("goes-on");
    let pool = lab.pool(Some(TEST));
    let tables = TableState::default();
    let xls = lab.file("phi.xls", "phi.xls");
    let (first, _) = open_table(&tables, &pool, &xls, &lab.files, IsolatedFormat::Xls);
    let pids = lab.wait_running(1);
    let xlsb = lab.file("phi.xlsb", "phi.xlsb");
    let (kept, _) = open_table(&tables, &pool, &xlsb, &lab.files, IsolatedFormat::Xlsb);
    lab.wait_running(2);

    kill(pids[0]);
    lab.wait_running(1);
    assert_eq!(failed(tables.rows_with(&first, 0, 10)), READER_FAILED);
    assert_eq!(failed(pool.one_shot(Op::TestCrash, WAIT)), READER_FAILED);

    assert_eq!(
        page(&tables, &kept, 0, 10)["rows"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    let ods = lab.file("phi.ods", "phi.ods");
    let (after, info) = open_table(&tables, &pool, &ods, &lab.files, IsolatedFormat::Ods);
    assert_eq!(info["isolated"], true);
    assert_eq!(
        page(&tables, &after, 0, 10)["rows"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(pool.live(), 2);
}

// A stopped process stands for a reader that hangs, and one resumed after 1 s for a slow one.
#[cfg(unix)]
#[test]
fn slow_readers_are_killed_at_the_limit() {
    let lab = Lab::new("slow");
    let pool = lab.pool(Some(r#"{"test": true, "page": 2}"#));
    let path = lab.file("phi.xls", "phi.xls");
    let mut table = pool.open(&path, &lab.files, IsolatedFormat::Xls).unwrap();
    assert_eq!(table.rows(0, 10).unwrap().rows.len(), 3);
    let pid = lab.wait_running(1)[0];
    signal(pid, "-STOP");
    let started = Instant::now();
    let answer = table.rows(0, 10).map(|p| p.rows.len());
    let took = started.elapsed();
    assert_eq!(answer, Err(READER_FAILED.to_string()));
    assert!(
        took >= Duration::from_millis(1_500),
        "answered before the limit: {took:?}"
    );
    assert!(took < Duration::from_secs(10), "{took:?}");
    lab.wait_running(0);
    assert_eq!(pool.live(), 0);

    let mut table = pool.open(&path, &lab.files, IsolatedFormat::Xls).unwrap();
    assert_eq!(table.rows(0, 10).unwrap().rows.len(), 3);
    let pid = lab.wait_running(1)[0];
    signal(pid, "-STOP");
    let resume = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(1));
        signal(pid, "-CONT");
    });
    let started = Instant::now();
    assert_eq!(table.rows(0, 10).map(|p| p.rows.len()), Ok(3));
    assert!(started.elapsed() >= Duration::from_millis(900));
    resume.join().unwrap();
    assert_eq!(pool.live(), 1);

    let started = Instant::now();
    let hang = pool.one_shot(Op::TestHang, Duration::from_secs(2));
    assert_eq!(failed(hang), READER_FAILED);
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn readers_start_clean() {
    let lab = Lab::new("clean");
    let pool = lab.pool(Some(TEST));
    let echo = pool.one_shot(Op::TestEcho, WAIT).unwrap();
    let mut env: Vec<(String, String)> = serde_json::from_value(echo["env"].clone()).unwrap();
    env.sort();
    let mut expected = vec![("PEROUN_READER_LIMITS".to_string(), TEST.to_string())];
    for name in READER_WINDOWS_ENV {
        if let Ok(value) = std::env::var(name) {
            expected.push((name.to_string(), value));
        }
    }
    expected.sort();
    assert_eq!(env, expected);
    if !cfg!(windows) {
        assert_eq!(env.len(), 1, "{env:?}");
    }

    let args: Vec<String> = serde_json::from_value(echo["args"].clone()).unwrap();
    let only_serve = args == ["--serve"] || (args.len() == 2 && args[1] == "--serve");
    assert!(only_serve, "{args:?}");
    let cwd = PathBuf::from(echo["cwd"].as_str().unwrap());
    assert_eq!(
        fs::canonicalize(&cwd).unwrap(),
        fs::canonicalize(std::env::temp_dir()).unwrap()
    );
    lab.wait_running(0);
}

#[test]
fn pool_holds_at_most_four() {
    assert_eq!(READERS_MAX, 4);
    let lab = Lab::new("four");
    let pool = lab.pool(None);
    let paths: Vec<PathBuf> = (0..5)
        .map(|i| lab.file("phi.xls", &format!("fake-{i}.xls")))
        .collect();
    let mut open: Vec<Box<dyn TableOps>> = paths[..4]
        .iter()
        .map(|p| pool.open(p, &lab.files, IsolatedFormat::Xls).unwrap())
        .collect();
    assert_eq!(pool.live(), 4);
    lab.wait_running(4);
    open[0].rows(0, 1).unwrap();

    open.push(
        pool.open(&paths[4], &lab.files, IsolatedFormat::Xls)
            .unwrap(),
    );
    assert_eq!(pool.live(), 4);
    lab.wait_running(4);
    assert_eq!(failed(open[1].rows(0, 1)), READER_EVICTED);
    for i in [0, 2, 3, 4] {
        assert_eq!(open[i].rows(0, 10).unwrap().rows.len(), 3, "table {i}");
    }
    assert_eq!(pool.live(), 4);
}

#[test]
fn idle_readers_end() {
    let lab = Lab::new("idle");
    let clock = Clock::new();
    let pool = ReaderPool::new(lab.spec(None), clock.now());
    let a_path = lab.file("phi.xls", "a.xls");
    let b_path = lab.file("phi.ods", "b.ods");
    let mut a = pool.open(&a_path, &lab.files, IsolatedFormat::Xls).unwrap();
    let mut b = pool.open(&b_path, &lab.files, IsolatedFormat::Ods).unwrap();
    let before = a.rows(0, 10).unwrap();
    lab.wait_running(2);

    clock.advance(Duration::from_secs(200));
    b.rows(0, 1).unwrap();
    clock.advance(Duration::from_secs(101));
    pool.sweep_idle();
    assert_eq!(pool.live(), 1, "only the reader idle for 301 s ends");
    lab.wait_running(1);

    let again = a.rows(0, 10).unwrap();
    assert_eq!(again.rows, before.rows);
    assert_eq!(again.numbers, before.numbers);
    assert_eq!(pool.live(), 2);
    lab.wait_running(2);

    clock.advance(Duration::from_secs(301));
    pool.sweep_idle();
    assert_eq!(pool.live(), 0);
    lab.wait_running(0);
}

#[test]
fn a_reopened_reader_returns_to_its_place() {
    let lab = Lab::new("place");
    let clock = Clock::new();
    let pool = ReaderPool::new(lab.spec(None), clock.now());
    let path = lab.file("phi.xls", "phi.xls");
    let mut table = pool.open(&path, &lab.files, IsolatedFormat::Xls).unwrap();
    table.select_sheet(1).unwrap();
    table.set_header(false).unwrap();
    table.sort(Some(0), true).unwrap();
    let only = TableFilter {
        any: Some("only".to_string()),
        columns: Vec::new(),
    };
    let filtered = table.filter(Some(only)).is_ok();
    let before = table.info().unwrap();
    assert_eq!(before.sheet, 1);
    assert!(!before.header);
    assert_eq!(before.sort, Some((0, true)));
    let shown = table.rows(0, 10).unwrap();
    let (rows, numbers) = if filtered {
        (vec![row(&["only", "text"])], vec![0])
    } else {
        (vec![row(&["x", "y"]), row(&["only", "text"])], vec![1, 0])
    };
    assert_eq!(shown.rows, rows);
    assert_eq!(shown.numbers, numbers);
    lab.wait_running(1);

    clock.advance(Duration::from_secs(301));
    pool.sweep_idle();
    assert_eq!(pool.live(), 0);
    lab.wait_running(0);

    let again = table.rows(0, 10).unwrap();
    assert_eq!(pool.live(), 1, "the next call starts a reader again");
    assert_eq!(again.rows, rows);
    assert_eq!(again.numbers, numbers);
    let after = table.info().unwrap();
    assert_eq!(
        serde_json::to_value(&after).unwrap(),
        serde_json::to_value(&before).unwrap()
    );
}

#[test]
fn closing_the_tab_ends_the_reader() {
    let lab = Lab::new("close");
    let pool = lab.pool(None);
    let path = lab.file("phi.xls", "phi.xls");
    let mut table = pool.open(&path, &lab.files, IsolatedFormat::Xls).unwrap();
    lab.wait_running(1);
    table.close();
    assert_eq!(pool.live(), 0);
    lab.wait_running(0);

    let tables = TableState::default();
    let (id, _) = open_table(&tables, &pool, &path, &lab.files, IsolatedFormat::Xls);
    assert_eq!(pool.live(), 1);
    lab.wait_running(1);
    tables.close_with(&id);
    assert_eq!(pool.live(), 0);
    lab.wait_running(0);
}

#[test]
fn one_shot_serves_one_request() {
    let lab = Lab::new("one-shot");
    let pool = Arc::new(lab.pool(Some(TEST)));
    let echo = pool.one_shot(Op::TestEcho, WAIT).unwrap();
    let args = echo["args"].as_array().unwrap();
    assert!(args.iter().any(|a| *a == "--serve"), "{echo}");
    assert_eq!(pool.live(), 0);
    lab.wait_running(0);

    let started = Instant::now();
    let hang = pool.one_shot(Op::TestHang, Duration::from_secs(2));
    let took = started.elapsed();
    assert_eq!(failed(hang), READER_FAILED);
    assert!(took >= Duration::from_millis(1_500), "{took:?}");
    assert!(took < Duration::from_secs(10), "{took:?}");
    assert_eq!(pool.live(), 0);
    lab.wait_running(0);

    let running = {
        let pool = Arc::clone(&pool);
        std::thread::spawn(move || pool.one_shot(Op::TestHang, Duration::from_secs(4)))
    };
    assert!(
        wait_for(Duration::from_secs(3), || pool.live() == 1),
        "a running one-shot counts as a reader"
    );
    assert_eq!(failed(running.join().unwrap()), READER_FAILED);
    assert_eq!(pool.live(), 0);
    lab.wait_running(0);
}

#[test]
fn a_missing_reader_says_so() {
    let pool = ReaderPool::new(
        ReaderSpec {
            program: None,
            limits_env: None,
        },
        real_clock(),
    );
    let tmp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    let path = root.join("phi.xls");
    fs::copy(fixture("phi.xls"), &path).unwrap();
    assert_eq!(
        failed(pool.open(&path, &root, IsolatedFormat::Xls)),
        READER_MISSING
    );
    assert_eq!(
        failed(pool.one_shot(Op::TestEcho, Duration::from_secs(5))),
        READER_MISSING
    );
    let tables = TableState::default();
    let opened = open_isolated(&tables, &pool, &grant(&path, &root), IsolatedFormat::Xls);
    assert_eq!(failed(opened), READER_MISSING);
    assert_eq!(pool.live(), 0);
}

#[cfg(windows)]
#[test]
fn pool_readers_run_in_a_limited_job() {
    use peroun_reader_protocol::limits::READER_JOB_MAX;

    let lab = Lab::new("job");
    let pool = lab.pool(Some(TEST));
    let echo = pool
        .one_shot(Op::TestEcho, Duration::from_secs(60))
        .unwrap();
    let limits: Value = serde_json::from_str(echo["limits"].as_str().unwrap()).unwrap();
    assert_eq!(limits["processMemory"], json!(READER_JOB_MAX), "{limits}");
    assert_eq!(limits["activeProcesses"], 1, "{limits}");
    lab.wait_running(0);
}
