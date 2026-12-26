//! Language servers for the editor: consent per folder, one server per language group and root,
//! documents named by opaque ids, and answers in the webview's types.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::{Duration, Instant};

use peroun_lsp::documents::{MAX_DOCUMENT_BYTES, Resync, applied};
use peroun_lsp::server::{Server, ServerConfig, ServerEvent};
use peroun_lsp::table::{Row, find_program, root_for, row_for};
use peroun_lsp::types as wire;
use serde_json::{Map, Value, json};
use tauri::{AppHandle, Emitter, Manager};

use super::lsp_types::{
    ChangeAnswer, CompletionItem, CompletionList, DIAGNOSTICS_EVENT, Diagnostic, DiagnosticsEvent,
    Hover, LanguageInfo, LspDoc, Position, Range, STATUS_EVENT, ServerState, ServerStatus,
    Severity, Target, TextChange,
};
use crate::links::plain_form;
use crate::viewer::ViewKind;
use crate::viewer::access::{Origin, ViewerState};
use crate::viewer::kind::{HEAD_BYTES, detect};
use crate::{check_known, known_folders};

pub const MAX_SERVERS: usize = 8;
pub const IDLE_STOP: Duration = Duration::from_secs(300);
pub const MAX_RESTARTS: usize = 3;
pub const RESTART_WINDOW: Duration = Duration::from_secs(300);
pub const MAX_FOLDERS: usize = 1_000;

const MAX_SETTINGS_BYTES: u64 = 1_048_576;
const DIAGNOSTICS_GAP: Duration = Duration::from_millis(200);
const IDLE_CHECK: Duration = Duration::from_secs(30);
const INIT_TIMEOUT: Duration = Duration::from_secs(30);
const LOGIN_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_WAIT: Duration = Duration::from_secs(5);
const DEFINITION_WAIT: Duration = Duration::from_secs(10);
const WAIT_STEP: Duration = Duration::from_millis(10);

const TOO_MANY: &str = "Too many language servers are running";
const NOT_A_PROGRAM: &str = "Choose a program file that can run";
const NO_LANGUAGE: &str = "Peroun has no language by that name";
const NOT_SAVED: &str = "The language settings could not be saved";
const NOT_OPEN: &str = "The document is not open with a language server";
const NO_DETAILS: &str = "The language server gave no details";
const UNAVAILABLE: &str = "Language features are not available";

pub struct HubConfig {
    pub rows: Vec<Row>,
    pub path_var: OsString,
    pub env: Vec<(String, String)>,
    pub settings_file: PathBuf,
}

pub enum HubEvent {
    Diagnostics(DiagnosticsEvent),
    Status(ServerStatus),
}

type Sink = Box<dyn Fn(HubEvent) + Send + Sync>;
/// A language group and a canonical root.
type Key = (String, PathBuf);

/// `editor.json`: the folders turned on, oldest first, the chosen programs and any other keys.
#[derive(Default)]
struct Settings {
    folders: Vec<String>,
    programs: BTreeMap<String, String>,
    rest: Map<String, Value>,
}

impl Settings {
    fn read(file: &Path) -> Settings {
        let mut bytes = Vec::new();
        let read = std::fs::File::open(file)
            .and_then(|f| f.take(MAX_SETTINGS_BYTES + 1).read_to_end(&mut bytes));
        if read.is_err() || bytes.len() as u64 > MAX_SETTINGS_BYTES {
            return Settings::default();
        }
        let Ok(Value::Object(mut rest)) = serde_json::from_slice::<Value>(&bytes) else {
            return Settings::default();
        };
        let folders = match rest.remove("lspFolders") {
            Some(Value::Array(items)) => items
                .into_iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect(),
            _ => Vec::new(),
        };
        let programs = match rest.remove("lspPrograms") {
            Some(Value::Object(map)) => map
                .into_iter()
                .filter_map(|(group, v)| v.as_str().map(|p| (group, p.to_string())))
                .collect(),
            _ => BTreeMap::new(),
        };
        let mut settings = Settings {
            folders,
            programs,
            rest,
        };
        settings.trim();
        settings
    }

    fn trim(&mut self) {
        let over = self.folders.len().saturating_sub(MAX_FOLDERS);
        self.folders.drain(..over);
    }

    /// Written to a temporary file beside it, then renamed over it.
    fn write(&self, file: &Path) -> Result<(), String> {
        let dir = file
            .parent()
            .filter(|_| file.is_absolute())
            .ok_or(NOT_SAVED)?;
        let mut out = self.rest.clone();
        out.insert("lspFolders".into(), json!(self.folders));
        out.insert("lspPrograms".into(), json!(self.programs));
        let bytes = serde_json::to_vec_pretty(&Value::Object(out)).map_err(|_| NOT_SAVED)?;
        std::fs::create_dir_all(dir).map_err(|_| NOT_SAVED)?;
        let name = file.file_name().ok_or(NOT_SAVED)?.to_string_lossy();
        let temp = dir.join(format!(".{name}.{}.tmp", &new_id()[..12]));
        let written = std::fs::write(&temp, bytes).and_then(|()| std::fs::rename(&temp, file));
        if written.is_err() {
            let _ = std::fs::remove_file(&temp);
            return Err(NOT_SAVED.into());
        }
        Ok(())
    }
}

pub struct LspHub {
    inner: Arc<Inner>,
}

struct Inner {
    me: Weak<Inner>,
    rows: Vec<Row>,
    path_var: OsString,
    pathext: Option<OsString>,
    env: Vec<(String, String)>,
    settings_file: PathBuf,
    sink: Sink,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    settings: Settings,
    /// The known folders of the last open, canonical; `set_folder` checks against them.
    known: Vec<PathBuf>,
    servers: HashMap<Key, Entry>,
    docs: HashMap<String, Doc>,
    clock: u64,
    generation: u64,
    closing: bool,
}

struct Entry {
    row: usize,
    folder: PathBuf,
    program: PathBuf,
    server: Option<Arc<Server>>,
    /// The last server that stopped by itself, for its output.
    ended: Option<Arc<Server>>,
    /// Which start the server's events belong to.
    generation: u64,
    status: ServerStatus,
    sent: Option<(ServerState, Option<u32>)>,
    used: u64,
    idle_since: Option<Instant>,
    restarts: VecDeque<Instant>,
    /// Stopped after its restarts ran out; only `restart` starts it again.
    exhausted: bool,
    /// Whether the server took its documents; until then they wait in `pending`, in order.
    ready: bool,
    replaying: bool,
    pending: Vec<Op>,
    line: Arc<Line>,
    issued: u64,
}

struct Doc {
    view_id: String,
    key: Key,
    uri: String,
    path: PathBuf,
    language_id: &'static str,
    /// Shared, so a change applies to a copy outside the state lock.
    text: Arc<String>,
    version: i32,
    /// Orders the document's changes: each applies to the text the one before it left.
    line: Arc<Line>,
    issued: u64,
}

impl Doc {
    fn turn(&mut self) -> Turn {
        self.issued += 1;
        Turn {
            line: Arc::clone(&self.line),
            ticket: self.issued - 1,
        }
    }
}

/// Where a granted file stands: its folder, row and root, all canonical.
struct Place {
    path: PathBuf,
    folder: PathBuf,
    row: usize,
    language_id: &'static str,
    root: PathBuf,
}

/// A document message, sent in order once the server is ready.
enum Op {
    Open {
        uri: String,
        language_id: &'static str,
        version: i32,
        text: String,
    },
    Change {
        uri: String,
        version: i32,
        changes: Vec<wire::TextChange>,
    },
    Save(String),
    Close(String),
}

impl Op {
    /// Whether the server's copy took the change.
    fn send(self, server: &Server) -> bool {
        match self {
            Op::Open {
                uri,
                language_id,
                version,
                text,
            } => server.open(&uri, language_id, version, &text),
            Op::Change {
                uri,
                version,
                changes,
            } => return server.change(&uri, version, &changes).is_ok(),
            Op::Save(uri) => server.save(&uri),
            Op::Close(uri) => server.close(&uri),
        }
        true
    }
}

/// The order an entry's document messages reach its server in: places are taken under the state
/// lock, and each send waits for the places before it after the lock is released.
#[derive(Default)]
struct Line {
    served: Mutex<u64>,
    next: Condvar,
}

struct Turn {
    line: Arc<Line>,
    ticket: u64,
}

impl Turn {
    fn wait(&self) -> MutexGuard<'_, u64> {
        let mut served = self
            .line
            .served
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        while *served != self.ticket {
            served = self
                .line
                .next
                .wait(served)
                .unwrap_or_else(PoisonError::into_inner);
        }
        served
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *self.wait() += 1;
        self.line.next.notify_all();
    }
}

/// Document messages for a server, sent in the order they were routed.
struct Sending {
    server: Arc<Server>,
    ops: Vec<Op>,
    turn: Turn,
}

impl Sending {
    /// Whether the server's copy took every change.
    fn send(self) -> bool {
        let Sending { server, ops, turn } = self;
        drop(turn.wait());
        let mut took = true;
        for op in ops {
            took &= op.send(&server);
        }
        drop(turn);
        took
    }
}

fn lock(mutex: &Mutex<State>) -> MutexGuard<'_, State> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

// 128 bits from two randomly keyed hashes of a counter and the time.
fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let half = |salt: u8| {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u8(salt);
        h.write_u64(count);
        h.write_u128(nanos);
        h.finish()
    };
    format!("{:016x}{:016x}", half(0), half(1))
}

fn shown(path: &Path) -> String {
    plain_form(path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

fn file_uri(path: &Path) -> Option<String> {
    url::Url::from_file_path(plain_form(path.to_path_buf()))
        .ok()
        .map(String::from)
}

fn status_of(group: &str, folder: &Path, root: &Path, state: ServerState) -> ServerStatus {
    ServerStatus {
        group: group.to_string(),
        folder: shown(folder),
        root: shown(root),
        state,
        message: None,
        progress: None,
        program: None,
    }
}

fn no_status() -> ServerStatus {
    ServerStatus {
        group: String::new(),
        folder: String::new(),
        root: String::new(),
        state: ServerState::None,
        message: None,
        progress: None,
        program: None,
    }
}

fn to_wire(at: Position) -> wire::Position {
    wire::Position {
        line: at.line,
        character: at.character,
    }
}

fn from_wire(range: wire::Range) -> Range {
    let at = |p: wire::Position| Position {
        line: p.line,
        character: p.character,
    };
    Range {
        start: at(range.start),
        end: at(range.end),
    }
}

fn change_to_wire(change: &TextChange) -> wire::TextChange {
    wire::TextChange {
        range: change.range.map(|r| wire::Range {
            start: to_wire(r.start),
            end: to_wire(r.end),
        }),
        text: change.text.clone(),
    }
}

fn diagnostic(d: wire::Diagnostic) -> Diagnostic {
    Diagnostic {
        range: from_wire(d.range),
        severity: match d.severity {
            wire::Severity::Error => Severity::Error,
            wire::Severity::Warning => Severity::Warning,
            wire::Severity::Information => Severity::Information,
            wire::Severity::Hint => Severity::Hint,
        },
        message: d.message,
        source: d.source,
        code: d.code,
    }
}

/// Documentation only for a resolved item; a list's items get it through `resolve`.
fn completion_item(c: wire::Completion, index: u32, resolved: bool) -> CompletionItem {
    CompletionItem {
        label: c.label,
        kind: c.kind,
        detail: c.detail,
        documentation: c.documentation.filter(|_| resolved),
        insert: c.insert,
        snippet: c.snippet,
        range: c.range.map(from_wire),
        sort_text: c.sort_text,
        filter_text: c.filter_text,
        index,
    }
}

#[cfg(unix)]
fn is_executable(path: &Path, _pathext: Option<&OsStr>) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path, pathext: Option<&OsStr>) -> bool {
    path.is_file() && runs_by_extension(path, pathext)
}

/// Whether the file's extension is one `PATHEXT` lists, the system's default list without one.
#[cfg(any(not(unix), test))]
fn runs_by_extension(path: &Path, pathext: Option<&OsStr>) -> bool {
    let Some(ext) = path.extension().and_then(OsStr::to_str) else {
        return false;
    };
    pathext
        .and_then(OsStr::to_str)
        .unwrap_or(".COM;.EXE;.BAT;.CMD")
        .split(';')
        .filter_map(|e| e.strip_prefix('.'))
        .any(|e| e.eq_ignore_ascii_case(ext))
}

/// Opens a file for reading only when the opened handle is a regular file; on Unix the open
/// does not wait, so a file swapped for a FIFO never holds the thread.
fn open_regular(path: &Path) -> Option<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(nix::libc::O_NONBLOCK);
    }
    let file = options.open(path).ok()?;
    file.metadata().ok()?.is_file().then_some(file)
}

/// A `file:` URI's canonical path, when it is a regular file of at most 10 MiB the viewer
/// shows as text.
fn text_file(uri: &str) -> Option<PathBuf> {
    let url = url::Url::parse(uri).ok()?;
    if url.scheme() != "file" {
        return None;
    }
    let path = std::fs::canonicalize(url.to_file_path().ok()?).ok()?;
    let file = open_regular(&path)?;
    if file.metadata().ok()?.len() > MAX_DOCUMENT_BYTES as u64 {
        return None;
    }
    let mut head = Vec::with_capacity(HEAD_BYTES);
    file.take(HEAD_BYTES as u64).read_to_end(&mut head).ok()?;
    let kind = detect(&path, &head);
    matches!(kind, ViewKind::Code | ViewKind::Markdown | ViewKind::Html).then_some(path)
}

fn inside_known(path: &Path, known: &[PathBuf]) -> bool {
    path.parent()
        .is_some_and(|dir| check_known(&dir.to_string_lossy(), known).is_ok())
}

/// Every server gets `shutdown` at once, then each `exit` and the kill on its own clock.
fn stop_all(servers: &[Arc<Server>]) {
    for server in servers {
        server.begin_shutdown();
    }
    for server in servers {
        server.finish_shutdown();
    }
}

fn stop_later(servers: Vec<Arc<Server>>) {
    if servers.is_empty() {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("lsp-stop".into())
        .spawn(move || stop_all(&servers));
    drop(spawned);
}

impl Entry {
    fn turn(&mut self) -> Turn {
        self.issued += 1;
        Turn {
            line: Arc::clone(&self.line),
            ticket: self.issued - 1,
        }
    }

    /// Records a state; an event goes out only when the state or the whole percentage changes.
    fn set(
        &mut self,
        state: ServerState,
        progress: Option<u32>,
        message: Option<String>,
        emits: &mut Vec<HubEvent>,
    ) {
        self.status.state = state;
        self.status.progress = progress;
        self.status.message = message;
        if self.sent != Some((state, progress)) {
            self.sent = Some((state, progress));
            emits.push(HubEvent::Status(self.status.clone()));
        }
    }
}

impl Inner {
    fn emit(&self, events: Vec<HubEvent>) {
        for event in events {
            (self.sink)(event);
        }
    }

    fn place(&self, viewer: &ViewerState, known: &[PathBuf], id: &str) -> Option<Place> {
        let (path, origin) = viewer.path_of(id)?;
        if origin == Origin::Server {
            return None;
        }
        let folder = known
            .iter()
            .filter(|k| path.starts_with(k))
            .max_by_key(|k| k.components().count())?
            .clone();
        check_known(&folder.to_string_lossy(), known).ok()?;
        let (row, language_id) = row_for(&self.rows, &path)?;
        let index = self.rows.iter().position(|r| std::ptr::eq(r, row))?;
        let root = root_for(row, &path, &folder);
        Some(Place {
            path,
            folder,
            row: index,
            language_id,
            root,
        })
    }

    /// The owner's choice while it is still a program, else the first of the row's on the `PATH`.
    /// It reads the disk, so callers run it without the state lock.
    fn program_for(&self, chosen: Option<&str>, row: &Row) -> Option<PathBuf> {
        chosen
            .map(PathBuf::from)
            .filter(|p| self.runs(p))
            .or_else(|| self.found(row))
    }

    fn chosen(&self, group: &str) -> Option<String> {
        lock(&self.state).settings.programs.get(group).cloned()
    }

    fn runs(&self, path: &Path) -> bool {
        is_executable(path, self.pathext.as_deref())
    }

    fn found(&self, row: &Row) -> Option<PathBuf> {
        find_program(row, &self.path_var, self.pathext.as_deref())
    }
}

impl Inner {
    /// Starts the entry's server and answers at once, `starting`; its events follow.
    fn start(&self, st: &mut State, key: &Key, emits: &mut Vec<HubEvent>) -> Option<Arc<Server>> {
        st.generation += 1;
        let generation = st.generation;
        let entry = st.servers.get_mut(key)?;
        let row = &self.rows[entry.row];
        entry.status.program = Some(shown(&entry.program));
        let (tx, rx) = mpsc::channel();
        let config = ServerConfig {
            program: entry.program.clone(),
            args: row.args.iter().map(|a| (*a).to_string()).collect(),
            root: plain_form(key.1.clone()),
            env: self.env.clone(),
            settings: (row.settings)(),
            init_options: (row.init_options)(),
            init_timeout: INIT_TIMEOUT,
        };
        match Server::start(config, tx) {
            Ok(server) => {
                let server = Arc::new(server);
                entry.server = Some(Arc::clone(&server));
                entry.generation = generation;
                (entry.ready, entry.replaying) = (false, false);
                entry.pending.clear();
                entry.set(ServerState::Starting, None, None, emits);
                let (me, key) = (self.me.clone(), key.clone());
                let spawned = std::thread::Builder::new()
                    .name("lsp-events".into())
                    .spawn(move || watch(&me, &key, generation, &rx));
                drop(spawned);
                Some(server)
            }
            Err(reason) => {
                entry.set(ServerState::Stopped, None, Some(reason), emits);
                None
            }
        }
    }

    /// The key's running server, started when none runs; past the cap the least recently used
    /// server without documents stops first.
    fn ensure(
        &self,
        st: &mut State,
        key: &Key,
        emits: &mut Vec<HubEvent>,
        stopping: &mut Vec<Arc<Server>>,
    ) -> Option<(Arc<Server>, bool)> {
        st.clock += 1;
        let (clock, closing) = (st.clock, st.closing);
        let entry = st.servers.get_mut(key)?;
        entry.used = clock;
        if let Some(server) = &entry.server {
            return Some((Arc::clone(server), false));
        }
        if entry.exhausted || closing {
            return None;
        }
        {
            let State { servers, docs, .. } = &mut *st;
            let live = servers.values().filter(|e| e.server.is_some()).count();
            if live >= MAX_SERVERS {
                let victim = servers
                    .iter()
                    .filter(|(k, e)| e.server.is_some() && !docs.values().any(|d| &d.key == *k))
                    .min_by_key(|(_, e)| e.used)
                    .map(|(k, _)| k.clone());
                let Some(victim) = victim else {
                    if let Some(entry) = servers.get_mut(key) {
                        entry.set(ServerState::Stopped, None, Some(TOO_MANY.into()), emits);
                    }
                    return None;
                };
                stopping.extend(servers.remove(&victim).and_then(|e| e.server));
            }
        }
        let server = self.start(st, key, emits)?;
        Self::queue_opens(st, key);
        Some((server, true))
    }

    /// Forgets a document; its server closes the URI unless another document still holds it.
    fn forget(st: &mut State, doc_id: &str) -> Option<Sending> {
        let doc = st.docs.remove(doc_id)?;
        let mut others = st.docs.values().filter(|d| d.key == doc.key).peekable();
        let any = others.peek().is_some();
        let shares_uri = others.any(|d| d.uri == doc.uri);
        st.clock += 1;
        let clock = st.clock;
        let entry = st.servers.get_mut(&doc.key)?;
        entry.used = clock;
        if !any {
            entry.idle_since = Some(Instant::now());
        }
        if shares_uri {
            return None;
        }
        Self::route(st, &doc.key, Op::Close(doc.uri))
    }

    /// The key's documents, one per URI, queued for its new server.
    fn queue_opens(st: &mut State, key: &Key) {
        let mut seen = HashSet::new();
        let opens: Vec<Op> = st
            .docs
            .values()
            .filter(|d| &d.key == key && seen.insert(d.uri.clone()))
            .map(|d| Op::Open {
                uri: d.uri.clone(),
                language_id: d.language_id,
                version: d.version,
                text: String::clone(&d.text),
            })
            .collect();
        if let Some(entry) = st.servers.get_mut(key) {
            entry.pending.extend(opens);
        }
    }

    /// `op` to send now, in its place, or `None` when it waits for the server or has none.
    fn route(st: &mut State, key: &Key, op: Op) -> Option<Sending> {
        let entry = st.servers.get_mut(key)?;
        let server = entry.server.clone()?;
        if entry.ready && !entry.replaying {
            let turn = entry.turn();
            return Some(Sending {
                server,
                ops: vec![op],
                turn,
            });
        }
        entry.pending.push(op);
        None
    }

    /// The document's server and URI once it has taken its documents, waiting up to `wait`
    /// while it starts; the lock is released before the call.
    fn target(&self, doc_id: &str, wait: Duration) -> Option<(Arc<Server>, String)> {
        let deadline = Instant::now() + wait;
        loop {
            {
                let mut st = lock(&self.state);
                st.clock += 1;
                let clock = st.clock;
                let doc = st.docs.get(doc_id)?;
                let (key, uri) = (doc.key.clone(), doc.uri.clone());
                let entry = st.servers.get_mut(&key)?;
                entry.used = clock;
                let server = entry.server.clone()?;
                if entry.ready && !entry.replaying {
                    return Some((server, uri));
                }
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(WAIT_STEP);
        }
    }

    fn current<'a>(st: &'a mut State, key: &Key, generation: u64) -> Option<&'a mut Entry> {
        st.servers
            .get_mut(key)
            .filter(|e| e.generation == generation && e.server.is_some())
    }
}

impl Inner {
    /// Sends the documents that waited, in order, then lets later messages through.
    fn on_ready(&self, key: &Key, generation: u64) {
        let mut first = true;
        loop {
            let mut emits = Vec::new();
            let sending = {
                let mut st = lock(&self.state);
                let Some(entry) = Self::current(&mut st, key, generation) else {
                    return;
                };
                if first {
                    if entry.status.state == ServerState::Starting {
                        entry.set(ServerState::Ready, None, None, &mut emits);
                    }
                    entry.replaying = true;
                    first = false;
                } else if entry.pending.is_empty() {
                    (entry.ready, entry.replaying) = (true, false);
                    return;
                }
                let ops = std::mem::take(&mut entry.pending);
                let turn = entry.turn();
                entry
                    .server
                    .clone()
                    .map(|server| Sending { server, ops, turn })
            };
            if let Some(sending) = sending {
                sending.send();
            }
            self.emit(emits);
        }
    }

    fn on_progress(&self, key: &Key, generation: u64, percent: Option<u32>, done: bool) {
        let mut emits = Vec::new();
        if let Some(entry) = Self::current(&mut lock(&self.state), key, generation) {
            let ready = entry
                .server
                .as_ref()
                .is_some_and(|s| s.state() == peroun_lsp::server::ServerPhase::Ready);
            if done {
                let state = if ready {
                    ServerState::Ready
                } else {
                    ServerState::Starting
                };
                entry.set(state, None, None, &mut emits);
            } else {
                let before = (entry.status.state == ServerState::Indexing)
                    .then_some(entry.status.progress)
                    .flatten();
                entry.set(ServerState::Indexing, percent.or(before), None, &mut emits);
            }
        }
        self.emit(emits);
    }

    /// A server that ended by itself starts again for its documents, 3 times in 5 minutes.
    fn on_exited(&self, key: &Key, generation: u64, reason: String) {
        let mut emits = Vec::new();
        {
            let mut st = lock(&self.state);
            let closing = st.closing;
            let has_docs = st.docs.values().any(|d| &d.key == key);
            let Some(entry) = Self::current(&mut st, key, generation) else {
                return;
            };
            entry.ended = entry.server.take();
            entry.set(ServerState::Stopped, None, Some(reason), &mut emits);
            let now = Instant::now();
            while entry
                .restarts
                .front()
                .is_some_and(|t| now.saturating_duration_since(*t) >= RESTART_WINDOW)
            {
                entry.restarts.pop_front();
            }
            if has_docs && !closing {
                if entry.restarts.len() < MAX_RESTARTS {
                    entry.restarts.push_back(now);
                    if self.start(&mut st, key, &mut emits).is_some() {
                        Self::queue_opens(&mut st, key);
                    }
                } else {
                    entry.exhausted = true;
                }
            }
        }
        self.emit(emits);
    }

    /// To every open document of the server with that path; for none, dropped.
    fn on_diagnostics(
        &self,
        key: &Key,
        generation: u64,
        uri: &str,
        version: Option<i32>,
        items: Vec<wire::Diagnostic>,
    ) {
        let path = url::Url::parse(uri)
            .ok()
            .and_then(|u| u.to_file_path().ok());
        let real = path.as_ref().and_then(|p| std::fs::canonicalize(p).ok());
        let ids: Vec<String> = {
            let st = lock(&self.state);
            if !st
                .servers
                .get(key)
                .is_some_and(|e| e.generation == generation)
            {
                return;
            }
            st.docs
                .iter()
                .filter(|(_, d)| &d.key == key)
                .filter(|(_, d)| {
                    d.uri == uri || path.as_ref() == Some(&d.path) || real.as_ref() == Some(&d.path)
                })
                .map(|(id, _)| id.clone())
                .collect()
        };
        if ids.is_empty() {
            return;
        }
        let items: Vec<Diagnostic> = items.into_iter().map(diagnostic).collect();
        for doc_id in ids {
            (self.sink)(HubEvent::Diagnostics(DiagnosticsEvent {
                doc_id,
                version,
                items: items.clone(),
            }));
        }
    }
}

type Waiting = (Option<i32>, Vec<wire::Diagnostic>, Instant);

/// A server's events, until it ends; diagnostics for a URI go out at most once per 200 ms, a
/// newer set replacing a waiting one.
fn watch(me: &Weak<Inner>, key: &Key, generation: u64, events: &Receiver<ServerEvent>) {
    let mut sent: HashMap<String, Instant> = HashMap::new();
    let mut waiting: HashMap<String, Waiting> = HashMap::new();
    loop {
        let event = match waiting.values().map(|w| w.2).min() {
            Some(due) => match events.recv_timeout(due.saturating_duration_since(Instant::now())) {
                Ok(event) => Some(event),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match events.recv() {
                Ok(event) => Some(event),
                Err(_) => return,
            },
        };
        let Some(inner) = me.upgrade() else {
            return;
        };
        let now = Instant::now();
        let due: Vec<String> = waiting
            .iter()
            .filter(|(_, w)| w.2 <= now)
            .map(|(uri, _)| uri.clone())
            .collect();
        for uri in due {
            if let Some((version, items, _)) = waiting.remove(&uri) {
                sent.insert(uri.clone(), now);
                inner.on_diagnostics(key, generation, &uri, version, items);
            }
        }
        match event {
            Some(ServerEvent::Diagnostics {
                uri,
                version,
                items,
            }) => {
                let next = sent.get(&uri).map(|t| *t + DIAGNOSTICS_GAP);
                if let Some(w) = waiting.get_mut(&uri) {
                    (w.0, w.1) = (version, items);
                } else if let Some(next) = next.filter(|t| *t > now) {
                    waiting.insert(uri, (version, items, next));
                } else {
                    sent.insert(uri.clone(), now);
                    inner.on_diagnostics(key, generation, &uri, version, items);
                }
            }
            Some(ServerEvent::Progress { percent, done, .. }) => {
                inner.on_progress(key, generation, percent, done);
            }
            Some(ServerEvent::Ready) => inner.on_ready(key, generation),
            Some(ServerEvent::Exited { reason }) => inner.on_exited(key, generation, reason),
            Some(ServerEvent::Log(_)) | None => {}
        }
        sent.retain(|_, t| now.saturating_duration_since(*t) < DIAGNOSTICS_GAP);
    }
}

impl LspHub {
    pub fn new(config: HubConfig, sink: Box<dyn Fn(HubEvent) + Send + Sync>) -> LspHub {
        let settings = Settings::read(&config.settings_file);
        let pathext = config
            .env
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("PATHEXT"))
            .map(|(_, v)| OsString::from(v));
        let mut env = config.env;
        if !env.iter().any(|(k, _)| k.eq_ignore_ascii_case("PATH"))
            && let Some(path) = config.path_var.to_str()
        {
            env.push(("PATH".into(), path.into()));
        }
        let inner = Arc::new_cyclic(|me| Inner {
            me: me.clone(),
            rows: config.rows,
            path_var: config.path_var,
            pathext,
            env,
            settings_file: config.settings_file,
            sink,
            state: Mutex::new(State {
                settings,
                ..State::default()
            }),
        });
        LspHub { inner }
    }

    /// The known folders `set_folder` checks against.
    pub fn set_known(&self, known: &[PathBuf]) {
        let known = known
            .iter()
            .filter_map(|k| std::fs::canonicalize(k).ok())
            .collect();
        lock(&self.inner.state).known = known;
    }

    /// Opens a granted file with its language's server; the folder must be turned on.
    pub fn open(
        &self,
        viewer: &ViewerState,
        known: &[PathBuf],
        id: &str,
        version: i32,
        text: &str,
    ) -> Result<LspDoc, String> {
        let inner = &self.inner;
        self.set_known(known);
        let known = lock(&inner.state).known.clone();
        let doc_id = new_id();
        let place = (text.len() <= MAX_DOCUMENT_BYTES)
            .then(|| inner.place(viewer, &known, id))
            .flatten();
        let Some((place, uri)) = place.and_then(|p| file_uri(&p.path).map(|uri| (p, uri))) else {
            return Ok(LspDoc {
                doc_id,
                status: no_status(),
            });
        };
        let row = &inner.rows[place.row];
        let program = inner.program_for(inner.chosen(row.group).as_deref(), row);
        let (mut emits, mut stopping, mut closing) = (Vec::new(), Vec::new(), None);
        let (opening, status) = {
            let mut st = lock(&inner.state);
            let mut status = status_of(row.group, &place.folder, &place.root, ServerState::Consent);
            status.program = program.as_deref().map(shown);
            if !st.settings.folders.contains(&shown(&place.folder)) {
                return Ok(LspDoc { doc_id, status });
            }
            let Some(program) = program else {
                status.state = ServerState::NotFound;
                status.message = Some(format!("Not found: {}", row.programs.join(", ")));
                return Ok(LspDoc { doc_id, status });
            };
            let earlier = st
                .docs
                .iter()
                .find(|(_, d)| d.view_id == id)
                .map(|(k, _)| k.clone());
            if let Some(earlier) = earlier {
                closing = Inner::forget(&mut st, &earlier);
            }
            let key = (row.group.to_string(), place.root.clone());
            let entry = st.servers.entry(key.clone()).or_insert_with(|| Entry {
                row: place.row,
                folder: place.folder.clone(),
                program: program.clone(),
                server: None,
                ended: None,
                generation: 0,
                status,
                sent: None,
                used: 0,
                idle_since: None,
                restarts: VecDeque::new(),
                exhausted: false,
                ready: false,
                replaying: false,
                pending: Vec::new(),
                line: Arc::default(),
                issued: 0,
            });
            entry.idle_since = None;
            if entry.server.is_none() {
                (entry.program, entry.folder) = (program, place.folder.clone());
            }
            st.docs.insert(
                doc_id.clone(),
                Doc {
                    view_id: id.to_string(),
                    key: key.clone(),
                    uri: uri.clone(),
                    path: place.path.clone(),
                    language_id: place.language_id,
                    text: Arc::new(text.to_string()),
                    version,
                    line: Arc::default(),
                    issued: 0,
                },
            );
            let opening = match inner.ensure(&mut st, &key, &mut emits, &mut stopping) {
                Some((_, false)) => {
                    let op = Op::Open {
                        uri,
                        language_id: place.language_id,
                        version,
                        text: text.to_string(),
                    };
                    Inner::route(&mut st, &key, op)
                }
                _ => None,
            };
            let status = st
                .servers
                .get(&key)
                .map_or_else(no_status, |e| e.status.clone());
            (opening, status)
        };
        for sending in closing.into_iter().chain(opening) {
            sending.send();
        }
        stop_later(stopping);
        inner.emit(emits);
        Ok(LspDoc { doc_id, status })
    }

    /// Applies the changes to the core's copy and forwards them; a version not above the last
    /// one is ignored. The text is rebuilt outside the state lock, in the order the changes came.
    pub fn change(&self, doc_id: &str, version: i32, changes: &[TextChange]) -> ChangeAnswer {
        let inner = &self.inner;
        let turn = match lock(&inner.state).docs.get_mut(doc_id) {
            Some(doc) => doc.turn(),
            None => return ChangeAnswer { resync: false },
        };
        drop(turn.wait());
        let changes: Vec<wire::TextChange> = changes.iter().map(change_to_wire).collect();
        let text = {
            let st = lock(&inner.state);
            match st.docs.get(doc_id) {
                Some(doc) if version > doc.version => Arc::clone(&doc.text),
                _ => return ChangeAnswer { resync: false },
            }
        };
        let next = match applied(&text, &changes) {
            Ok(next) => next,
            Err(Resync) => return ChangeAnswer { resync: true },
        };
        let sending = {
            let mut st = lock(&inner.state);
            let Some(doc) = st
                .docs
                .get_mut(doc_id)
                .filter(|d| Arc::ptr_eq(&d.text, &text))
            else {
                return ChangeAnswer { resync: false };
            };
            if let Some(next) = next {
                doc.text = Arc::new(next);
            }
            doc.version = version;
            let (key, uri) = (doc.key.clone(), doc.uri.clone());
            let op = Op::Change {
                uri,
                version,
                changes,
            };
            Inner::route(&mut st, &key, op)
        };
        drop(turn);
        drop(text);
        let resync = sending.is_some_and(|s| !s.send());
        ChangeAnswer { resync }
    }

    pub fn save(&self, doc_id: &str) {
        let sending = {
            let mut st = lock(&self.inner.state);
            let Some(doc) = st.docs.get(doc_id) else {
                return;
            };
            let (key, op) = (doc.key.clone(), Op::Save(doc.uri.clone()));
            Inner::route(&mut st, &key, op)
        };
        if let Some(sending) = sending {
            sending.send();
        }
    }

    /// Forgets the id; a server left with no documents stops after five idle minutes.
    pub fn close(&self, doc_id: &str) {
        let closing = Inner::forget(&mut lock(&self.inner.state), doc_id);
        if let Some(sending) = closing {
            sending.send();
        }
    }

    pub fn hover(&self, doc_id: &str, at: Position) -> Option<Hover> {
        let (server, uri) = self.inner.target(doc_id, REQUEST_WAIT)?;
        let hover = server.hover(&uri, to_wire(at))?;
        Some(Hover {
            markdown: hover.markdown,
            range: hover.range.map(from_wire),
        })
    }

    /// Targets that are text files; one outside every known folder is granted for reading.
    pub fn definition(
        &self,
        viewer: &ViewerState,
        known: &[PathBuf],
        doc_id: &str,
        at: Position,
    ) -> Vec<Target> {
        let Some((server, uri)) = self.inner.target(doc_id, DEFINITION_WAIT) else {
            return Vec::new();
        };
        let mut targets = Vec::new();
        for location in server.definition(&uri, to_wire(at)) {
            if targets.len() >= wire::MAX_TARGETS {
                break;
            }
            let Some(path) = text_file(&location.uri) else {
                continue;
            };
            let known = inside_known(&path, known);
            if !known && !viewer.grant_read(&path) {
                continue;
            }
            targets.push(Target {
                path: shown(&path),
                range: from_wire(location.range),
                known,
            });
        }
        targets
    }

    pub fn complete(&self, doc_id: &str, at: Position, trigger: Option<&str>) -> CompletionList {
        let list = self
            .inner
            .target(doc_id, REQUEST_WAIT)
            .and_then(|(server, uri)| server.completion(&uri, to_wire(at), trigger));
        let Some(list) = list else {
            return CompletionList::default();
        };
        CompletionList {
            items: list
                .items
                .into_iter()
                .zip(0u32..)
                .map(|(item, index)| completion_item(item, index, false))
                .collect(),
            incomplete: list.incomplete,
        }
    }

    /// The item of the document's last list, with its documentation.
    pub fn resolve(&self, doc_id: &str, index: u32) -> Option<CompletionItem> {
        let (server, uri) = self.inner.target(doc_id, REQUEST_WAIT)?;
        let item = server.resolve(&uri, usize::try_from(index).ok()?)?;
        Some(completion_item(item, index, true))
    }

    /// Starts the document's server again, whatever stopped it.
    pub fn restart(&self, doc_id: &str) -> Result<LspDoc, String> {
        let inner = &self.inner;
        let row = {
            let st = lock(&inner.state);
            let key = &st.docs.get(doc_id).ok_or(NOT_OPEN)?.key;
            st.servers.get(key).ok_or(NOT_OPEN)?.row
        };
        let row = &inner.rows[row];
        let program = inner.program_for(inner.chosen(row.group).as_deref(), row);
        let (mut emits, mut stopping) = (Vec::new(), Vec::new());
        let status = {
            let mut st = lock(&inner.state);
            let key = st.docs.get(doc_id).ok_or(NOT_OPEN)?.key.clone();
            let State {
                settings, servers, ..
            } = &mut *st;
            let entry = servers.get_mut(&key).ok_or(NOT_OPEN)?;
            if !settings.folders.contains(&shown(&entry.folder)) {
                entry.set(ServerState::Consent, None, None, &mut emits);
            } else if let Some(program) = program {
                stopping.extend(entry.server.take());
                (entry.program, entry.exhausted) = (program, false);
                entry.restarts.clear();
                inner.ensure(&mut st, &key, &mut emits, &mut stopping);
            } else {
                entry.set(ServerState::NotFound, None, None, &mut emits);
            }
            st.servers
                .get(&key)
                .map_or_else(no_status, |e| e.status.clone())
        };
        stop_later(stopping);
        inner.emit(emits);
        Ok(LspDoc {
            doc_id: doc_id.to_string(),
            status,
        })
    }

    /// The server's error output and log, kept after it stopped.
    pub fn output(&self, doc_id: &str) -> String {
        let server = {
            let st = lock(&self.inner.state);
            st.docs
                .get(doc_id)
                .and_then(|d| st.servers.get(&d.key))
                .and_then(|e| e.server.as_ref().or(e.ended.as_ref()).cloned())
        };
        server.map(|s| s.output()).unwrap_or_default()
    }

    pub fn folders(&self) -> Vec<String> {
        lock(&self.inner.state).settings.folders.clone()
    }

    /// Turns language features on for a known folder, canonical, or off, stopping its servers.
    pub fn set_folder(&self, folder: &str, on: bool) -> Result<(), String> {
        let inner = &self.inner;
        let (mut emits, mut stopping) = (Vec::new(), Vec::new());
        let written = {
            let mut st = lock(&inner.state);
            if on {
                let real = shown(&check_known(folder, &st.known)?);
                st.settings.folders.retain(|f| *f != real);
                st.settings.folders.push(real);
                st.settings.trim();
            } else {
                let real = std::fs::canonicalize(folder)
                    .map_or_else(|_| folder.to_string(), |p| shown(&p));
                st.settings.folders.retain(|f| *f != real);
                for entry in st.servers.values_mut() {
                    if shown(&entry.folder) == real {
                        stopping.extend(entry.server.take());
                        entry.set(ServerState::Consent, None, None, &mut emits);
                    }
                }
            }
            st.settings.write(&inner.settings_file)
        };
        stop_later(stopping);
        inner.emit(emits);
        written
    }

    /// Keeps an executable file as the group's program, or clears the choice.
    pub fn set_program(&self, group: &str, program: Option<PathBuf>) -> Result<(), String> {
        if !self.inner.rows.iter().any(|r| r.group == group) {
            return Err(NO_LANGUAGE.into());
        }
        let chosen = match program {
            Some(path) if path.is_absolute() && self.inner.runs(&path) => Some(shown(&path)),
            Some(_) => return Err(NOT_A_PROGRAM.into()),
            None => None,
        };
        let mut st = lock(&self.inner.state);
        match chosen {
            Some(path) => st.settings.programs.insert(group.to_string(), path),
            None => st.settings.programs.remove(group),
        };
        st.settings.write(&self.inner.settings_file)
    }

    pub fn languages(&self) -> Vec<LanguageInfo> {
        let chosen = lock(&self.inner.state).settings.programs.clone();
        self.inner
            .rows
            .iter()
            .map(|row| LanguageInfo {
                group: row.group.to_string(),
                name: row.name.to_string(),
                programs: row.programs.iter().map(|p| (*p).to_string()).collect(),
                found: self.inner.found(row).as_deref().map(shown),
                chosen: chosen.get(row.group).cloned(),
                hint: row.hint.to_string(),
            })
            .collect()
    }

    /// Stops servers idle for five minutes and lets restarts older than the window lapse.
    pub fn tick(&self, now: Instant) {
        let mut stopping = Vec::new();
        {
            let mut st = lock(&self.inner.state);
            let State { servers, docs, .. } = &mut *st;
            servers.retain(|key, entry| {
                while entry
                    .restarts
                    .front()
                    .is_some_and(|t| now.saturating_duration_since(*t) >= RESTART_WINDOW)
                {
                    entry.restarts.pop_front();
                }
                if docs.values().any(|d| &d.key == key) {
                    return true;
                }
                let idle = entry
                    .idle_since
                    .is_none_or(|t| now.saturating_duration_since(t) >= IDLE_STOP);
                if idle {
                    stopping.extend(entry.server.take());
                }
                !idle
            });
        }
        stop_later(stopping);
    }

    /// Every server gets `shutdown` at once, so all stop within 3 s, stuck ones included.
    pub fn shutdown_all(&self) {
        let servers: Vec<Arc<Server>> = {
            let mut st = lock(&self.inner.state);
            st.closing = true;
            st.servers
                .values_mut()
                .filter_map(|e| e.server.take())
                .collect()
        };
        stop_all(&servers);
    }
}

/// The app's hub, built on first use with the login shell's environment.
#[derive(Default)]
pub struct LspState {
    hub: OnceLock<Arc<LspHub>>,
}

impl LspState {
    fn hub(&self, app: &AppHandle) -> Arc<LspHub> {
        Arc::clone(self.hub.get_or_init(|| build_hub(app)))
    }

    pub fn shutdown_all(&self) {
        if let Some(hub) = self.hub.get() {
            hub.shutdown_all();
        }
    }
}

fn build_hub(app: &AppHandle) -> Arc<LspHub> {
    let env = peroun_paths::with_login_path(peroun_paths::Env::current(), LOGIN_TIMEOUT);
    let path_var = std::env::join_paths(&env.path).unwrap_or_default();
    let mut vars: Vec<(String, String)> = env
        .vars
        .into_iter()
        .filter(|(k, _)| {
            !k.eq_ignore_ascii_case("PATH") && !peroun_paths::is_nested_session_var(OsStr::new(k))
        })
        .collect();
    if let Some(path) = path_var.to_str() {
        vars.push(("PATH".into(), path.into()));
    }
    let settings_file = app
        .path()
        .app_config_dir()
        .map(|dir| dir.join("editor.json"))
        .unwrap_or_default();
    let events = app.clone();
    let sink = Box::new(move |event: HubEvent| {
        let _ = match event {
            HubEvent::Diagnostics(d) => events.emit_to("main", DIAGNOSTICS_EVENT, d),
            HubEvent::Status(s) => events.emit_to("main", STATUS_EVENT, s),
        };
    });
    let config = HubConfig {
        rows: peroun_lsp::languages::rows(),
        path_var,
        env: vars,
        settings_file,
    };
    let hub = Arc::new(LspHub::new(config, sink));
    let ticker = Arc::downgrade(&hub);
    let spawned = std::thread::Builder::new()
        .name("lsp-idle".into())
        .spawn(move || {
            loop {
                std::thread::sleep(IDLE_CHECK);
                let Some(hub) = ticker.upgrade() else {
                    return;
                };
                hub.tick(Instant::now());
            }
        });
    drop(spawned);
    let quitting = Arc::downgrade(&hub);
    let quit = tauri::plugin::Builder::<tauri::Wry>::new("lsp-quit")
        .on_event(move |_, event| {
            if matches!(event, tauri::RunEvent::Exit)
                && let Some(hub) = quitting.upgrade()
            {
                hub.shutdown_all();
            }
        })
        .build();
    let _ = app.plugin(quit);
    hub
}

async fn on_hub<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppHandle, &LspHub) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.try_state::<LspState>().ok_or(UNAVAILABLE)?;
        let hub = state.hub(&app);
        f(&app, &hub)
    })
    .await
    .map_err(|_| UNAVAILABLE.to_string())?
}

fn viewer(app: &AppHandle) -> Result<tauri::State<'_, ViewerState>, String> {
    app.try_state::<ViewerState>()
        .ok_or_else(|| UNAVAILABLE.to_string())
}

#[tauri::command]
pub async fn lsp_languages(app: AppHandle) -> Result<Vec<LanguageInfo>, String> {
    on_hub(app, |_, hub| Ok(hub.languages())).await
}

#[tauri::command]
pub async fn lsp_folders(app: AppHandle) -> Result<Vec<String>, String> {
    on_hub(app, |_, hub| Ok(hub.folders())).await
}

#[tauri::command]
pub async fn lsp_set_folder(app: AppHandle, folder: String, on: bool) -> Result<(), String> {
    on_hub(app, move |app, hub| {
        hub.set_known(&known_folders(app));
        hub.set_folder(&folder, on)
    })
    .await
}

#[tauri::command]
pub async fn lsp_pick_program(app: AppHandle, group: String) -> Result<Option<String>, String> {
    on_hub(app, move |app, hub| {
        use tauri_plugin_dialog::DialogExt;
        let mut dialog = app.dialog().file().set_title("Choose program…");
        if let Some(window) = app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        let Some(path) = dialog.blocking_pick_file().and_then(|p| p.into_path().ok()) else {
            return Ok(None);
        };
        hub.set_program(&group, Some(path.clone()))?;
        Ok(Some(shown(&path)))
    })
    .await
}

#[tauri::command]
pub async fn lsp_clear_program(app: AppHandle, group: String) -> Result<(), String> {
    on_hub(app, move |_, hub| hub.set_program(&group, None)).await
}

#[tauri::command]
pub async fn lsp_open(
    app: AppHandle,
    id: String,
    version: i32,
    text: String,
) -> Result<LspDoc, String> {
    on_hub(app, move |app, hub| {
        hub.open(&*viewer(app)?, &known_folders(app), &id, version, &text)
    })
    .await
}

#[tauri::command]
pub async fn lsp_change(
    app: AppHandle,
    doc_id: String,
    version: i32,
    changes: Vec<TextChange>,
) -> Result<ChangeAnswer, String> {
    on_hub(
        app,
        move |_, hub| Ok(hub.change(&doc_id, version, &changes)),
    )
    .await
}

#[tauri::command]
pub async fn lsp_save(app: AppHandle, doc_id: String) -> Result<(), String> {
    on_hub(app, move |_, hub| {
        hub.save(&doc_id);
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn lsp_close(app: AppHandle, doc_id: String) -> Result<(), String> {
    if let Some(hub) = app
        .try_state::<LspState>()
        .and_then(|s| s.hub.get().cloned())
    {
        hub.close(&doc_id);
    }
    Ok(())
}

#[tauri::command]
pub async fn lsp_hover(
    app: AppHandle,
    doc_id: String,
    position: Position,
) -> Result<Option<Hover>, String> {
    on_hub(app, move |_, hub| Ok(hub.hover(&doc_id, position))).await
}

#[tauri::command]
pub async fn lsp_definition(
    app: AppHandle,
    doc_id: String,
    position: Position,
) -> Result<Vec<Target>, String> {
    on_hub(app, move |app, hub| {
        Ok(hub.definition(&*viewer(app)?, &known_folders(app), &doc_id, position))
    })
    .await
}

#[tauri::command]
pub async fn lsp_complete(
    app: AppHandle,
    doc_id: String,
    position: Position,
    trigger: Option<String>,
) -> Result<CompletionList, String> {
    on_hub(app, move |_, hub| {
        Ok(hub.complete(&doc_id, position, trigger.as_deref()))
    })
    .await
}

#[tauri::command]
pub async fn lsp_resolve(
    app: AppHandle,
    doc_id: String,
    index: u32,
) -> Result<CompletionItem, String> {
    on_hub(app, move |_, hub| {
        hub.resolve(&doc_id, index)
            .ok_or_else(|| NO_DETAILS.to_string())
    })
    .await
}

#[tauri::command]
pub async fn lsp_restart(app: AppHandle, doc_id: String) -> Result<LspDoc, String> {
    on_hub(app, move |_, hub| hub.restart(&doc_id)).await
}

#[tauri::command]
pub async fn lsp_output(app: AppHandle, doc_id: String) -> Result<String, String> {
    on_hub(app, move |_, hub| Ok(hub.output(&doc_id))).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ResolvedPaths;

    fn leak(text: &str) -> &'static str {
        Box::leak(text.to_string().into_boxed_str())
    }

    fn no_settings() -> Value {
        json!({})
    }

    struct Lab {
        _tmp: tempfile::TempDir,
        base: PathBuf,
        hub: LspHub,
        viewer: ViewerState,
    }

    impl Lab {
        fn new() -> Lab {
            Lab::with_sink(|_| Box::new(|_| {}))
        }

        fn with_sink(sink: impl FnOnce(PathBuf) -> Box<dyn Fn(HubEvent) + Send + Sync>) -> Lab {
            let tmp = tempfile::tempdir().unwrap();
            let base = std::fs::canonicalize(tmp.path()).unwrap();
            let fake =
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/editor/fake-lsp.mjs");
            let scenario = base.join("scenario.json");
            let log = base.join("server.log");
            std::fs::write(&scenario, json!({ "log": shown(&log) }).to_string()).unwrap();
            let args: Vec<&'static str> = vec![
                leak(&shown(&std::fs::canonicalize(fake).unwrap())),
                leak(&shown(&scenario)),
            ];
            let row = Row {
                group: "fake",
                name: "Fake",
                files: &[("fakelang", "fakelang")],
                programs: &["node"],
                args: Box::leak(args.into_boxed_slice()),
                root_markers: &[],
                topmost_root: false,
                hint: "fake-install-command",
                settings: no_settings,
                init_options: no_settings,
            };
            let config = HubConfig {
                rows: vec![row],
                path_var: std::env::var_os("PATH").unwrap_or_default(),
                env: std::env::vars().collect(),
                settings_file: base.join("editor.json"),
            };
            let hub = LspHub::new(config, sink(log));
            Lab {
                _tmp: tmp,
                base,
                hub,
                viewer: ViewerState::default(),
            }
        }

        fn open(&self, text: &str) -> LspDoc {
            let folder = self.base.join("alpha");
            std::fs::create_dir_all(&folder).unwrap();
            let file = folder.join("beta.fakelang");
            std::fs::write(&file, "fake\n").unwrap();
            let known = vec![folder.clone()];
            let (id, _) = self
                .viewer
                .admit(&shown(&file), &ResolvedPaths::new(8), &known)
                .unwrap();
            self.hub.set_known(&known);
            self.hub.set_folder(&shown(&folder), true).unwrap();
            self.hub.open(&self.viewer, &known, &id, 1, text).unwrap()
        }

        fn received(&self, method: &str) -> Vec<Value> {
            std::fs::read_to_string(self.base.join("server.log"))
                .unwrap_or_default()
                .lines()
                .filter_map(|l| serde_json::from_str::<Value>(l).ok())
                .map(|e| e["received"].clone())
                .filter(|m| m["method"] == method)
                .collect()
        }

        fn versions(&self) -> Vec<i64> {
            self.received("textDocument/didChange")
                .iter()
                .filter_map(|m| m["params"]["textDocument"]["version"].as_i64())
                .collect()
        }
    }

    fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(15);
        while !done() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    #[test]
    fn waiting_documents_are_sent_before_the_ready_event() {
        let seen = Arc::new(Mutex::new(None));
        let record = Arc::clone(&seen);
        let lab = Lab::with_sink(move |log| {
            Box::new(move |event| {
                let HubEvent::Status(status) = event else {
                    return;
                };
                if status.state != ServerState::Ready || record.lock().unwrap().is_some() {
                    return;
                }
                let deadline = Instant::now() + Duration::from_secs(3);
                let opened = loop {
                    let text = std::fs::read_to_string(&log).unwrap_or_default();
                    if text.contains("textDocument/didOpen") {
                        break true;
                    }
                    if Instant::now() > deadline {
                        break false;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                };
                *record.lock().unwrap() = Some(opened);
            })
        });
        lab.open("");
        wait_until("the ready event", || seen.lock().unwrap().is_some());
        assert_eq!(
            *seen.lock().unwrap(),
            Some(true),
            "the open waited for the sink"
        );
    }

    #[test]
    fn turns_send_in_the_order_they_were_taken() {
        let line = Arc::new(Line::default());
        let first = Turn {
            line: Arc::clone(&line),
            ticket: 0,
        };
        let second = Turn {
            line: Arc::clone(&line),
            ticket: 1,
        };
        let order = Arc::new(Mutex::new(Vec::new()));
        let later = Arc::clone(&order);
        let waiter = std::thread::spawn(move || {
            drop(second.wait());
            later.lock().unwrap().push(1);
            drop(second);
        });
        std::thread::sleep(Duration::from_millis(100));
        assert!(order.lock().unwrap().is_empty(), "the second went first");
        order.lock().unwrap().push(0);
        drop(first);
        waiter.join().unwrap();
        assert_eq!(*order.lock().unwrap(), vec![0, 1]);
    }

    fn at(line: u32, character: u32) -> Position {
        Position { line, character }
    }

    #[test]
    fn a_thousand_changes_on_a_large_document_apply_in_one_pass() {
        let lab = Lab::new();
        let line = "x".repeat(9_000);
        let text = format!("{line}\n").repeat(1_000);
        let doc = lab.open(&text).doc_id;
        let changes: Vec<TextChange> = (0..1_000)
            .rev()
            .map(|n| TextChange {
                range: Some(Range {
                    start: at(n, 10),
                    end: at(n, 20),
                }),
                text: "yy".into(),
            })
            .collect();
        let began = Instant::now();
        let answer = lab.hub.change(&doc, 2, &changes);
        let took = began.elapsed();
        assert!(!answer.resync);
        assert!(took < Duration::from_secs(2), "{took:?}");
        let st = lock(&lab.hub.inner.state);
        let kept = &st.docs[&doc];
        assert_eq!((kept.version, kept.text.len()), (2, text.len() - 8_000));
        drop(st);
        let more: Vec<TextChange> = (0..1_001).map(|_| changes[0].clone()).collect();
        assert!(lab.hub.change(&doc, 3, &more).resync);
    }

    #[test]
    fn concurrent_changes_reach_the_server_in_order() {
        let lab = Lab::new();
        let doc = lab.open("").doc_id;
        wait_until("the open", || {
            !lab.received("textDocument/didOpen").is_empty()
        });
        let edit = TextChange {
            range: Some(Range {
                start: Position {
                    line: 0,
                    character: 0,
                },
                end: Position {
                    line: 0,
                    character: 0,
                },
            }),
            text: "x".into(),
        };
        let next = std::sync::atomic::AtomicI32::new(2);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..100 {
                        let version = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        let answer = lab.hub.change(&doc, version, std::slice::from_ref(&edit));
                        assert!(!answer.resync, "version {version} asked for a resync");
                    }
                });
            }
        });
        lab.hub.change(&doc, 10_000, std::slice::from_ref(&edit));
        wait_until("the last change", || lab.versions().last() == Some(&10_000));
        let versions = lab.versions();
        assert!(
            versions.windows(2).all(|w| w[0] < w[1]),
            "changes reached the server out of order: {versions:?}"
        );
        lab.hub.shutdown_all();
    }

    #[test]
    fn text_over_the_document_limit_starts_nothing() {
        let lab = Lab::new();
        let doc = lab.open(&"x".repeat(MAX_DOCUMENT_BYTES + 1));
        assert_eq!(doc.status.state, ServerState::None);
        std::thread::sleep(Duration::from_millis(300));
        assert!(!lab.base.join("server.log").exists(), "a server started");
    }

    #[cfg(unix)]
    #[test]
    fn a_fifo_target_is_refused_without_waiting() {
        let tmp = tempfile::tempdir().unwrap();
        let fifo = std::fs::canonicalize(tmp.path()).unwrap().join("fake.cs");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success());
        let uri = url::Url::from_file_path(&fifo).unwrap().to_string();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || tx.send(text_file(&uri)));
        let answer = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("the check waited");
        assert_eq!(answer, None);
    }

    #[test]
    fn pathext_names_runnable_files() {
        let list = Some(OsStr::new(".COM;.EXE;.BAT;.CMD"));
        assert!(runs_by_extension(Path::new("C:/fake/server.exe"), list));
        assert!(runs_by_extension(Path::new("C:/fake/server.Cmd"), list));
        assert!(!runs_by_extension(Path::new("C:/fake/notes.txt"), list));
        assert!(!runs_by_extension(Path::new("C:/fake/server"), list));
        assert!(runs_by_extension(Path::new("C:/fake/server.bat"), None));
        assert!(!runs_by_extension(Path::new("C:/fake/server.ps1"), None));
    }

    #[test]
    fn language_lookups_never_pin_viewer_ids() {
        let lab = Lab::new();
        let folder = lab.base.join("alpha");
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("beta.fakelang");
        std::fs::write(&file, "fake\n").unwrap();
        let (known, links) = (vec![folder.clone()], ResolvedPaths::new(8));
        for _ in 0..300 {
            let (id, _) = lab.viewer.admit(&shown(&file), &links, &known).unwrap();
            let place = lab.hub.inner.place(&lab.viewer, &known, &id).unwrap();
            assert_eq!(place.path, file);
        }
        assert!(lab.viewer.admit(&shown(&file), &links, &known).is_ok());
    }
}
