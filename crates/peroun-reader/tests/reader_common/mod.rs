#![allow(dead_code)]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::{self, JoinHandle, sleep};
use std::time::{Duration, Instant};

use peroun_tables::{
    ColumnCondition, FilterOp, IsolatedFormat, Table, TableError, TableFilter, TablePage,
};
use serde_json::{Value, json};

pub const UNREADABLE: &str = "The file could not be read";
pub const ONE_FILE: &str = "This reader serves one file";
pub const TEST_ONLY: &str = "Not available";
pub const OOM_EXIT: i32 = 86;
pub const CRASH_EXIT: i32 = 101;
pub const BAD_LINE_EXIT: i32 = 4;
pub const WAIT: Duration = Duration::from_secs(60);
pub const MIB: u64 = 1024 * 1024;

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .canonicalize()
        .expect("the fixtures folder")
}

/// `fixtures/<folder>`, canonical, as the host sends a granted root.
pub fn fixture_dir(folder: &str) -> PathBuf {
    fixtures().join(folder)
}

pub fn fixture(folder: &str, name: &str) -> PathBuf {
    fixture_dir(folder).join(name)
}

pub fn epsilon(codec: &str) -> PathBuf {
    fixture("viewers", &format!("epsilon-{codec}.parquet"))
}

pub fn wide() -> PathBuf {
    fixture("viewers-4b/tables", "wide.parquet")
}

pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("peroun-reader-{name}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir.canonicalize().unwrap())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn is_empty(&self) -> bool {
        fs::read_dir(&self.0).unwrap().next().is_none()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// One `peroun-reader --serve`, started as the host starts it: an empty environment (but a
/// temporary `HOME`), a working folder of its own and piped standard streams.
pub struct Reader {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    stderr: Option<JoinHandle<Vec<u8>>>,
    next: u64,
    pub home: Scratch,
    cwd: Scratch,
}

impl Reader {
    pub fn start(limits: Option<&str>) -> Reader {
        let home = Scratch::new("home");
        let cwd = Scratch::new("cwd");
        let mut command = Command::new(env!("CARGO_BIN_EXE_peroun-reader"));
        command
            .arg("--serve")
            .env_clear()
            .env("HOME", home.path())
            .current_dir(cwd.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        if let Some(root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", root);
        }
        if let Some(limits) = limits {
            command.env("PEROUN_READER_LIMITS", limits);
        }
        let mut child = command.spawn().expect("the reader starts");
        let stdout = child.stdout.take().unwrap();
        let (send, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { return };
                if send.send(line).is_err() {
                    return;
                }
            }
        });
        let mut err = child.stderr.take().unwrap();
        let stderr = thread::spawn(move || {
            let mut kept = Vec::new();
            let _ = err.read_to_end(&mut kept);
            kept
        });
        Reader {
            stdin: child.stdin.take(),
            child,
            lines,
            stderr: Some(stderr),
            next: 1,
            home,
            cwd,
        }
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Writes the bytes as they are, then a newline; an error means the reader has gone.
    pub fn send_line(&mut self, line: &[u8]) -> std::io::Result<()> {
        let stdin = self.stdin.as_mut().expect("stdin is open");
        stdin.write_all(line)?;
        stdin.write_all(b"\n")?;
        stdin.flush()
    }

    pub fn close_stdin(&mut self) {
        self.stdin = None;
    }

    /// Sends `op` with the next id and answers that id.
    pub fn request(&mut self, op: Value) -> u64 {
        let id = self.next;
        self.next += 1;
        let mut op = op;
        op["id"] = json!(id);
        let line = serde_json::to_vec(&op).unwrap();
        self.send_line(&line).expect("the reader takes the request");
        id
    }

    /// The next answer line, or `None` once the reader's standard output has ended.
    pub fn answer(&mut self) -> Option<Value> {
        match self.lines.recv_timeout(WAIT) {
            Ok(line) => Some(serde_json::from_str(&line).expect("an answer is one JSON object")),
            Err(RecvTimeoutError::Disconnected) => None,
            Err(RecvTimeoutError::Timeout) => panic!("no answer and no exit within 60 s"),
        }
    }

    pub fn call(&mut self, op: Value) -> Value {
        let id = self.request(op.clone());
        let answer = self
            .answer()
            .unwrap_or_else(|| panic!("the reader ended on {op}"));
        assert_eq!(answer["id"], json!(id), "answers come in order: {answer}");
        answer
    }

    /// `Ok(ok)` or `Err(err)` of the answer.
    pub fn result(&mut self, op: Value) -> Result<Value, String> {
        let answer = self.call(op);
        if let Some(ok) = answer.get("ok") {
            assert!(answer.get("err").is_none(), "{answer}");
            return Ok(ok.clone());
        }
        match answer.get("err").and_then(Value::as_str) {
            Some(err) => Err(err.to_string()),
            None => panic!("an answer holds ok or err: {answer}"),
        }
    }

    pub fn ok(&mut self, op: Value) -> Value {
        let shown = op.to_string();
        self.result(op)
            .unwrap_or_else(|err| panic!("{shown} answered {err:?}"))
    }

    pub fn err(&mut self, op: Value) -> String {
        let shown = op.to_string();
        match self.result(op) {
            Ok(ok) => panic!("{shown} answered ok {ok}"),
            Err(err) => err,
        }
    }

    /// Sends `op` and checks the reader ends without answering it.
    pub fn ends_on(&mut self, op: Value) -> ExitStatus {
        let shown = op.to_string();
        self.request(op);
        if let Some(answer) = self.answer() {
            panic!("{shown} was answered: {answer}");
        }
        self.exit_within(WAIT)
    }

    pub fn exit_within(&mut self, wait: Duration) -> ExitStatus {
        let clock = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            if clock.elapsed() > wait {
                let _ = self.child.kill();
                let _ = self.child.wait();
                panic!("the reader still ran after {wait:?}");
            }
            sleep(Duration::from_millis(20));
        }
    }

    /// Standard error, once the reader has ended.
    pub fn stderr(&mut self) -> String {
        let kept = self
            .stderr
            .take()
            .map(|h| h.join().unwrap())
            .unwrap_or_default();
        String::from_utf8_lossy(&kept).into_owned()
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stdin = None;
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

pub fn limits(json: Value) -> String {
    json.to_string()
}

pub fn exited_with(status: ExitStatus, code: i32) {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(
            status.signal(),
            None,
            "the reader ended by a signal: {status:?}"
        );
    }
    assert_eq!(status.code(), Some(code), "{status:?}");
}

pub fn open(path: &Path, root: &Path, format: &str) -> Value {
    json!({ "op": "open", "path": path, "root": root, "format": format })
}

pub fn open_parquet(path: &Path) -> Value {
    open(path, path.parent().unwrap(), "parquet")
}

pub fn info() -> Value {
    json!({ "op": "info" })
}

pub fn rows(offset: u64, limit: u32) -> Value {
    json!({ "op": "rows", "offset": offset, "limit": limit })
}

pub fn sort(column: Option<u32>, descending: bool) -> Value {
    json!({ "op": "sort", "column": column, "descending": descending })
}

pub fn find(query: &str) -> Value {
    json!({ "op": "find", "query": query, "from": null, "backwards": false })
}

pub fn filter(filter: &TableFilter) -> Value {
    json!({ "op": "filter", "filter": serde_json::to_value(filter).unwrap() })
}

pub fn close() -> Value {
    json!({ "op": "close" })
}

pub fn test_open(path: &Path) -> Value {
    json!({ "op": "testOpen", "path": path })
}

pub fn test_echo() -> Value {
    json!({ "op": "testEcho" })
}

pub fn test_allocate(bytes: u64) -> Value {
    json!({ "op": "testAllocate", "bytes": bytes })
}

pub fn contains(column: usize, value: &str) -> TableFilter {
    TableFilter {
        any: None,
        columns: vec![ColumnCondition {
            column,
            op: FilterOp::Contains,
            value: Some(value.to_string()),
            value2: None,
        }],
    }
}

/// The same table read in this process, unsealed, for answers to compare with.
pub struct Local(pub Table);

fn message(err: TableError) -> String {
    err.message().to_string()
}

impl Local {
    pub fn parquet(path: &Path) -> Local {
        let table = Table::open_isolated(path, path.parent().unwrap(), IsolatedFormat::Parquet)
            .unwrap_or_else(|e| panic!("{} did not open here: {e:?}", path.display()));
        Local(table)
    }

    pub fn info(&self) -> Value {
        serde_json::to_value(self.0.info()).unwrap()
    }

    pub fn rows(&mut self, offset: u64, limit: usize) -> Result<Value, String> {
        let rows = self.0.rows(offset, limit).map_err(message)?;
        let numbers = self.0.row_numbers(offset, limit).map_err(message)?;
        Ok(serde_json::to_value(TablePage { rows, numbers }).unwrap())
    }

    pub fn sort(&mut self, column: Option<usize>, descending: bool) -> Result<Value, String> {
        self.0.sort(column, descending).map_err(message)?;
        Ok(self.info())
    }

    pub fn find(&mut self, query: &str) -> Result<Value, String> {
        let found = self.0.find(query, None, false).map_err(message)?;
        Ok(match found {
            Some((row, column)) => json!({ "row": row, "column": column }),
            None => Value::Null,
        })
    }

    pub fn filter(&mut self, filter: TableFilter) -> Result<Value, String> {
        self.0.filter(Some(filter)).map_err(message)?;
        Ok(self.info())
    }
}

/// The numbers the system reports for one resource limit in `testEcho`'s `limits`: the
/// segment after the first of `names` found (case-insensitive), up to the line's end or the
/// next limit's name. `unlimited` reads as `u64::MAX`.
pub fn limit_values(text: &str, names: &[&str]) -> Option<Vec<u64>> {
    let lower = text.to_ascii_lowercase();
    let start = names.iter().find_map(|name| {
        let name = name.to_ascii_lowercase();
        lower.find(&name).map(|at| at + name.len())
    })?;
    let rest = &lower[start..];
    let end = ["\n", "rlimit", "max "]
        .iter()
        .filter_map(|stop| rest.find(stop))
        .min()
        .unwrap_or(rest.len());
    let segment = &rest[..end];
    let mut values = Vec::new();
    let mut digits = String::new();
    for c in segment.chars().chain([' ']) {
        if c.is_ascii_digit() {
            digits.push(c);
        } else if !digits.is_empty() {
            values.push(digits.parse().unwrap_or(u64::MAX));
            digits.clear();
        }
    }
    let unlimited = segment.matches("unlimited").count() + segment.matches("infinity").count();
    values.extend(std::iter::repeat_n(u64::MAX, unlimited));
    Some(values)
}
