//! Tables in the hostile formats, each read by a reader process of its own.

use std::collections::HashMap;
use std::io::{BufReader, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread;
use std::time::{Duration, Instant};

use peroun_reader_protocol::limits::{
    Limits, READER_IDLE, READER_LIMITS_ENV, READER_STDERR_KEPT, READER_WINDOWS_ENV, READERS_MAX,
};
use peroun_reader_protocol::{Answer, CellRef, LineError, Op, Request, read_answer, write_request};
use peroun_tables::{Info, IsolatedFormat, TableFilter, TablePage};
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::access::Granted;
use super::limits::{READER_EVICTED, READER_FAILED, READER_MISSING};
use super::tables::{TableInfo, TableOps, TableSource, TableState, table_info};

/// How long `close` waits for a reader to end before it is killed.
const CLOSE_WAIT: Duration = Duration::from_secs(2);

/// How to start a reader: the program, and smaller limits for tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReaderSpec {
    pub program: Option<PathBuf>,
    pub limits_env: Option<String>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed() -> String {
    READER_FAILED.to_string()
}

/// Why a request has no answer of its own.
enum Failure {
    /// The reader answered an error line, passed on as it is.
    Answered(String),
    /// The reader exited, took too long or broke the protocol, and has been ended.
    Broken,
}

impl Failure {
    fn line(self) -> String {
        match self {
            Failure::Answered(line) => line,
            Failure::Broken => failed(),
        }
    }
}

/// A running reader: its pipes, the thread that reads its answers, and on Windows its job.
struct Process {
    /// Shared with the pool, which can end the reader while a request holds the process.
    child: Arc<Mutex<Child>>,
    stdin: Option<ChildStdin>,
    answers: Receiver<Result<Answer, LineError>>,
    next: u64,
    ended: bool,
    stderr: Option<thread::JoinHandle<Vec<u8>>>,
    #[cfg(windows)]
    job: peroun_winproc::Job,
}

#[cfg(windows)]
fn contain(child: &Child) -> std::io::Result<peroun_winproc::Job> {
    use peroun_reader_protocol::limits::READER_JOB_MAX;
    let job = peroun_winproc::Job::kill_on_close()?;
    job.limit_memory(READER_JOB_MAX)?;
    job.limit_active_processes(1)?;
    job.die_on_unhandled_exception()?;
    job.assign(child.id())?;
    Ok(job)
}

/// Reads standard error to its end so the reader never blocks on it, keeping the first `keep`
/// bytes for the log.
fn drain(mut stderr: impl Read, keep: usize) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut buf = [0u8; 4096];
    while let Ok(n @ 1..) = stderr.read(&mut buf) {
        let room = keep.saturating_sub(kept.len());
        kept.extend_from_slice(&buf[..n.min(room)]);
    }
    kept
}

impl Process {
    fn start(program: &Path, limits_env: Option<&str>, line: usize) -> Result<Process, String> {
        let mut command = Command::new(program);
        command
            .arg("--serve")
            .env_clear()
            .current_dir(std::env::temp_dir())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for name in READER_WINDOWS_ENV {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        if let Some(limits) = limits_env {
            command.env(READER_LIMITS_ENV, limits);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn().map_err(|e| match e.kind() {
            ErrorKind::NotFound => READER_MISSING.to_string(),
            _ => failed(),
        })?;
        let end = |child: &mut Child| {
            let _ = child.kill();
            let _ = child.wait();
            failed()
        };
        #[cfg(windows)]
        let job = contain(&child).map_err(|_| end(&mut child))?;
        let (Some(stdin), Some(stdout), Some(stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(end(&mut child));
        };
        let (send, answers) = mpsc::channel();
        let reading = thread::Builder::new()
            .name("reader-answers".into())
            .spawn(move || {
                let mut input = BufReader::new(stdout);
                loop {
                    let answer = match read_answer(&mut input, line) {
                        Ok(Some(answer)) => Ok(answer),
                        Ok(None) | Err(LineError::Io) => return,
                        Err(e) => Err(e),
                    };
                    let broken = answer.is_err();
                    if send.send(answer).is_err() || broken {
                        return;
                    }
                }
            });
        let draining = thread::Builder::new()
            .name("reader-stderr".into())
            .spawn(move || drain(stderr, READER_STDERR_KEPT));
        let (Ok(_), Ok(draining)) = (reading, draining) else {
            return Err(end(&mut child));
        };
        Ok(Process {
            child: Arc::new(Mutex::new(child)),
            stdin: Some(stdin),
            answers,
            next: 1,
            ended: false,
            stderr: Some(draining),
            #[cfg(windows)]
            job,
        })
    }

    /// One request, answered within `wait`; past it, or on any broken answer, the reader ends.
    fn request(&mut self, op: Op, wait: Duration) -> Result<Value, Failure> {
        let id = self.next;
        self.next += 1;
        let sent = self
            .stdin
            .as_mut()
            .is_some_and(|stdin| write_request(stdin, &Request { id, op }).is_ok());
        let answer = if sent {
            self.answers.recv_timeout(wait).ok()
        } else {
            None
        };
        match answer {
            Some(Ok(Answer::Ok { id: of, ok })) if of == id => Ok(ok),
            Some(Ok(Answer::Err { id: of, err })) if of == id => Err(Failure::Answered(err)),
            _ => {
                self.kill();
                Err(Failure::Broken)
            }
        }
    }

    fn kill(&mut self) {
        if self.ended {
            return;
        }
        self.ended = true;
        self.stdin = None;
        #[cfg(windows)]
        let _ = self.job.terminate();
        {
            let mut child = lock(&self.child);
            let _ = child.kill();
            let _ = child.wait();
        }
        let kept = self.stderr.take().and_then(|t| t.join().ok());
        if let Some(kept) = kept.filter(|k| !k.is_empty()) {
            eprintln!(
                "[reader] ended; its standard error: {}",
                String::from_utf8_lossy(&kept).trim_end()
            );
        }
    }

    /// `close`, then the kill once the reader has not ended within `CLOSE_WAIT`.
    fn close(&mut self) {
        if self.ended {
            return;
        }
        if let Some(stdin) = self.stdin.as_mut() {
            let id = self.next;
            let _ = write_request(stdin, &Request { id, op: Op::Close });
        }
        self.stdin = None;
        let deadline = Instant::now() + CLOSE_WAIT;
        while Instant::now() < deadline {
            let exited = lock(&self.child).try_wait();
            match exited {
                Ok(Some(_)) => {
                    self.ended = true;
                    return;
                }
                Ok(None) => thread::sleep(Duration::from_millis(20)),
                Err(_) => break,
            }
        }
        self.kill();
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.kill();
    }
}

struct Live {
    process: Arc<Mutex<Process>>,
    child: Arc<Mutex<Child>>,
    used: Instant,
}

/// Why a table's reader is no longer live.
enum Ended {
    Evicted,
    Idle,
}

enum Lookup {
    Live(Arc<Mutex<Process>>),
    Evicted,
    Reopen,
}

#[derive(Default)]
struct Slots {
    next: u64,
    live: HashMap<u64, Live>,
    ended: HashMap<u64, Ended>,
    /// Readers starting.
    pending: usize,
    /// Whether a one-shot reader is running; it has its own place, outside `READERS_MAX`.
    one_shot: bool,
}

struct Shared {
    spec: ReaderSpec,
    limits: Limits,
    now: Arc<dyn Fn() -> Instant + Send + Sync>,
    slots: Mutex<Slots>,
    /// Signalled when a place may have come free or a reader became evictable.
    room: Condvar,
}

/// What a failed call finds of its table's reader.
enum Taken {
    Live(Arc<Mutex<Process>>),
    Evicted,
    Gone,
}

/// A place counted toward `READERS_MAX` until its reader is admitted or given up.
struct Reservation<'a> {
    shared: &'a Shared,
    held: bool,
}

impl Reservation<'_> {
    fn admit(mut self, process: Process) -> (u64, Arc<Mutex<Process>>) {
        self.held = false;
        let child = Arc::clone(&process.child);
        let process = Arc::new(Mutex::new(process));
        let mut slots = lock(&self.shared.slots);
        slots.pending -= 1;
        slots.next += 1;
        let id = slots.next;
        let used = (self.shared.now)();
        let live = Live {
            process: Arc::clone(&process),
            child,
            used,
        };
        slots.live.insert(id, live);
        drop(slots);
        self.shared.room.notify_all();
        (id, process)
    }
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        if self.held {
            lock(&self.shared.slots).pending -= 1;
            self.shared.room.notify_all();
        }
    }
}

/// The one-shot place, held until the one-shot reader has ended.
struct OneShotPlace<'a> {
    shared: &'a Shared,
}

impl Drop for OneShotPlace<'_> {
    fn drop(&mut self) {
        lock(&self.shared.slots).one_shot = false;
        self.shared.room.notify_all();
    }
}

/// Closes each reader; one busy with a request is killed at once, and that request then finds
/// its reader ended.
fn end_all(readers: Vec<Live>) {
    for reader in readers {
        match reader.process.try_lock() {
            Ok(mut process) => process.close(),
            Err(TryLockError::Poisoned(held)) => held.into_inner().close(),
            Err(TryLockError::WouldBlock) => {
                let _ = lock(&reader.child).kill();
            }
        }
    }
}

impl Shared {
    fn program(&self) -> Result<&Path, String> {
        self.spec
            .program
            .as_deref()
            .ok_or_else(|| READER_MISSING.to_string())
    }

    fn start(&self) -> Result<Process, String> {
        let limits_env = self.spec.limits_env.as_deref();
        Process::start(self.program()?, limits_env, self.limits.line)
    }

    /// Counts a reader about to start, ending the least recently used ones past `READERS_MAX`
    /// and waiting while only starting readers fill the places.
    fn reserve(&self) -> Reservation<'_> {
        let mut evicted = Vec::new();
        {
            let mut slots = lock(&self.slots);
            while slots.live.len() + slots.pending >= READERS_MAX {
                let oldest = slots
                    .live
                    .iter()
                    .min_by_key(|(_, l)| l.used)
                    .map(|(&id, _)| id);
                match oldest.and_then(|id| slots.live.remove(&id).map(|live| (id, live))) {
                    Some((id, live)) => {
                        evicted.push(live);
                        slots.ended.insert(id, Ended::Evicted);
                    }
                    None => {
                        slots = self
                            .room
                            .wait(slots)
                            .unwrap_or_else(PoisonError::into_inner);
                    }
                }
            }
            slots.pending += 1;
        }
        end_all(evicted);
        Reservation {
            shared: self,
            held: true,
        }
    }

    /// Waits for the one-shot place, so a preview never ends a table's reader.
    fn reserve_one_shot(&self) -> OneShotPlace<'_> {
        let mut slots = lock(&self.slots);
        while slots.one_shot {
            slots = self
                .room
                .wait(slots)
                .unwrap_or_else(PoisonError::into_inner);
        }
        slots.one_shot = true;
        OneShotPlace { shared: self }
    }

    fn lookup(&self, id: u64) -> Lookup {
        let now = (self.now)();
        let mut slots = lock(&self.slots);
        if let Some(live) = slots.live.get_mut(&id) {
            live.used = now;
            return Lookup::Live(Arc::clone(&live.process));
        }
        match slots.ended.remove(&id) {
            Some(Ended::Evicted) => Lookup::Evicted,
            Some(Ended::Idle) | None => Lookup::Reopen,
        }
    }

    fn touch(&self, id: u64) {
        let now = (self.now)();
        if let Some(live) = lock(&self.slots).live.get_mut(&id) {
            live.used = now;
        }
    }

    fn remove(&self, id: u64) -> Option<Arc<Mutex<Process>>> {
        let mut slots = lock(&self.slots);
        slots.ended.remove(&id);
        let process = slots.live.remove(&id).map(|live| live.process);
        drop(slots);
        self.room.notify_all();
        process
    }

    /// `remove` for a failed call, telling a reader evicted meanwhile from one that broke.
    fn take_failed(&self, id: u64) -> Taken {
        let mut slots = lock(&self.slots);
        let ended = slots.ended.remove(&id);
        let taken = match (slots.live.remove(&id), ended) {
            (Some(live), _) => Taken::Live(live.process),
            (None, Some(Ended::Evicted)) => Taken::Evicted,
            (None, _) => Taken::Gone,
        };
        drop(slots);
        self.room.notify_all();
        taken
    }

    /// A reader started for `path`, with the file open: its `open` answer.
    fn open(
        &self,
        path: &Path,
        root: &Path,
        format: IsolatedFormat,
    ) -> Result<(Process, Info), String> {
        let mut process = self.start()?;
        let op = Op::Open {
            path: path.to_path_buf(),
            root: root.to_path_buf(),
            format,
        };
        let wait = self.limits.start + self.limits.open;
        match process.request(op, wait).map(decoded) {
            Ok(Some(info)) => Ok((process, info)),
            Ok(None) => {
                process.kill();
                Err(failed())
            }
            Err(failure) => {
                process.close();
                Err(failure.line())
            }
        }
    }
}

fn decoded<T: DeserializeOwned>(value: Value) -> Option<T> {
    serde_json::from_value(value).ok()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Open,
    Evicted,
    Failed,
    Closed,
}

/// The requests that give a reopened reader, opened at sheet `opened`, the table `had` showed.
/// The filter goes before the sort, so the sort orders only the filtered rows.
fn replay(
    had: &Info,
    opened: usize,
    filter: Option<&TableFilter>,
    limits: &Limits,
) -> Vec<(Op, Duration)> {
    let (page, long) = (limits.page, limits.long);
    let mut steps = Vec::new();
    if had.sheet != opened {
        let sheet = u32::try_from(had.sheet).unwrap_or(u32::MAX);
        steps.push((Op::SelectSheet { sheet }, long));
    }
    steps.push((Op::SetHeader { header: had.header }, page));
    if let Some(filter) = filter {
        let filter = Some(filter.clone());
        steps.push((Op::Filter { filter }, long));
    }
    if let Some((column, descending)) = had.sort {
        let column = u32::try_from(column).ok();
        steps.push((Op::Sort { column, descending }, long));
    }
    steps
}

/// A table served by a reader process; reopened and returned to its place after an idle end.
struct ReaderTable {
    shared: Arc<Shared>,
    id: u64,
    path: PathBuf,
    root: PathBuf,
    format: IsolatedFormat,
    info: Info,
    filter: Option<TableFilter>,
    state: State,
}

impl ReaderTable {
    fn ended(&self) -> Option<String> {
        match self.state {
            State::Open => None,
            State::Evicted => Some(READER_EVICTED.to_string()),
            State::Failed | State::Closed => Some(failed()),
        }
    }

    fn process(&mut self) -> Result<Arc<Mutex<Process>>, String> {
        if let Some(line) = self.ended() {
            return Err(line);
        }
        match self.shared.lookup(self.id) {
            Lookup::Live(process) => Ok(process),
            Lookup::Evicted => {
                self.state = State::Evicted;
                Err(READER_EVICTED.to_string())
            }
            Lookup::Reopen => self.reopen(),
        }
    }

    /// A new reader on the file, given the sheet, header, sort and filter the table had.
    fn reopen(&mut self) -> Result<Arc<Mutex<Process>>, String> {
        let shared = Arc::clone(&self.shared);
        let reservation = shared.reserve();
        let (mut process, mut info) = shared.open(&self.path, &self.root, self.format)?;
        let steps = replay(&self.info, info.sheet, self.filter.as_ref(), &shared.limits);
        for (op, wait) in steps {
            match process.request(op, wait).map(decoded) {
                Ok(Some(next)) => info = next,
                Ok(None) | Err(Failure::Broken) => {
                    process.kill();
                    self.state = State::Failed;
                    return Err(failed());
                }
                Err(Failure::Answered(line)) => {
                    process.close();
                    return Err(line);
                }
            }
        }
        self.info = info;
        let (id, process) = reservation.admit(process);
        self.id = id;
        Ok(process)
    }

    fn call<T: DeserializeOwned>(&mut self, op: Op, wait: Duration) -> Result<T, String> {
        let process = self.process()?;
        let answer = lock(&process).request(op, wait);
        self.shared.touch(self.id);
        let unkilled = match answer.map(decoded) {
            Ok(Some(value)) => return Ok(value),
            Err(Failure::Answered(line)) => return Err(line),
            Ok(None) => true,
            Err(Failure::Broken) => false,
        };
        match self.shared.take_failed(self.id) {
            Taken::Live(process) if unkilled => lock(&process).kill(),
            Taken::Evicted => {
                self.state = State::Evicted;
                return Err(READER_EVICTED.to_string());
            }
            Taken::Live(_) | Taken::Gone => {}
        }
        self.state = State::Failed;
        Err(failed())
    }

    fn call_info(&mut self, op: Op, wait: Duration) -> Result<(), String> {
        self.info = self.call(op, wait)?;
        Ok(())
    }
}

impl TableOps for ReaderTable {
    fn info(&self) -> Result<Info, String> {
        match self.ended() {
            Some(line) if self.state != State::Closed => Err(line),
            _ => Ok(self.info.clone()),
        }
    }

    fn select_sheet(&mut self, sheet: usize) -> Result<(), String> {
        let sheet = u32::try_from(sheet).unwrap_or(u32::MAX);
        self.call_info(Op::SelectSheet { sheet }, self.shared.limits.long)?;
        self.filter = None;
        Ok(())
    }

    fn set_header(&mut self, header: bool) -> Result<(), String> {
        self.call_info(Op::SetHeader { header }, self.shared.limits.page)?;
        self.filter = None;
        Ok(())
    }

    fn rows(&mut self, offset: u64, limit: usize) -> Result<TablePage, String> {
        let limit = u32::try_from(limit).unwrap_or(u32::MAX);
        self.call(Op::Rows { offset, limit }, self.shared.limits.page)
    }

    fn sort(&mut self, column: Option<usize>, descending: bool) -> Result<(), String> {
        let column = column.map(|c| u32::try_from(c).unwrap_or(u32::MAX));
        self.call_info(Op::Sort { column, descending }, self.shared.limits.long)
    }

    fn find(
        &mut self,
        query: &str,
        from: Option<CellRef>,
        backwards: bool,
    ) -> Result<Option<CellRef>, String> {
        let op = Op::Find {
            query: query.to_string(),
            from,
            backwards,
        };
        self.call(op, self.shared.limits.long)
    }

    fn filter(&mut self, filter: Option<TableFilter>) -> Result<(), String> {
        let op = Op::Filter {
            filter: filter.clone(),
        };
        self.call_info(op, self.shared.limits.long)?;
        self.filter = filter;
        Ok(())
    }

    fn close(&mut self) {
        if self.state == State::Closed {
            return;
        }
        self.state = State::Closed;
        if let Some(process) = self.shared.remove(self.id) {
            lock(&process).close();
        }
    }
}

impl Drop for ReaderTable {
    fn drop(&mut self) {
        self.close();
    }
}

/// The running readers, at most `READERS_MAX`, each ended after `READER_IDLE` unused.
pub struct ReaderPool {
    shared: Arc<Shared>,
}

impl ReaderPool {
    pub fn new(spec: ReaderSpec, now: Arc<dyn Fn() -> Instant + Send + Sync>) -> ReaderPool {
        let limits = Limits::from_env(spec.limits_env.as_deref());
        let shared = Shared {
            spec,
            limits,
            now,
            slots: Mutex::new(Slots::default()),
            room: Condvar::new(),
        };
        ReaderPool {
            shared: Arc::new(shared),
        }
    }

    pub fn open(
        &self,
        path: &Path,
        root: &Path,
        format: IsolatedFormat,
    ) -> Result<Box<dyn TableOps>, String> {
        self.shared.program()?;
        let reservation = self.shared.reserve();
        let (process, info) = self.shared.open(path, root, format)?;
        let (id, _) = reservation.admit(process);
        Ok(Box::new(ReaderTable {
            shared: Arc::clone(&self.shared),
            id,
            path: path.to_path_buf(),
            root: root.to_path_buf(),
            format,
            info,
            filter: None,
            state: State::Open,
        }))
    }

    /// One request in a reader started for it alone, ended after the answer.
    pub fn one_shot(&self, op: Op, timeout: Duration) -> Result<Value, String> {
        self.shared.program()?;
        let _place = self.shared.reserve_one_shot();
        let mut process = self.shared.start()?;
        let answer = process.request(op, timeout);
        process.close();
        answer.map_err(Failure::line)
    }

    pub fn live(&self) -> usize {
        let slots = lock(&self.shared.slots);
        slots.live.len() + slots.pending + usize::from(slots.one_shot)
    }

    pub fn sweep_idle(&self) {
        let now = (self.shared.now)();
        let mut idle = Vec::new();
        {
            let mut slots = lock(&self.shared.slots);
            let ids: Vec<u64> = slots
                .live
                .iter()
                .filter(|(_, live)| now.saturating_duration_since(live.used) >= READER_IDLE)
                .map(|(&id, _)| id)
                .collect();
            for id in ids {
                if let Some(live) = slots.live.remove(&id) {
                    idle.push(live);
                }
                slots.ended.insert(id, Ended::Idle);
            }
        }
        self.shared.room.notify_all();
        end_all(idle);
    }
}

pub fn open_isolated(
    tables: &TableState,
    pool: &ReaderPool,
    granted: &Granted,
    format: IsolatedFormat,
) -> Result<TableInfo, String> {
    let ops = pool.open(&granted.path, &granted.root, format)?;
    let info = ops.info()?;
    let source = TableSource {
        path: granted.path.clone(),
        root: granted.root.clone(),
        format: info.format.into(),
        delimiter: info.delimiter,
        header: info.header,
    };
    let id = tables.insert(ops, Some(source));
    Ok(table_info(&id, info))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shared() -> Shared {
        Shared {
            spec: ReaderSpec::default(),
            limits: Limits::from_env(None),
            now: Arc::new(Instant::now),
            slots: Mutex::new(Slots::default()),
            room: Condvar::new(),
        }
    }

    #[test]
    fn starting_readers_wait_for_a_place() {
        let shared = shared();
        let mut held: Vec<_> = (0..READERS_MAX).map(|_| shared.reserve()).collect();
        thread::scope(|scope| {
            let (send, got) = mpsc::channel();
            let waiting = &shared;
            scope.spawn(move || {
                let _place = waiting.reserve();
                send.send(lock(&waiting.slots).pending).unwrap();
            });
            assert!(got.recv_timeout(Duration::from_millis(500)).is_err());
            drop(held.pop());
            let pending = got.recv_timeout(Duration::from_secs(10)).unwrap();
            assert_eq!(pending, READERS_MAX);
        });
    }

    fn sorted_parquet() -> Info {
        Info {
            format: peroun_tables::Format::Parquet,
            sheets: Vec::new(),
            sheet: 0,
            columns: Vec::new(),
            rows: 9,
            counting: false,
            header: true,
            delimiter: None,
            encoding: None,
            sort: Some((1, true)),
            note: None,
            isolated: true,
            filtered: None,
            filtering: false,
        }
    }

    #[test]
    fn a_reopen_filters_before_it_sorts() {
        let filter = TableFilter {
            any: Some("fake".into()),
            columns: Vec::new(),
        };
        let limits = Limits::from_env(None);
        let ops: Vec<Op> = replay(&sorted_parquet(), 0, Some(&filter), &limits)
            .into_iter()
            .map(|(op, _)| op)
            .collect();
        assert_eq!(
            ops,
            [
                Op::SetHeader { header: true },
                Op::Filter {
                    filter: Some(filter)
                },
                Op::Sort {
                    column: Some(1),
                    descending: true
                },
            ]
        );
        let unfiltered = replay(&sorted_parquet(), 2, None, &limits);
        assert!(matches!(unfiltered[0].0, Op::SelectSheet { sheet: 0 }));
        assert!(matches!(unfiltered.last().unwrap().0, Op::Sort { .. }));
        assert_eq!(unfiltered.len(), 3);
    }

    #[test]
    fn a_one_shot_takes_no_table_place() {
        let missing = std::env::temp_dir().join("peroun-fake-reader-that-is-not-there");
        let pool = ReaderPool::new(
            ReaderSpec {
                program: Some(missing),
                limits_env: None,
            },
            Arc::new(Instant::now),
        );
        let held: Vec<_> = (0..READERS_MAX).map(|_| pool.shared.reserve()).collect();
        thread::scope(|scope| {
            let (send, got) = mpsc::channel();
            let pool = &pool;
            scope.spawn(move || {
                send.send(pool.one_shot(Op::Close, Duration::from_secs(1)))
                    .unwrap();
            });
            let answer = got.recv_timeout(Duration::from_secs(10));
            let pending = lock(&pool.shared.slots).pending;
            drop(held);
            assert_eq!(answer, Ok(Err(READER_MISSING.to_string())));
            assert_eq!(pending, READERS_MAX);
        });
        assert!(!lock(&pool.shared.slots).one_shot);
    }

    #[test]
    fn one_shots_run_one_at_a_time() {
        let shared = shared();
        let first = shared.reserve_one_shot();
        thread::scope(|scope| {
            let (send, got) = mpsc::channel();
            let waiting = &shared;
            scope.spawn(move || {
                let _second = waiting.reserve_one_shot();
                send.send(()).unwrap();
            });
            assert!(got.recv_timeout(Duration::from_millis(500)).is_err());
            drop(first);
            assert!(got.recv_timeout(Duration::from_secs(10)).is_ok());
        });
    }

    #[test]
    fn standard_error_is_read_to_its_end_and_its_start_kept() {
        let text: Vec<u8> = (0..100_000u32).map(|i| b'a' + (i % 26) as u8).collect();
        let mut input = std::io::Cursor::new(text.clone());
        let kept = drain(&mut input, 65_536);
        assert_eq!(kept, text[..65_536]);
        assert_eq!(input.position(), 100_000, "the rest was not read");
        assert_eq!(
            drain(std::io::Cursor::new(b"fake".to_vec()), 65_536),
            b"fake"
        );
    }

    #[cfg(unix)]
    #[test]
    fn eviction_ends_a_busy_reader_at_once() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("fake-silent-reader");
        std::fs::write(&program, "#!/bin/sh\nexec /bin/sleep 60\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut shared = shared();
        shared.spec.program = Some(program);
        let (_, process) = shared.reserve().admit(shared.start().unwrap());
        let live = lock(&shared.slots).live.drain().map(|(_, l)| l).collect();
        thread::scope(|scope| {
            let (send, got) = mpsc::channel();
            let busy = Arc::clone(&process);
            scope.spawn(move || {
                let mut held = lock(&busy);
                send.send(()).unwrap();
                let answer = held.request(Op::Close, Duration::from_secs(60));
                send.send(()).unwrap();
                assert!(matches!(answer, Err(Failure::Broken)));
            });
            got.recv_timeout(Duration::from_secs(10)).unwrap();
            let started = Instant::now();
            end_all(live);
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "eviction waited"
            );
            got.recv_timeout(Duration::from_secs(10))
                .expect("the busy request still waits for its killed reader");
        });
        assert!(lock(&process).ended);
    }

    #[test]
    fn a_reader_evicted_during_a_call_says_so() {
        let shared = shared();
        lock(&shared.slots).ended.insert(7, Ended::Evicted);
        assert!(matches!(shared.take_failed(7), Taken::Evicted));
        assert!(matches!(shared.take_failed(7), Taken::Gone));
    }
}
