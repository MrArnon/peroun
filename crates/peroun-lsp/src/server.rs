//! One language server process: its pipes, its threads and the documents it holds.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{BufReader, Read};
use std::path::PathBuf;
use std::process::{ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use process_wrap::std::{ChildWrapper, CommandWrap};
use serde::Deserialize;
use serde::Serialize;
use serde::de::IgnoredAny;
use serde_json::value::RawValue;
use serde_json::{Value, json};

use crate::documents::{Document, Resync};
use crate::framing::{self, FrameError};
use crate::types::{
    Capped, CappedVec, Completion, Completions, Diagnostic, Hover, Incoming, Location,
    MAX_LOG_CHARS, MAX_NAME_CHARS, Position, TextChange, completion_list, diagnostics_from,
    hover_from, incoming_from, locations_from, pulled_from, resolved_from, tie_to,
};

pub const STDERR_RING_BYTES: usize = 262_144;
pub const WRITE_QUEUE_BYTES: usize = 33_554_432;

const LOG_LINES: usize = 200;
const HOVER_TIMEOUT: Duration = Duration::from_secs(5);
const COMPLETION_TIMEOUT: Duration = Duration::from_secs(5);
const RESOLVE_TIMEOUT: Duration = Duration::from_secs(5);
const DEFINITION_TIMEOUT: Duration = Duration::from_secs(10);
const PULL_TIMEOUT: Duration = Duration::from_secs(10);
const PULL_DELAY: Duration = Duration::from_millis(300);
const EXIT_AFTER: Duration = Duration::from_secs(1);
const KILL_AFTER: Duration = Duration::from_secs(2);
const REAP_WAIT: Duration = Duration::from_secs(2);
const TICK: Duration = Duration::from_millis(20);

const DID_NOT_START: &str = "The language server did not start";
const STOPPED_READING: &str = "The language server stopped reading";
const TOO_LARGE: &str = "The language server sent a message too large";
const MALFORMED: &str = "The language server sent a malformed message";

pub struct ServerConfig {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub root: PathBuf,
    /// The full environment.
    pub env: Vec<(String, String)>,
    pub settings: Value,
    pub init_options: Value,
    /// 30 s in the hub; tests pass a short one.
    pub init_timeout: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerEvent {
    Diagnostics {
        uri: String,
        version: Option<i32>,
        items: Vec<Diagnostic>,
    },
    Progress {
        title: Option<String>,
        percent: Option<u32>,
        done: bool,
    },
    Log(String),
    Ready,
    Exited {
        reason: String,
    },
}

/// Where a server's events go. A bounded channel holds the reader back while it is full, so
/// decoded messages never pile up beyond its bound.
#[derive(Clone)]
pub enum Events {
    Unbounded(Sender<ServerEvent>),
    Bounded(SyncSender<ServerEvent>),
}

impl From<Sender<ServerEvent>> for Events {
    fn from(tx: Sender<ServerEvent>) -> Events {
        Events::Unbounded(tx)
    }
}

impl From<SyncSender<ServerEvent>> for Events {
    fn from(tx: SyncSender<ServerEvent>) -> Events {
        Events::Bounded(tx)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerPhase {
    Starting,
    Ready,
    Stopped,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Hover,
    Definition,
    Completion,
    Resolve,
    Pull,
}

/// `None` for an error answer; a dropped sender answers `None` too.
type Answer = Option<Box<RawValue>>;

enum Waiter {
    Reply(Sender<Answer>),
    Pull {
        uri: String,
        version: i32,
        deadline: Instant,
    },
}

struct Doc {
    document: Document,
    /// Whether the server has had `didOpen`; documents opened while starting wait.
    announced: bool,
    /// The raw items of the last completion list, for `completionItem/resolve`, and where it
    /// was asked for.
    completion: Vec<Option<Box<RawValue>>>,
    completion_at: Position,
    pull_at: Option<Instant>,
}

#[derive(Default)]
struct Caps {
    /// 0 none, 1 whole text, 2 incremental.
    sync: u8,
    include_text: bool,
    pull: bool,
}

#[derive(Default)]
struct Queue {
    messages: VecDeque<Vec<u8>>,
    bytes: usize,
    closed: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Shared {
    phase: Mutex<ServerPhase>,
    child: Mutex<Box<dyn ChildWrapper>>,
    queue: Mutex<Queue>,
    queued: Condvar,
    pending: Mutex<HashMap<u64, Waiter>>,
    latest: Mutex<HashMap<(Kind, String), u64>>,
    docs: Mutex<HashMap<String, Doc>>,
    caps: Mutex<Caps>,
    progress: Mutex<HashSet<String>>,
    stderr: Mutex<VecDeque<u8>>,
    log: Mutex<VecDeque<String>>,
    events: Mutex<Events>,
    /// When `shutdown` was queued, and its answer.
    shutdown: Mutex<Option<(Instant, Option<Receiver<Answer>>)>>,
    next_id: AtomicU64,
    stopped: AtomicBool,
    /// Set once the owner stops the server, so its end is not reported.
    quiet: AtomicBool,
    settings: Value,
    root_uri: String,
    root_name: String,
}

/// One outgoing message; `params` is any serialisable value, a raw one included.
#[derive(Serialize)]
struct Outgoing<'a, P: Serialize> {
    jsonrpc: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<u64>,
    method: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<P>,
}

#[derive(Serialize)]
struct Reply<'a> {
    jsonrpc: &'static str,
    id: &'a RawValue,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Value>,
}

impl Shared {
    fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    fn phase(&self) -> ServerPhase {
        *lock(&self.phase)
    }

    fn event(&self, event: ServerEvent) {
        let events = lock(&self.events).clone();
        let _ = match events {
            Events::Unbounded(tx) => tx.send(event),
            Events::Bounded(tx) => tx.send(event),
        };
    }

    /// Never waits: the thread that stops a server may be the one that reads its events.
    fn last_event(&self, event: ServerEvent) {
        let events = lock(&self.events).clone();
        match events {
            Events::Unbounded(tx) => drop(tx.send(event)),
            Events::Bounded(tx) => {
                if let Err(TrySendError::Full(event)) = tx.try_send(event) {
                    let spawned = std::thread::Builder::new()
                        .name("lsp-exited".into())
                        .spawn(move || drop(tx.send(event)));
                    drop(spawned);
                }
            }
        }
    }

    fn note(&self, line: String) {
        let mut log = lock(&self.log);
        if log.len() == LOG_LINES {
            log.pop_front();
        }
        log.push_back(line);
    }

    /// Queues one message for the writer thread; past the queue's bound the server is stopped.
    fn push(&self, body: Vec<u8>) {
        let overflow = {
            let mut queue = lock(&self.queue);
            if queue.closed {
                return;
            }
            if queue.bytes + body.len() > WRITE_QUEUE_BYTES {
                true
            } else {
                queue.bytes += body.len();
                queue.messages.push_back(body);
                self.queued.notify_one();
                false
            }
        };
        if overflow {
            self.stop(STOPPED_READING);
        }
    }

    fn send<P: Serialize>(&self, id: Option<u64>, method: &str, params: Option<P>) {
        let message = Outgoing {
            jsonrpc: "2.0",
            id,
            method,
            params,
        };
        if let Ok(body) = serde_json::to_vec(&message) {
            self.push(body);
        }
    }

    fn notify(&self, method: &str, params: Value) {
        self.send(None, method, Some(params));
    }

    /// Echoes the server's id as it came; the decoder only lets small ids through.
    fn reply(&self, id: &RawValue, result: Result<Value, (i64, &str)>) {
        let (result, error) = match result {
            Ok(value) => (Some(value), None),
            Err((code, text)) => (None, Some(json!({ "code": code, "message": text }))),
        };
        let message = Reply {
            jsonrpc: "2.0",
            id,
            result,
            error,
        };
        if let Ok(body) = serde_json::to_vec(&message) {
            self.push(body);
        }
    }

    fn next_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::SeqCst)
    }

    fn cancel(&self, id: u64) {
        self.notify("$/cancelRequest", json!({ "id": id }));
    }

    /// Records `id` as the newest request of its kind for the document and cancels the older one.
    fn supersede(&self, kind: Kind, uri: &str, id: u64) {
        let older = lock(&self.latest).insert((kind, uri.to_string()), id);
        if let Some(older) = older
            && lock(&self.pending).remove(&older).is_some()
        {
            self.cancel(older);
        }
    }

    fn forget(&self, kind: Kind, uri: &str, id: u64) {
        let mut latest = lock(&self.latest);
        let key = (kind, uri.to_string());
        if latest.get(&key) == Some(&id) {
            latest.remove(&key);
        }
    }
}

impl Shared {
    /// Sends a request and waits for its answer by its own clock; `None` on a time-out, an error
    /// answer, a newer request of the same kind, or the server stopping.
    fn request<P: Serialize>(
        &self,
        kind: Option<(Kind, &str)>,
        method: &str,
        params: P,
        timeout: Duration,
    ) -> Option<Box<RawValue>> {
        if self.phase() != ServerPhase::Ready {
            return None;
        }
        let id = self.next_id();
        let (tx, rx) = mpsc::channel();
        lock(&self.pending).insert(id, Waiter::Reply(tx));
        if let Some((kind, uri)) = kind {
            self.supersede(kind, uri, id);
        }
        self.send(Some(id), method, Some(params));
        let answer = rx.recv_timeout(timeout);
        let waiting = lock(&self.pending).remove(&id).is_some();
        if waiting && matches!(answer, Err(RecvTimeoutError::Timeout)) {
            self.cancel(id);
        }
        if let Some((kind, uri)) = kind {
            self.forget(kind, uri, id);
        }
        answer.ok().flatten()
    }

    /// Stops the server once: the queue is dropped, the process group killed, every waiting
    /// request answers `None`, and `Exited` is sent unless the owner stopped it.
    fn stop(&self, reason: &str) {
        if self.stopped.swap(true, Ordering::SeqCst) {
            return;
        }
        *lock(&self.phase) = ServerPhase::Stopped;
        {
            let mut queue = lock(&self.queue);
            queue.closed = true;
            queue.messages.clear();
            queue.bytes = 0;
        }
        self.queued.notify_all();
        self.kill();
        lock(&self.pending).clear();
        if !self.quiet.load(Ordering::SeqCst) {
            self.note(reason.to_string());
            self.last_event(ServerEvent::Exited {
                reason: reason.to_string(),
            });
        }
    }

    /// Kills the whole process group (the job object on Windows).
    fn kill(&self) {
        let _ = lock(&self.child).start_kill();
    }

    /// Whether the server process itself has ended, reaping it if so.
    fn ended(&self) -> Option<Option<ExitStatus>> {
        match lock(&self.child).inner_mut().try_wait() {
            Ok(Some(status)) => Some(Some(status)),
            Ok(None) => None,
            Err(_) => Some(None),
        }
    }

    /// Waits for the process to end after its output closed, killing it if it lingers.
    fn reap(&self) -> Option<ExitStatus> {
        let mut deadline = Instant::now() + REAP_WAIT;
        let mut killed = false;
        loop {
            if let Some(status) = self.ended() {
                return status;
            }
            if Instant::now() >= deadline {
                if killed {
                    return None;
                }
                self.kill();
                killed = true;
                deadline = Instant::now() + REAP_WAIT;
            }
            std::thread::sleep(TICK);
        }
    }
}

fn ended_reason(status: Option<ExitStatus>) -> String {
    match status.and_then(|s| s.code()) {
        Some(code) => format!("The language server ended with exit code {code}"),
        None => "The language server ended".to_string(),
    }
}

fn write_loop(shared: &Shared, mut stdin: ChildStdin) {
    loop {
        let body = {
            let mut queue = lock(&shared.queue);
            loop {
                if let Some(body) = queue.messages.pop_front() {
                    queue.bytes -= body.len();
                    break body;
                }
                if queue.closed {
                    return;
                }
                queue = shared
                    .queued
                    .wait(queue)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        };
        if framing::write_message(&mut stdin, &body).is_err() {
            return;
        }
    }
}

fn read_loop(shared: &Shared, stdout: ChildStdout) {
    let mut reader = BufReader::with_capacity(1 << 16, stdout);
    let refused = loop {
        match framing::read_message(&mut reader) {
            Ok(body) => shared.handle(&body),
            Err(FrameError::TooLarge) => break Some(TOO_LARGE),
            Err(FrameError::Malformed) => break Some(MALFORMED),
            Err(FrameError::Closed | FrameError::Io(_)) => break None,
        }
    };
    if let Some(reason) = refused {
        shared.stop(reason);
    }
    let status = shared.reap();
    shared.stop(&ended_reason(status));
}

fn stderr_loop(shared: &Shared, mut stderr: impl Read) {
    let mut buf = [0u8; 8_192];
    loop {
        let n = match stderr.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        let mut ring = lock(&shared.stderr);
        ring.extend(&buf[..n]);
        let over = ring.len().saturating_sub(STDERR_RING_BYTES);
        ring.drain(..over);
    }
}

#[derive(Deserialize)]
struct ConfigItem {
    #[serde(default)]
    section: Option<Capped<MAX_NAME_CHARS>>,
}

#[derive(Deserialize)]
struct ConfigParams {
    items: CappedVec<ConfigItem, 100>,
}

#[derive(Deserialize)]
struct MessageParams {
    message: Capped<MAX_LOG_CHARS>,
}

#[derive(Deserialize)]
struct ProgressValue {
    kind: Capped<MAX_NAME_CHARS>,
    #[serde(default)]
    title: Option<Capped<MAX_LOG_CHARS>>,
    #[serde(default)]
    percentage: Option<f64>,
}

#[derive(Deserialize)]
struct ProgressParams {
    token: Box<RawValue>,
    value: ProgressValue,
}

/// The settings at a dotted section: `python.analysis` is `settings["python"]["analysis"]`.
fn section(settings: &Value, path: Option<&str>) -> Value {
    let Some(path) = path.filter(|p| !p.is_empty()) else {
        return settings.clone();
    };
    path.split('.')
        .try_fold(settings, |value, key| value.get(key))
        .cloned()
        .unwrap_or(Value::Null)
}

fn decode<'a, T: Deserialize<'a>>(params: Option<&'a RawValue>) -> Option<T> {
    serde_json::from_str(params?.get()).ok()
}

impl Shared {
    fn handle(&self, body: &[u8]) {
        let Some(message) = incoming_from(body) else {
            self.note("Dropped a message that did not decode".to_string());
            return;
        };
        match message {
            Incoming::Response { id, result } => self.answered(id, result),
            Incoming::Request { id, method, params } => self.asked(&id, &method, params.as_deref()),
            Incoming::Notification { method, params } => self.told(&method, params.as_deref()),
        }
    }

    fn answered(&self, id: Option<u64>, result: Option<Box<RawValue>>) {
        let Some(id) = id else { return };
        let Some(waiter) = lock(&self.pending).remove(&id) else {
            return;
        };
        match waiter {
            Waiter::Reply(tx) => {
                let _ = tx.send(result);
            }
            Waiter::Pull { uri, version, .. } => {
                self.forget(Kind::Pull, &uri, id);
                let items = result
                    .as_deref()
                    .and_then(|raw| pulled_from(raw.get().as_bytes()));
                if let Some(items) = items
                    && lock(&self.docs).contains_key(&uri)
                {
                    self.event(ServerEvent::Diagnostics {
                        uri,
                        version: Some(version),
                        items,
                    });
                }
            }
        }
    }
}

impl Shared {
    fn folders(&self) -> Value {
        json!([{ "uri": self.root_uri, "name": self.root_name }])
    }

    /// Fixed answers to the server's requests; Peroun never runs what a server names.
    fn asked(&self, id: &RawValue, method: &str, params: Option<&RawValue>) {
        let answer = match method {
            "workspace/configuration" => match decode::<ConfigParams>(params) {
                Some(config) => Ok(Value::Array(
                    config
                        .items
                        .items
                        .iter()
                        .map(|item| {
                            section(&self.settings, item.section.as_ref().map(|s| s.0.as_str()))
                        })
                        .collect(),
                )),
                None => Err((-32602, "Invalid params")),
            },
            "client/registerCapability"
            | "client/unregisterCapability"
            | "window/workDoneProgress/create"
            | "workspace/diagnostic/refresh" => Ok(Value::Null),
            "window/showMessageRequest" => {
                if let Some(shown) = decode::<MessageParams>(params) {
                    self.note(shown.message.0);
                }
                Ok(Value::Null)
            }
            "workspace/applyEdit" => Ok(json!({ "applied": false })),
            "workspace/workspaceFolders" => Ok(self.folders()),
            _ => Err((-32601, "Method not found")),
        };
        self.reply(id, answer);
        if method == "workspace/diagnostic/refresh" {
            self.pull_all();
        }
    }

    fn told(&self, method: &str, params: Option<&RawValue>) {
        match method {
            "textDocument/publishDiagnostics" => {
                let decoded = params.and_then(|raw| diagnostics_from(raw.get().as_bytes()));
                match decoded {
                    Some((uri, version, items)) => self.event(ServerEvent::Diagnostics {
                        uri,
                        version,
                        items,
                    }),
                    None => self.note("Dropped diagnostics that did not decode".to_string()),
                }
            }
            "$/progress" => {
                if let Some(progress) = decode::<ProgressParams>(params) {
                    self.progressed(progress);
                }
            }
            "window/logMessage" | "window/showMessage" => {
                if let Some(logged) = decode::<MessageParams>(params) {
                    self.note(logged.message.0.clone());
                    self.event(ServerEvent::Log(logged.message.0));
                }
            }
            _ => {}
        }
    }

    fn progressed(&self, progress: ProgressParams) {
        let token = progress.token.get().to_string();
        let value = progress.value;
        let done = value.kind.0 == "end";
        let ended = match value.kind.0.as_str() {
            "begin" => {
                let mut begun = lock(&self.progress);
                if token.len() <= 256 && begun.len() < 1_000 {
                    begun.insert(token);
                }
                false
            }
            "end" => lock(&self.progress).remove(&token),
            _ => false,
        };
        let percent = value
            .percentage
            .filter(|p| p.is_finite())
            .map(|p| p.clamp(0.0, 100.0) as u32);
        self.event(ServerEvent::Progress {
            title: value.title.map(|t| t.0),
            percent,
            done,
        });
        if ended {
            self.pull_soon();
        }
    }
}

fn text_document(uri: &str) -> Value {
    json!({ "textDocument": { "uri": uri } })
}

impl Shared {
    /// Asks a server that offers pulled diagnostics for one document's; a newer pull cancels
    /// the older.
    fn pull(&self, uri: &str) {
        if !lock(&self.caps).pull || self.phase() != ServerPhase::Ready {
            return;
        }
        let Some(version) = lock(&self.docs).get(uri).map(|d| d.document.version) else {
            return;
        };
        let id = self.next_id();
        let waiter = Waiter::Pull {
            uri: uri.to_string(),
            version,
            deadline: Instant::now() + PULL_TIMEOUT,
        };
        lock(&self.pending).insert(id, waiter);
        self.supersede(Kind::Pull, uri, id);
        self.send(
            Some(id),
            "textDocument/diagnostic",
            Some(text_document(uri)),
        );
    }

    /// Pulls every open document 300 ms from now, unless one is already due; progress that
    /// ends many times in a row costs one pull each.
    fn pull_soon(&self) {
        let at = Instant::now() + PULL_DELAY;
        for doc in lock(&self.docs).values_mut().filter(|d| d.announced) {
            doc.pull_at.get_or_insert(at);
        }
    }

    fn pull_all(&self) {
        let uris: Vec<String> = lock(&self.docs)
            .iter()
            .filter(|(_, doc)| doc.announced)
            .map(|(uri, _)| uri.clone())
            .collect();
        for uri in uris {
            self.pull(&uri);
        }
    }

    /// Sends the pulls whose 300 ms after a change have passed, and drops pulls past their time.
    fn tick(&self) {
        let now = Instant::now();
        let due: Vec<String> = lock(&self.docs)
            .iter_mut()
            .filter(|(_, doc)| doc.pull_at.is_some_and(|at| at <= now))
            .map(|(uri, doc)| {
                doc.pull_at = None;
                uri.clone()
            })
            .collect();
        for uri in due {
            self.pull(&uri);
        }
        let expired: Vec<(u64, String)> = {
            let mut pending = lock(&self.pending);
            let ids: Vec<(u64, String)> = pending
                .iter()
                .filter_map(|(id, waiter)| match waiter {
                    Waiter::Pull { uri, deadline, .. } if *deadline <= now => {
                        Some((*id, uri.clone()))
                    }
                    _ => None,
                })
                .collect();
            for (id, _) in &ids {
                pending.remove(id);
            }
            ids
        };
        for (id, uri) in expired {
            self.forget(Kind::Pull, &uri, id);
            self.cancel(id);
        }
    }

    fn did_open(&self, uri: &str, doc: &Doc) {
        let document = &doc.document;
        self.notify(
            "textDocument/didOpen",
            json!({ "textDocument": { "uri": uri, "languageId": document.language_id,
                "version": document.version, "text": document.text } }),
        );
    }
}

fn client_capabilities() -> Value {
    json!({
        "general": { "positionEncodings": ["utf-16"] },
        "textDocument": {
            "synchronization": { "didSave": true, "willSave": false, "willSaveWaitUntil": false },
            "hover": { "contentFormat": ["markdown", "plaintext"] },
            "definition": { "linkSupport": true },
            "completion": { "completionItem": { "snippetSupport": true,
                "documentationFormat": ["markdown", "plaintext"],
                "resolveSupport": { "properties": ["documentation", "detail"] } } },
            "publishDiagnostics": {},
            "diagnostic": { "dynamicRegistration": false, "relatedDocumentSupport": false },
        },
        "window": { "workDoneProgress": true },
        "workspace": { "configuration": true, "workspaceFolders": true,
            "diagnostics": { "refreshSupport": true } },
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerCaps {
    #[serde(default)]
    text_document_sync: Option<Box<RawValue>>,
    #[serde(default)]
    diagnostic_provider: Option<IgnoredAny>,
}

#[derive(Deserialize)]
struct InitResult {
    capabilities: ServerCaps,
}

#[derive(Deserialize)]
struct SyncOptions {
    #[serde(default)]
    change: Option<u8>,
    #[serde(default)]
    save: Option<Box<RawValue>>,
}

#[derive(Deserialize)]
struct SaveOptions {
    #[serde(default, rename = "includeText")]
    include_text: bool,
}

fn caps_from(raw: &RawValue) -> Caps {
    let Ok(init) = serde_json::from_str::<InitResult>(raw.get()) else {
        return Caps::default();
    };
    let mut caps = Caps {
        pull: init.capabilities.diagnostic_provider.is_some(),
        ..Caps::default()
    };
    if let Some(sync) = init.capabilities.text_document_sync {
        if let Ok(kind) = serde_json::from_str::<u8>(sync.get()) {
            caps.sync = kind;
        } else if let Ok(options) = serde_json::from_str::<SyncOptions>(sync.get()) {
            caps.sync = options.change.unwrap_or(0);
            caps.include_text = options
                .save
                .and_then(|save| serde_json::from_str::<SaveOptions>(save.get()).ok())
                .is_some_and(|save| save.include_text);
        }
    }
    caps
}

/// The server thread: `initialize`, then `initialized` and the settings, then the timers.
fn start_up(shared: &Shared, init_options: Value, timeout: Duration) {
    let id = shared.next_id();
    let (tx, rx) = mpsc::channel();
    lock(&shared.pending).insert(id, Waiter::Reply(tx));
    let params = json!({
        "processId": std::process::id(),
        "clientInfo": { "name": "Peroun", "version": env!("CARGO_PKG_VERSION") },
        "rootUri": shared.root_uri,
        "workspaceFolders": shared.folders(),
        "capabilities": client_capabilities(),
        "initializationOptions": init_options,
    });
    shared.send(Some(id), "initialize", Some(params));
    let result = match rx.recv_timeout(timeout) {
        Ok(Some(result)) => result,
        Ok(None) | Err(RecvTimeoutError::Timeout) => {
            lock(&shared.pending).remove(&id);
            shared.stop(DID_NOT_START);
            return;
        }
        Err(RecvTimeoutError::Disconnected) => return,
    };
    *lock(&shared.caps) = caps_from(&result);
    shared.notify("initialized", json!({}));
    shared.notify(
        "workspace/didChangeConfiguration",
        json!({ "settings": shared.settings }),
    );
    let opened: Vec<String> = {
        let mut docs = lock(&shared.docs);
        {
            let mut phase = lock(&shared.phase);
            if *phase == ServerPhase::Stopped {
                return;
            }
            *phase = ServerPhase::Ready;
        }
        docs.iter_mut()
            .filter(|(_, doc)| !doc.announced)
            .map(|(uri, doc)| {
                shared.did_open(uri, doc);
                doc.announced = true;
                uri.clone()
            })
            .collect()
    };
    for uri in opened {
        shared.pull(&uri);
    }
    shared.event(ServerEvent::Ready);
    while !shared.is_stopped() {
        shared.tick();
        std::thread::sleep(TICK);
    }
}

/// A running language server; dropping it kills it without waiting.
pub struct Server {
    shared: Arc<Shared>,
}

#[cfg(unix)]
fn spawn(command: Command) -> std::io::Result<Box<dyn ChildWrapper>> {
    let mut wrap = CommandWrap::from(command);
    wrap.wrap(process_wrap::std::ProcessGroup::leader());
    wrap.spawn()
}

#[cfg(windows)]
fn spawn(command: Command) -> std::io::Result<Box<dyn ChildWrapper>> {
    use std::os::windows::process::CommandExt;
    const CREATE_SUSPENDED: u32 = 0x0000_0004;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut wrap = CommandWrap::from(command);
    wrap.wrap(process_wrap::std::JobObject);
    wrap.spawn_with(|command| {
        command.creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW);
        command.spawn()
    })
}

fn thread(
    name: &str,
    shared: &Arc<Shared>,
    body: impl FnOnce(&Shared) + Send + 'static,
) -> Result<(), String> {
    let shared = Arc::clone(shared);
    std::thread::Builder::new()
        .name(name.to_string())
        .spawn(move || body(&shared))
        .map(drop)
        .map_err(|e| format!("The language server could not start: {e}"))
}

impl Server {
    /// Starts the server and returns at once, `Starting`; `Ready` or `Exited` follows as an event.
    pub fn start(config: ServerConfig, events: impl Into<Events>) -> Result<Server, String> {
        let root = url::Url::from_file_path(&config.root)
            .map_err(|()| "The language server's folder is not a local path".to_string())?;
        let root_name = config
            .root
            .file_name()
            .map_or_else(|| root.to_string(), |n| n.to_string_lossy().into_owned());
        let mut command = Command::new(&config.program);
        command
            .args(&config.args)
            .current_dir(&config.root)
            .env_clear()
            .envs(config.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child =
            spawn(command).map_err(|e| format!("The language server could not start: {e}"))?;
        let pipes = (
            child.stdin().take(),
            child.stdout().take(),
            child.stderr().take(),
        );
        let (Some(stdin), Some(stdout), Some(stderr)) = pipes else {
            let _ = child.start_kill();
            return Err("The language server could not start: no pipes".to_string());
        };
        let shared = Arc::new(Shared {
            phase: Mutex::new(ServerPhase::Starting),
            child: Mutex::new(child),
            queue: Mutex::new(Queue::default()),
            queued: Condvar::new(),
            pending: Mutex::new(HashMap::new()),
            latest: Mutex::new(HashMap::new()),
            docs: Mutex::new(HashMap::new()),
            caps: Mutex::new(Caps::default()),
            progress: Mutex::new(HashSet::new()),
            stderr: Mutex::new(VecDeque::new()),
            log: Mutex::new(VecDeque::new()),
            events: Mutex::new(events.into()),
            shutdown: Mutex::new(None),
            next_id: AtomicU64::new(1),
            stopped: AtomicBool::new(false),
            quiet: AtomicBool::new(false),
            settings: config.settings,
            root_uri: root.to_string(),
            root_name,
        });
        let server = Server {
            shared: Arc::clone(&shared),
        };
        let (init_options, timeout) = (config.init_options, config.init_timeout);
        thread("lsp-writer", &shared, move |s| write_loop(s, stdin))?;
        thread("lsp-reader", &shared, move |s| read_loop(s, stdout))?;
        thread("lsp-stderr", &shared, move |s| stderr_loop(s, stderr))?;
        thread("lsp-server", &shared, move |s| {
            start_up(s, init_options, timeout);
        })?;
        Ok(server)
    }
}

fn position(at: Position) -> Value {
    json!({ "line": at.line, "character": at.character })
}

fn at_position(uri: &str, at: Position) -> Value {
    json!({ "textDocument": { "uri": uri }, "position": position(at) })
}

impl Server {
    /// Sends `didOpen`, or keeps the document until `initialized` while the server starts.
    pub fn open(&self, uri: &str, language_id: &str, version: i32, text: &str) {
        let shared = &self.shared;
        let announced = {
            let mut docs = lock(&shared.docs);
            let ready = shared.phase() == ServerPhase::Ready;
            if let Some(old) = docs.get(uri)
                && old.announced
                && ready
            {
                shared.notify("textDocument/didClose", text_document(uri));
            }
            let doc = Doc {
                document: Document {
                    text: text.to_string(),
                    version,
                    language_id: language_id.to_string(),
                },
                announced: ready,
                completion: Vec::new(),
                completion_at: Position {
                    line: 0,
                    character: 0,
                },
                pull_at: None,
            };
            if ready {
                shared.did_open(uri, &doc);
            }
            docs.insert(uri.to_string(), doc);
            ready
        };
        if announced {
            shared.pull(uri);
        }
    }

    /// Applies the changes to the client's copy and sends them as the server's sync kind asks.
    pub fn change(&self, uri: &str, version: i32, changes: &[TextChange]) -> Result<(), Resync> {
        let shared = &self.shared;
        let (sync, pull) = {
            let caps = lock(&shared.caps);
            (caps.sync, caps.pull)
        };
        let mut docs = lock(&shared.docs);
        let doc = docs.get_mut(uri).ok_or(Resync)?;
        doc.document.apply(changes)?;
        doc.document.version = version;
        if !doc.announced || shared.is_stopped() {
            return Ok(());
        }
        let content: Value = match sync {
            1 => json!([{ "text": doc.document.text }]),
            2 => changes
                .iter()
                .map(|change| match change.range {
                    Some(range) => json!({
                        "range": { "start": position(range.start), "end": position(range.end) },
                        "text": change.text,
                    }),
                    None => json!({ "text": change.text }),
                })
                .collect(),
            _ => return Ok(()),
        };
        shared.notify(
            "textDocument/didChange",
            json!({ "textDocument": { "uri": uri, "version": version }, "contentChanges": content }),
        );
        if pull {
            doc.pull_at = Some(Instant::now() + PULL_DELAY);
        }
        Ok(())
    }

    pub fn save(&self, uri: &str) {
        let shared = &self.shared;
        let include_text = lock(&shared.caps).include_text;
        let docs = lock(&shared.docs);
        let Some(doc) = docs.get(uri).filter(|d| d.announced) else {
            return;
        };
        let mut params = text_document(uri);
        if include_text {
            params["text"] = json!(doc.document.text);
        }
        shared.notify("textDocument/didSave", params);
    }

    pub fn close(&self, uri: &str) {
        let shared = &self.shared;
        let removed = lock(&shared.docs).remove(uri);
        if removed.is_some_and(|d| d.announced) {
            shared.notify("textDocument/didClose", text_document(uri));
        }
    }
}

impl Server {
    pub fn hover(&self, uri: &str, at: Position) -> Option<Hover> {
        let shared = &self.shared;
        let raw = shared.request(
            Some((Kind::Hover, uri)),
            "textDocument/hover",
            at_position(uri, at),
            HOVER_TIMEOUT,
        )?;
        let hover = hover_from(raw.get().as_bytes());
        if hover.is_none() && raw.get() != "null" {
            shared.note("Dropped a hover answer that did not decode".to_string());
        }
        hover
    }

    pub fn definition(&self, uri: &str, at: Position) -> Vec<Location> {
        let shared = &self.shared;
        let Some(raw) = shared.request(
            Some((Kind::Definition, uri)),
            "textDocument/definition",
            at_position(uri, at),
            DEFINITION_TIMEOUT,
        ) else {
            return Vec::new();
        };
        let targets = locations_from(raw.get().as_bytes());
        if targets.is_empty() && !matches!(raw.get().trim(), "null" | "[]") {
            shared.note("Dropped a definition answer that did not decode".to_string());
        }
        targets
    }

    pub fn completion(
        &self,
        uri: &str,
        at: Position,
        trigger: Option<&str>,
    ) -> Option<Completions> {
        let shared = &self.shared;
        let mut params = at_position(uri, at);
        params["context"] = match trigger {
            Some(character) => json!({ "triggerKind": 2, "triggerCharacter": character }),
            None => json!({ "triggerKind": 1 }),
        };
        let raw = shared.request(
            Some((Kind::Completion, uri)),
            "textDocument/completion",
            params,
            COMPLETION_TIMEOUT,
        )?;
        let Some((mut list, items)) = completion_list(raw.get().as_bytes()) else {
            shared.note("Dropped a completion answer that did not decode".to_string());
            return None;
        };
        for item in &mut list.items {
            tie_to(item, at);
        }
        if let Some(doc) = lock(&shared.docs).get_mut(uri) {
            (doc.completion, doc.completion_at) = (items, at);
        }
        Some(list)
    }

    /// Resolves an item of `uri`'s last completion list, sending it as it came.
    pub fn resolve(&self, uri: &str, index: usize) -> Option<Completion> {
        let shared = &self.shared;
        let (item, at) = {
            let docs = lock(&shared.docs);
            let doc = docs.get(uri)?;
            (doc.completion.get(index)?.clone()?, doc.completion_at)
        };
        let raw = shared.request(
            Some((Kind::Resolve, uri)),
            "completionItem/resolve",
            item,
            RESOLVE_TIMEOUT,
        )?;
        let mut resolved = resolved_from(raw.get().as_bytes());
        if let Some(item) = &mut resolved {
            tie_to(item, at);
        }
        if resolved.is_none() {
            shared.note("Dropped a resolved item that did not decode".to_string());
        }
        resolved
    }

    /// The error output ring and the log, as text.
    pub fn output(&self) -> String {
        let stderr = {
            let ring = lock(&self.shared.stderr);
            let (a, b) = ring.as_slices();
            let mut bytes = Vec::with_capacity(ring.len());
            bytes.extend_from_slice(a);
            bytes.extend_from_slice(b);
            String::from_utf8_lossy(&bytes).into_owned()
        };
        let log = lock(&self.shared.log);
        let mut out = stderr;
        for line in log.iter() {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(line);
        }
        out
    }

    pub fn state(&self) -> ServerPhase {
        self.shared.phase()
    }
}

impl Server {
    /// Queues `shutdown`, records the time and returns.
    pub fn begin_shutdown(&self) {
        let shared = &self.shared;
        let mut shutdown = lock(&shared.shutdown);
        if shutdown.is_some() {
            return;
        }
        shared.quiet.store(true, Ordering::SeqCst);
        let answer = (!shared.is_stopped()).then(|| {
            let id = shared.next_id();
            let (tx, rx) = mpsc::channel();
            lock(&shared.pending).insert(id, Waiter::Reply(tx));
            shared.send::<Value>(Some(id), "shutdown", None);
            rx
        });
        *shutdown = Some((Instant::now(), answer));
    }

    /// `exit` once `shutdown` is answered or 1 s after it was queued, then the kill 2 s after it
    /// unless the process ended; sleeps only until those deadlines.
    pub fn finish_shutdown(&self) {
        self.begin_shutdown();
        let shared = &self.shared;
        let Some((began, answer)) = lock(&shared.shutdown).take() else {
            return;
        };
        if let Some(answer) = answer {
            let left = (began + EXIT_AFTER).saturating_duration_since(Instant::now());
            let _ = answer.recv_timeout(left);
        }
        shared.send::<Value>(None, "exit", None);
        let kill_at = began + KILL_AFTER;
        while !shared.is_stopped() && shared.ended().is_none() {
            let left = kill_at.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(TICK));
        }
        shared.stop("");
    }

    /// `begin_shutdown` and `finish_shutdown` for one server.
    pub fn shutdown(self) {
        self.begin_shutdown();
        self.finish_shutdown();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shared.quiet.store(true, Ordering::SeqCst);
        self.shared.stop("");
    }
}
