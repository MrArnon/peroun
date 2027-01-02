use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_agents::resolve::Launch;
use peroun_cli::mcp::redact_detail;
use peroun_cli::text::clean_line;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::acp::{
    ACP_START_TIMEOUT, AGENT_DESCRIBE_TIMEOUT, AGENT_LIST_TIMEOUT, INVALID_PARAMS,
    MAX_ACP_HISTORY_BYTES, MAX_AUTH_METHOD_ID_CHARS, MAX_CONFIG_ID_CHARS, MAX_MODE_OR_VALUE_CHARS,
    NO_SUCH_SETTING, check_chars, end_agent_trees, mode_refusal, start_refusal,
    valid_acp_session_id,
};
use super::answers::{ForkAnswer, RewindAnswer};
use super::rewind::{NOTHING_CHANGED, RewindResult, fork_mode, rewound_notice, shown_path};
use super::rpc::{self, Incoming, Line};
use crate::agents::agent_account::ConnectionEnv;
use crate::attachments::{AttachError, is_message_id};
use crate::extensions::{Consent, ConsentRequest};
use crate::guard::{is_session_var, kill_tree, valid_session_id};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// Events kept per session so a reloaded window can rebuild its chat.
pub const HISTORY_LIMIT: usize = 2000;
/// What closed agent sessions keep together, in bytes; the oldest closed are emptied first.
pub const MAX_CLOSED_ACP_HISTORY_BYTES: usize = MAX_ACP_HISTORY_BYTES;
const USED_IDS_LIMIT: usize = 10_000;
/// The modes Peroun may start or switch a session in. `bypassPermissions` is never one of them.
pub const PERMISSION_MODES: [&str; 5] = ["auto", "plan", "acceptEdits", "default", "dontAsk"];
const BYPASS_MODE: &str = "bypassPermissions";
const EFFORT_LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

#[must_use]
pub fn valid_permission_mode(mode: &str) -> bool {
    PERMISSION_MODES.contains(&mode)
}

const MAX_MCP_NAME_CHARS: usize = 200;
const LIVE_ERROR_BYTES: usize = 500;
const MAX_LIVE_ROWS: usize = 200;
const BAD_MCP_NAME: &str = "not a valid server name";
const MAX_TASK_ID_CHARS: usize = 200;
const BAD_TASK_ID: &str = "not a valid task id";
const STOP_FIRST: &str = "Stop the agent first";
const MESSAGE_TOO_LONG: &str = "The message is too long to send.";
const REWINDING: &str = "Wait for the files to be rewound.";

pub fn valid_mcp_name(name: &str) -> bool {
    let count = name.chars().count();
    (1..=MAX_MCP_NAME_CHARS).contains(&count)
        && !name.chars().any(|c| {
            matches!(
                c,
                '\u{0}'..='\u{1f}'
                    | '\u{7f}'..='\u{9f}'
                    | '\u{200b}'..='\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{feff}'
            )
        })
}

fn check_mcp_name(name: &str) -> Result<(), String> {
    if valid_mcp_name(name) {
        Ok(())
    } else {
        Err(BAD_MCP_NAME.to_string())
    }
}

const SUGGESTION_KEYS: [&str; 2] = ["suggestions", "updatedPermissions"];

/// Removes `setMode` permission updates from an event or a response unless their mode is in
/// [`PERMISSION_MODES`] and they apply to this session only, so an "always allow" can never
/// switch a session into another mode or write a default mode into the user's settings files.
pub fn drop_disallowed_mode_updates(value: &mut Value) {
    for key in SUGGESTION_KEYS {
        if let Some(list) = value.get_mut(key).and_then(Value::as_array_mut) {
            list.retain(|s| {
                s["type"] != "setMode"
                    || (s["destination"] == "session"
                        && s["mode"].as_str().is_some_and(valid_permission_mode))
            });
        }
    }
}

/// The wait for the sidecar to finish its own stop: three 1 s steps, plus 1 s.
pub const SIDECAR_STOP_GRACE: Duration = Duration::from_secs(4);
/// The wait for the agents' ends after the sidecar was killed.
pub const KILL_GRACE: Duration = Duration::from_secs(2);
const EXIT_REASON: &str = "agent process exited";
const NOT_LOCAL: &str = "This folder is not on this computer";
const SIDECAR_NOT_BUILT: &str = "Agent sidecar not built: run npm run --workspace sidecar build";

#[derive(Clone, PartialEq, Eq)]
pub struct SidecarSpec {
    pub node: Option<PathBuf>,
    pub searched: Vec<PathBuf>,
    pub script: PathBuf,
    pub env: Vec<(String, String)>,
}

// Names only, so a value never reaches a log.
impl std::fmt::Debug for SidecarSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.env.iter().map(|(k, _)| k.as_str()).collect();
        f.debug_struct("SidecarSpec")
            .field("node", &self.node)
            .field("searched", &self.searched)
            .field("script", &self.script)
            .field("env", &names)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartRequest {
    pub cwd: String,
    pub resume_id: Option<String>,
    pub permission_mode: Option<String>,
    pub profile_id: Option<String>,
    /// Another agent's id; the default agent without one.
    #[serde(default)]
    pub agent_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveSession {
    pub key: String,
    pub cwd: String,
    pub resume_id: Option<String>,
    pub agent_session_id: Option<String>,
    pub profile_id: Option<String>,
    /// The mode the session was started with; None when the user's own settings decide.
    pub permission_mode: Option<String>,
    /// The model the start named; None when the owner's settings decide.
    pub model: Option<String>,
    pub state: String,
    /// `None` for the default agent.
    pub agent_id: Option<String>,
}

/// An agent program the sidecar started, as its `agent/process` notification gave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgentPid {
    pub pid: u32,
    pub start_ms: u64,
}

/// One session's state change, told to the observers once the host's lock is released.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnChange {
    pub key: String,
    /// `None` for the default agent.
    pub agent_id: Option<String>,
    pub agent_session_id: Option<String>,
    pub cwd: String,
    pub profile_id: Option<String>,
    pub from: String,
    pub to: String,
}

impl TurnChange {
    fn of(live: &LiveSession, from: &str) -> Option<TurnChange> {
        (live.state != from).then(|| TurnChange {
            key: live.key.clone(),
            agent_id: live.agent_id.clone(),
            agent_session_id: live.agent_session_id.clone(),
            cwd: live.cwd.clone(),
            profile_id: live.profile_id.clone(),
            from: from.to_string(),
            to: live.state.clone(),
        })
    }
}

type Observer = Arc<dyn Fn(&TurnChange) + Send + Sync>;

type Pending = Mutex<Option<HashMap<u64, Sender<Result<Value, String>>>>>;

struct Sidecar {
    generation: u64,
    pid: u32,
    stdin: Mutex<Option<ChildStdin>>,
    child: Mutex<Child>,
    done: AtomicBool,
    // Set once on_exit has ended this generation's agent trees.
    agents_ended: AtomicBool,
    pending: Pending,
    next_id: AtomicU64,
    // Holds the sidecar and everything it starts; `None` once ended or when it could not be made.
    #[cfg(windows)]
    job: Mutex<Option<peroun_winproc::Job>>,
}

impl Sidecar {
    // Ends whatever the sidecar's tree left running, once the host has run its own ends.
    fn end_job(&self) {
        #[cfg(windows)]
        if let Some(job) = lock(&self.job).take() {
            let _ = job.terminate();
        }
    }

    // Under the child lock so a pid that on_exit already reaped is never signalled.
    fn force_kill(&self) {
        let mut child = lock(&self.child);
        if !self.done.load(Ordering::SeqCst) {
            kill_tree(self.pid);
            let _ = child.kill();
        }
    }
}

struct Session {
    live: LiveSession,
    generation: u64,
    history: VecDeque<(u64, Value)>,
    // Another agent's history is also bounded in bytes: each kept entry's size by its seq.
    sizes: HashMap<u64, usize>,
    kept_bytes: usize,
    used_ids: UsedIds,
    // Beside `live.state`, which keeps following the agent's own turns while files are rewound.
    rewinding: bool,
    closed_at: Option<u64>,
}

/// Message ids already sent in a session: the agent silently drops a repeated one.
#[derive(Default)]
struct UsedIds {
    order: VecDeque<String>,
    set: HashSet<String>,
}

impl UsedIds {
    fn insert(&mut self, id: &str) {
        if !self.set.insert(id.to_string()) {
            return;
        }
        self.order.push_back(id.to_string());
        if self.order.len() > USED_IDS_LIMIT
            && let Some(old) = self.order.pop_front()
        {
            self.set.remove(&old);
        }
    }
}

/// A prompt as the sidecar receives it: images are name, media type and bytes.
pub struct PromptInput {
    pub text: String,
    pub uuid: Option<String>,
    pub images: Vec<(String, &'static str, Vec<u8>)>,
}

impl Session {
    fn new(live: LiveSession, generation: u64) -> Session {
        Session {
            live,
            generation,
            history: VecDeque::new(),
            sizes: HashMap::new(),
            kept_bytes: 0,
            used_ids: UsedIds::default(),
            rewinding: false,
            closed_at: None,
        }
    }

    fn is_acp(&self) -> bool {
        self.live.agent_id.is_some()
    }

    // A finished message replaces its stream deltas, which keeps long replies within the limit.
    fn record(&mut self, seq: u64, event: Value) {
        if event["kind"] == "assistantMessage" {
            let id = event["messageId"].clone();
            self.drop_where(|e| e["kind"] == "textDelta" && e["messageId"] == id);
        }
        if event["kind"] == "task" {
            let id = event["task"]["taskId"].clone();
            self.drop_where(|e| e["kind"] == "task" && e["task"]["taskId"] == id);
        }
        if self.history.len() >= HISTORY_LIMIT {
            self.pop_oldest();
        }
        if self.is_acp() {
            let size = entry_bytes(seq, &event);
            while !self.history.is_empty() && self.kept_bytes + size > MAX_ACP_HISTORY_BYTES {
                self.pop_oldest();
            }
            self.sizes.insert(seq, size);
            self.kept_bytes += size;
        }
        self.history.push_back((seq, event));
    }

    fn drop_where(&mut self, gone: impl Fn(&Value) -> bool) {
        let (sizes, kept) = (&mut self.sizes, &mut self.kept_bytes);
        self.history.retain(|(seq, e)| {
            let keep = !gone(e);
            if !keep && let Some(size) = sizes.remove(seq) {
                *kept -= size;
            }
            keep
        });
    }

    fn pop_oldest(&mut self) {
        if let Some((seq, _)) = self.history.pop_front()
            && let Some(size) = self.sizes.remove(&seq)
        {
            self.kept_bytes -= size;
        }
    }
}

/// The bytes of `{"seq":…,"event":…}`, the entry's JSON as `history` answers it.
fn entry_bytes(seq: u64, event: &Value) -> usize {
    struct Count(usize);
    impl Write for Count {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0 += buf.len();
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    let _ = serde_json::to_writer(&mut count, event);
    r#"{"seq":,"event":}"#.len() + seq.to_string().len() + count.0
}

#[derive(Default)]
struct Inner {
    sidecar: Option<Arc<Sidecar>>,
    sessions: Vec<Session>,
    next_key: u64,
    generation: u64,
    next_seq: u64,
    /// Running agent programs, each with the sidecar generation that reported it.
    agent_pids: Vec<(u64, AgentPid)>,
}

impl Inner {
    fn record(&mut self, key: &str, event: Value) -> Option<u64> {
        let seq = self.next_seq + 1;
        let session = self.sessions.iter_mut().find(|s| s.live.key == key)?;
        self.next_seq = seq;
        let closing = event["kind"] == "closed";
        session.record(seq, event);
        if closing {
            session.closed_at.get_or_insert(seq);
            self.trim_closed();
        }
        Some(seq)
    }

    fn trim_closed(&mut self) {
        self.trim_closed_to(MAX_CLOSED_ACP_HISTORY_BYTES);
    }

    // Each session's bound holds while it runs; closed ones share one, keeping their last entry.
    fn trim_closed_to(&mut self, cap: usize) {
        let mut closed: Vec<&mut Session> = self
            .sessions
            .iter_mut()
            .filter(|s| s.is_acp() && s.closed_at.is_some())
            .collect();
        closed.sort_by_key(|s| s.closed_at);
        let mut total: usize = closed.iter().map(|s| s.kept_bytes).sum();
        for session in closed {
            if total <= cap {
                break;
            }
            let before = session.kept_bytes;
            while session.history.len() > 1 {
                session.pop_oldest();
            }
            total -= before - session.kept_bytes;
        }
    }
}

type EmitFn = Box<dyn Fn(&str, Value) + Send + Sync>;

struct Shared {
    spec: SidecarSpec,
    emit: EmitFn,
    timeout: Duration,
    inherit_env: Vec<(String, String)>,
    env: peroun_paths::Env,
    inner: Mutex<Inner>,
    spawn: Mutex<()>,
    stopping: AtomicBool,
    descriptions: Mutex<Vec<(Launch, Value)>>,
    // Read by `ensure_sidecar`; `spec.node` is only its first value.
    node: Mutex<Option<PathBuf>>,
    observers: Mutex<Vec<Observer>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub struct AgentHost {
    shared: Arc<Shared>,
}

impl AgentHost {
    pub fn new(spec: SidecarSpec, emit: impl Fn(&str, Value) + Send + Sync + 'static) -> AgentHost {
        let node = Mutex::new(spec.node.clone());
        AgentHost {
            shared: Arc::new(Shared {
                spec,
                emit: Box::new(emit),
                timeout: REQUEST_TIMEOUT,
                inherit_env: Vec::new(),
                env: peroun_paths::Env::current(),
                inner: Mutex::default(),
                spawn: Mutex::new(()),
                stopping: AtomicBool::new(false),
                descriptions: Mutex::default(),
                node,
                observers: Mutex::default(),
            }),
        }
    }

    /// Called after every session state change, never while the host's lock is held.
    pub fn observe(&self, observer: Box<dyn Fn(&TurnChange) + Send + Sync>) {
        lock(&self.shared.observers).push(Arc::from(observer));
    }

    /// Sessions whose turn runs now; a session waiting on the user is not counted.
    pub fn running_count(&self) -> u32 {
        let inner = lock(&self.shared.inner);
        let running = inner
            .sessions
            .iter()
            .filter(|s| s.live.state == "running")
            .count();
        u32::try_from(running).unwrap_or(u32::MAX)
    }

    /// The Node program the next sidecar starts with; refused while a sidecar runs.
    pub fn set_node(&self, path: &Path) -> bool {
        let _guard = lock(&self.shared.spawn);
        if lock(&self.shared.inner).sidecar.is_some() {
            return false;
        }
        *lock(&self.shared.node) = Some(path.to_path_buf());
        true
    }

    #[must_use]
    pub fn with_request_timeout(mut self, timeout: Duration) -> AgentHost {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.timeout = timeout;
        }
        self
    }

    /// Variables added to every session that runs on the user's own settings, such as the
    /// login shell's agent variables when Peroun was not started from a terminal.
    #[must_use]
    pub fn with_inherit_env(mut self, vars: Vec<(String, String)>) -> AgentHost {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.inherit_env = vars;
        }
        self
    }

    /// The environment the host was built with, which its sessions start in.
    #[must_use]
    pub fn with_env(mut self, env: peroun_paths::Env) -> AgentHost {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.env = env;
        }
        self
    }

    /// The environment the agent starts with: Peroun's own merged with the login shell's.
    pub fn agent_env(&self) -> &peroun_paths::Env {
        &self.shared.env
    }

    /// Sends `method` to the sidecar outside any session, starting it if needed, and waits at
    /// most `timeout` for the answer.
    pub fn sidecar_request(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, String> {
        let sidecar = self.ensure_sidecar()?;
        self.shared
            .request_within(&sidecar, method, params, timeout)
    }

    /// Posts `text` as a notice to the session `key`.
    pub fn post_notice(&self, key: &str, text: &str) {
        let event = json!({ "kind": "notice", "text": text });
        let seq = {
            let mut inner = lock(&self.shared.inner);
            let open = inner
                .sessions
                .iter()
                .any(|s| s.live.key == key && s.live.state != "closed");
            if !open {
                return;
            }
            inner.record(key, event.clone())
        };
        if let Some(seq) = seq {
            self.shared.emit_event(key, event, seq);
        }
    }

    pub fn start(
        &self,
        req: StartRequest,
        claude: &Path,
        settings: Option<Value>,
    ) -> Result<String, String> {
        self.start_with(req, claude, settings, || None)
    }

    /// Runs `before` once the request is valid and the sidecar is up; a notice it returns is the
    /// session's first event.
    pub fn start_with(
        &self,
        req: StartRequest,
        claude: &Path,
        settings: Option<Value>,
        before: impl FnOnce() -> Option<String>,
    ) -> Result<String, String> {
        self.start_in(req, claude, settings, None, before)
    }

    /// As [`AgentHost::start_with`], the agent given `config_dir` as its configuration folder.
    pub fn start_in(
        &self,
        req: StartRequest,
        claude: &Path,
        settings: Option<Value>,
        config_dir: Option<PathBuf>,
        before: impl FnOnce() -> Option<String>,
    ) -> Result<String, String> {
        if req.agent_id.is_some() {
            return Err(crate::NOT_AVAILABLE.to_string());
        }
        if let Some(id) = &req.resume_id
            && !valid_session_id(id)
        {
            return Err("invalid session id to resume".to_string());
        }
        if let Some(mode) = &req.permission_mode
            && !valid_permission_mode(mode)
        {
            return Err(format!("permission mode not allowed: {mode}"));
        }
        check_cwd(&req.cwd)?;
        let sidecar = self.ensure_sidecar()?;
        let notice = before();
        let model = settings
            .as_ref()
            .and_then(|s| s["model"].as_str())
            .map(str::to_string);
        let key = self.add_session(&sidecar, &req, None, model, notice);
        let mut params = start_params(&key, &req, claude, settings, &self.shared.inherit_env);
        if let Some(dir) = config_dir {
            params["configDir"] = json!(dir.to_string_lossy());
        }
        let result = self.shared.request(&sidecar, "session/start", params);
        self.started(key, result)
    }

    /// Starts a session of another agent with `launch`, its program and arguments.
    pub fn start_agent(&self, req: StartRequest, launch: &Launch) -> Result<String, String> {
        self.start_agent_in(req, launch, None)
    }

    /// As [`AgentHost::start_agent`], on an agent connection when `env` is given. An `env`
    /// skips the profile refusal, so it must come from `commands::start_request_in`'s
    /// `launch_env`, which resolved the connection for this agent.
    pub fn start_agent_in(
        &self,
        req: StartRequest,
        launch: &Launch,
        env: Option<&ConnectionEnv>,
    ) -> Result<String, String> {
        check_agent_start_on(&req, env.is_some())?;
        let sidecar = self.ensure_sidecar()?;
        let key = self.add_session(&sidecar, &req, Some(launch.agent_id.clone()), None, None);
        let connection = env.and(req.profile_id.as_deref());
        let mut params = json!({
            "sessionKey": key,
            "cwd": req.cwd,
            "agent": agent_params(launch, env, connection),
        });
        if let Some(id) = &req.resume_id {
            params["resumeId"] = json!(id);
        }
        let timeout = self.shared.scaled(ACP_START_TIMEOUT);
        let result = self
            .shared
            .request_within(&sidecar, "session/start", params, timeout);
        self.started(key, result)
    }

    // Records the session as starting, with `notice` as its first event when there is one.
    fn add_session(
        &self,
        sidecar: &Sidecar,
        req: &StartRequest,
        agent_id: Option<String>,
        model: Option<String>,
        notice: Option<String>,
    ) -> String {
        let (key, noticed) = {
            let mut inner = lock(&self.shared.inner);
            inner.next_key += 1;
            let key = format!("s-{}", inner.next_key);
            let live = LiveSession {
                key: key.clone(),
                cwd: req.cwd.clone(),
                resume_id: req.resume_id.clone(),
                agent_session_id: None,
                profile_id: req.profile_id.clone(),
                permission_mode: req.permission_mode.clone(),
                model,
                state: "starting".to_string(),
                agent_id,
            };
            inner.sessions.push(Session::new(live, sidecar.generation));
            let noticed = notice.map(|text| {
                let event = json!({ "kind": "notice", "text": text });
                (inner.record(&key, event.clone()), event)
            });
            (key, noticed)
        };
        if let Some((Some(seq), event)) = noticed {
            self.shared.emit_event(&key, event, seq);
        }
        key
    }

    fn started(&self, key: String, result: Result<Value, String>) -> Result<String, String> {
        match result {
            Ok(_) => Ok(key),
            Err(e) => {
                lock(&self.shared.inner)
                    .sessions
                    .retain(|s| s.live.key != key);
                Err(e)
            }
        }
    }

    pub fn prompt(&self, key: &str, text: &str) -> Result<(), String> {
        let input = PromptInput {
            text: text.to_string(),
            uuid: None,
            images: Vec::new(),
        };
        self.prompt_with(key, input)
    }

    /// Text-only prompts keep today's path; `prompt(key, text)` stays as a shorthand.
    pub fn prompt_with(&self, key: &str, input: PromptInput) -> Result<(), String> {
        let PromptInput { text, uuid, images } = input;
        if uuid.as_deref().is_some_and(|id| !is_message_id(id)) {
            return Err(AttachError::InvalidId.into());
        }
        let mut recorded = json!({ "kind": "userPrompt", "text": text });
        let mut params = json!({ "sessionKey": key, "text": text });
        if let Some(id) = &uuid {
            recorded["uuid"] = json!(id);
            params["uuid"] = json!(id);
        }
        if !images.is_empty() {
            recorded["images"] = images
                .iter()
                .map(|(name, media_type, data)| {
                    json!({ "name": name, "mediaType": media_type, "bytes": data.len() })
                })
                .collect();
            params["images"] = images
                .iter()
                .map(|(_, media_type, data)| {
                    json!({ "mediaType": media_type, "data": STANDARD.encode(data) })
                })
                .collect();
        }
        drop(images);
        // Room for the request's envelope around the params.
        if params.to_string().len() + 200 > rpc::MAX_LINE {
            return Err(MESSAGE_TOO_LONG.to_string());
        }
        let (sidecar, previous) = self.shared.begin_prompt(key, uuid.as_deref())?;
        self.shared.record(key, recorded);
        let result = self.shared.request(&sidecar, "session/prompt", params);
        if result.is_err() {
            self.shared.revert(key, "running", &previous);
            self.shared.record(key, json!({ "kind": "promptFailed" }));
        }
        result.map(|_| ())
    }

    /// Whether `uuid` was sent in this session already.
    pub fn is_used_id(&self, key: &str, uuid: &str) -> bool {
        lock(&self.shared.inner)
            .sessions
            .iter()
            .any(|s| s.live.key == key && s.used_ids.set.contains(uuid))
    }

    pub fn interrupt(&self, key: &str) -> Result<(), String> {
        self.simple(key, "session/interrupt", json!({ "sessionKey": key }))
    }

    pub fn set_mode(&self, key: &str, mode: &str) -> Result<(), String> {
        if mode == BYPASS_MODE {
            return Err(format!("permission mode not allowed: {mode}"));
        }
        self.simple(
            key,
            "session/setMode",
            json!({ "sessionKey": key, "mode": mode }),
        )
    }

    pub fn set_model(&self, key: &str, model: &str) -> Result<(), String> {
        if !crate::profiles::valid_model_id(model) {
            return Err("not a model id".to_string());
        }
        self.simple(
            key,
            "session/setModel",
            json!({ "sessionKey": key, "model": model }),
        )
    }

    pub fn set_effort(&self, key: &str, level: &str) -> Result<(), String> {
        if !EFFORT_LEVELS.contains(&level) {
            return Err(format!("effort level not allowed: {level}"));
        }
        self.simple(
            key,
            "session/setEffort",
            json!({ "sessionKey": key, "level": level }),
        )
    }

    /// Each open session's view of its servers, with every error redacted whole and then bounded.
    pub fn mcp_status(&self, key: &str) -> Result<Value, String> {
        let result = self.call(key, "session/mcpStatus", json!({ "sessionKey": key }))?;
        let Some(Value::Array(mut servers)) = result.get("servers").cloned() else {
            return Err("the agent sent no server status".to_string());
        };
        servers.truncate(MAX_LIVE_ROWS);
        for row in &mut servers {
            if let Some(error) = row.get_mut("error") {
                *error = match error.as_str() {
                    Some(text) => Value::String(clean_line(&redact_detail(text), LIVE_ERROR_BYTES)),
                    None => Value::Null,
                };
            }
        }
        Ok(Value::Array(servers))
    }

    pub fn mcp_reconnect(&self, key: &str, name: &str) -> Result<(), String> {
        check_mcp_name(name)?;
        self.simple(
            key,
            "session/mcpReconnect",
            json!({ "sessionKey": key, "name": name }),
        )
    }

    pub fn mcp_toggle(&self, key: &str, name: &str, enabled: bool) -> Result<(), String> {
        check_mcp_name(name)?;
        self.simple(
            key,
            "session/mcpToggle",
            json!({ "sessionKey": key, "name": name, "enabled": enabled }),
        )
    }

    pub fn reload_plugins(&self, key: &str, force: bool) -> Result<Value, String> {
        self.call(
            key,
            "session/reloadPlugins",
            json!({ "sessionKey": key, "force": force }),
        )
    }

    pub fn respond(&self, key: &str, request_id: &str, response: Value) -> Result<(), String> {
        let mut response = response;
        if !self.is_acp(key) {
            drop_disallowed_mode_updates(&mut response);
        }
        let (sidecar, previous) = self
            .shared
            .transition(key, |s| (s == "waiting").then_some("running"))?;
        let params = json!({ "sessionKey": key, "requestId": request_id, "response": response });
        let result = self.shared.request(&sidecar, "session/respond", params);
        if result.is_err() {
            self.shared.revert(key, "running", &previous);
        } else {
            self.shared.record(
                key,
                json!({ "kind": "responded", "requestId": request_id, "response": response }),
            );
        }
        result.map(|_| ())
    }

    pub fn close(&self, key: &str) -> Result<(), String> {
        if lock(&self.shared.inner)
            .sessions
            .iter()
            .any(|s| s.live.key == key && s.live.state == "closed")
        {
            return Ok(());
        }
        let (sidecar, _) = self.shared.transition(key, |_| None)?;
        self.shared
            .request(&sidecar, "session/close", json!({ "sessionKey": key }))
            .map(|_| ())
    }

    /// The agent programs the sidecar reported running, oldest first.
    pub fn agent_pids(&self) -> Vec<AgentPid> {
        lock(&self.shared.inner)
            .agent_pids
            .iter()
            .map(|(_, p)| *p)
            .collect()
    }

    /// What an agent says about itself, from a short-lived process the sidecar starts.
    pub fn describe_agent(&self, launch: &Launch, cwd: &Path) -> Result<Value, String> {
        let timeout = AGENT_DESCRIBE_TIMEOUT;
        let answer = self.agent_request("agent/describe", launch, cwd, json!({}), timeout)?;
        let mut kept = lock(&self.shared.descriptions);
        kept.retain(|(l, _)| !same_launch(l, launch));
        kept.push((launch.clone(), answer.clone()));
        Ok(answer)
    }

    /// The description `describe_agent` last made of this agent id and launch in this run.
    pub fn description(&self, launch: &Launch) -> Option<Value> {
        lock(&self.shared.descriptions)
            .iter()
            .find(|(l, _)| same_launch(l, launch))
            .map(|(_, d)| d.clone())
    }

    /// The agent's own list of its sessions, from a short-lived process the sidecar starts.
    pub fn list_agent_sessions(&self, launch: &Launch, cwd: &Path) -> Result<Value, String> {
        let timeout = AGENT_LIST_TIMEOUT;
        self.agent_request("agent/listSessions", launch, cwd, json!({}), timeout)
    }

    /// A request to a short-lived agent process; `extra`'s fields join `{ agent, cwd }`.
    pub(crate) fn agent_request(
        &self,
        method: &str,
        launch: &Launch,
        cwd: &Path,
        extra: Value,
        timeout: Duration,
    ) -> Result<Value, String> {
        let sidecar = self.ensure_sidecar()?;
        let mut params =
            json!({ "agent": agent_params(launch, None, None), "cwd": cwd.to_string_lossy() });
        if let (Some(all), Value::Object(more)) = (params.as_object_mut(), extra) {
            for (name, value) in more {
                all.entry(name).or_insert(value);
            }
        }
        let timeout = self.shared.scaled(timeout);
        self.shared
            .request_within(&sidecar, method, params, timeout)
    }

    pub fn set_agent_mode(&self, key: &str, mode_id: &str) -> Result<(), String> {
        check_chars(mode_id, MAX_MODE_OR_VALUE_CHARS)?;
        self.acp_only(key)?;
        let params = json!({ "sessionKey": key, "modeId": mode_id });
        self.simple(key, "session/setAgentMode", params)
    }

    pub fn set_config(&self, key: &str, config_id: &str, value: &Value) -> Result<(), String> {
        check_chars(config_id, MAX_CONFIG_ID_CHARS)?;
        match value {
            Value::String(text) => check_chars(text, MAX_MODE_OR_VALUE_CHARS)?,
            Value::Bool(_) => {}
            _ => return Err(INVALID_PARAMS.to_string()),
        }
        self.acp_only(key)?;
        let params = json!({ "sessionKey": key, "configId": config_id, "value": value });
        self.simple(key, "session/setConfig", params)
    }

    pub fn authenticate(&self, key: &str, method_id: &str) -> Result<(), String> {
        check_chars(method_id, MAX_AUTH_METHOD_ID_CHARS)?;
        self.acp_only(key)?;
        let params = json!({ "sessionKey": key, "methodId": method_id });
        self.simple(key, "session/authenticate", params)
    }

    fn acp_only(&self, key: &str) -> Result<(), String> {
        match self.session(key)?.agent_id {
            Some(_) => Ok(()),
            None => Err(NO_SUCH_SETTING.to_string()),
        }
    }

    fn is_acp(&self, key: &str) -> bool {
        lock(&self.shared.inner)
            .sessions
            .iter()
            .any(|s| s.live.key == key && s.is_acp())
    }

    /// The profile a session was started with, as its request named it.
    pub fn session_profile(&self, key: &str) -> Option<String> {
        lock(&self.shared.inner)
            .sessions
            .iter()
            .find(|s| s.live.key == key)
            .and_then(|s| s.live.profile_id.clone())
    }

    pub fn list(&self) -> Vec<LiveSession> {
        lock(&self.shared.inner)
            .sessions
            .iter()
            .map(|s| s.live.clone())
            .collect()
    }

    /// The session's recent events, oldest first, as `{ seq, event }`. Besides the agent's own
    /// events it holds `userPrompt`, `promptFailed` and `responded` entries, which the UI applies
    /// locally while it runs, so a reloaded window sees the same chat.
    pub fn history(&self, key: &str) -> Result<Vec<Value>, String> {
        let inner = lock(&self.shared.inner);
        let session = inner
            .sessions
            .iter()
            .find(|s| s.live.key == key)
            .ok_or_else(|| format!("unknown session {key}"))?;
        Ok(session
            .history
            .iter()
            .map(|(seq, event)| json!({ "seq": seq, "event": event }))
            .collect())
    }

    /// `history` as the page gets it: sign-in methods without their arguments and variables.
    pub fn page_history(&self, key: &str) -> Result<Vec<Value>, String> {
        let mut entries = self.history(key)?;
        for entry in &mut entries {
            entry["event"] = for_page(entry["event"].take());
        }
        Ok(entries)
    }

    /// Rewinds files to before `uuid` after `consent` grants the core's own dry run.
    pub fn rewind_files(
        &self,
        key: &str,
        uuid: &str,
        consent: &dyn Consent,
    ) -> Result<RewindAnswer, String> {
        if let Some(reason) = self.unusable(key, uuid, "rewound")? {
            return Ok(RewindAnswer::Unavailable { reason });
        }
        self.rewind_checked(key, uuid, consent)
    }

    pub fn fork(
        &self,
        key: &str,
        uuid: &str,
        rewind: bool,
        consent: &dyn Consent,
        claude: &Path,
        settings: Option<Value>,
    ) -> Result<ForkAnswer, String> {
        self.fork_in(key, uuid, rewind, consent, claude, settings, None)
    }

    /// As [`AgentHost::fork`], the new session given `config_dir` as its configuration folder.
    #[allow(clippy::too_many_arguments)]
    pub fn fork_in(
        &self,
        key: &str,
        uuid: &str,
        rewind: bool,
        consent: &dyn Consent,
        claude: &Path,
        settings: Option<Value>,
        config_dir: Option<PathBuf>,
    ) -> Result<ForkAnswer, String> {
        if let Some(reason) = self.unusable(key, uuid, "forked")? {
            return Ok(ForkAnswer::Unavailable { reason });
        }
        let rewound = if rewind {
            match self.rewind_checked(key, uuid, consent)? {
                RewindAnswer::Cancelled => return Ok(ForkAnswer::Cancelled),
                RewindAnswer::Unavailable { reason } if reason == NOTHING_CHANGED => None,
                RewindAnswer::Unavailable { reason } => {
                    return Ok(ForkAnswer::Unavailable { reason });
                }
                done => Some(done),
            }
        } else {
            None
        };
        let params = json!({ "sessionKey": key, "uuid": uuid });
        let result = self.call(key, "session/fork", params)?;
        let resume_id = result["agentSessionId"].as_str().map(str::to_string);
        let source = self.session(key)?;
        let history = self.history(key)?;
        let req = StartRequest {
            cwd: source.cwd,
            resume_id,
            permission_mode: fork_mode(&history, source.permission_mode.as_deref()),
            profile_id: source.profile_id,
            agent_id: source.agent_id,
        };
        let forked = self.start_in(req, claude, settings, config_dir, || None)?;
        Ok(ForkAnswer::Forked {
            session: self.session(&forked)?,
            rewound,
        })
    }

    pub fn stop_task(&self, key: &str, task_id: &str) -> Result<(), String> {
        check_task_id(task_id)?;
        self.simple(
            key,
            "session/stopTask",
            json!({ "sessionKey": key, "taskId": task_id }),
        )
    }

    /// Whether the agent moved the work to the background. Without an id the agent would move
    /// every foreground task, so one is required.
    pub fn background_tasks(&self, key: &str, tool_use_id: &str) -> Result<bool, String> {
        check_task_id(tool_use_id)?;
        let params = json!({ "sessionKey": key, "toolUseId": tool_use_id });
        let result = self.call(key, "session/backgroundTasks", params)?;
        result["moved"]
            .as_bool()
            .ok_or_else(|| "the agent sent no answer".to_string())
    }

    /// True once `shutdown` began: nothing new starts from then on.
    pub fn is_stopping(&self) -> bool {
        self.shared.stopping.load(Ordering::SeqCst)
    }

    /// Closes the sidecar's stdin so it can clean up, then kills its whole process tree.
    pub fn shutdown(&self) {
        self.shared.stopping.store(true, Ordering::SeqCst);
        let sidecar = lock(&self.shared.inner).sidecar.take();
        let Some(sidecar) = sidecar else {
            self.shared.end_all_agents();
            return;
        };
        let end = std::time::Instant::now() + SIDECAR_STOP_GRACE;
        let mut closed = false;
        while !sidecar.done.load(Ordering::SeqCst) && std::time::Instant::now() < end {
            // A writer stuck on a full pipe holds the lock; skip it and force-kill later.
            if !closed {
                closed = match sidecar.stdin.try_lock() {
                    Ok(mut stdin) => {
                        stdin.take();
                        true
                    }
                    Err(std::sync::TryLockError::Poisoned(e)) => {
                        e.into_inner().take();
                        true
                    }
                    Err(std::sync::TryLockError::WouldBlock) => false,
                };
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        sidecar.force_kill();
        // The process exits after this returns, cutting the reader off mid-way.
        let end = std::time::Instant::now() + KILL_GRACE;
        while !sidecar.agents_ended.load(Ordering::SeqCst) && std::time::Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.shared.end_all_agents();
        sidecar.end_job();
    }

    // Why the message cannot be rewound or forked now, if it cannot.
    fn unusable(&self, key: &str, uuid: &str, done: &str) -> Result<Option<String>, String> {
        let inner = lock(&self.shared.inner);
        let session = inner
            .sessions
            .iter()
            .find(|s| s.live.key == key)
            .ok_or_else(|| format!("unknown session {key}"))?;
        if let Some(reason) = session_busy(session) {
            return Ok(Some(reason.to_string()));
        }
        // A resumed session's earlier messages are known only to the agent.
        let known = is_message_id(uuid)
            && (session.live.resume_id.is_some()
                || session.used_ids.set.contains(uuid)
                || session
                    .history
                    .iter()
                    .any(|(_, e)| e["kind"] == "userPrompt" && e["uuid"] == uuid));
        Ok((!known).then(|| format!("This message cannot be {done}")))
    }

    fn rewind_checked(
        &self,
        key: &str,
        uuid: &str,
        consent: &dyn Consent,
    ) -> Result<RewindAnswer, String> {
        if let Some(reason) = self.shared.begin_rewind(key)? {
            return Ok(RewindAnswer::Unavailable {
                reason: reason.to_string(),
            });
        }
        let _rewinding = Rewinding {
            shared: &self.shared,
            key,
        };
        let dry = self.rewind_call(key, uuid, true)?;
        if !dry.can_rewind {
            return Ok(RewindAnswer::Unavailable {
                reason: dry.refusal(),
            });
        }
        if dry.total() == 0 {
            return Ok(RewindAnswer::Unavailable {
                reason: NOTHING_CHANGED.to_string(),
            });
        }
        let cwd = self.session(key)?.cwd;
        let request = ConsentRequest::RewindFiles {
            files: dry
                .files_changed
                .iter()
                .map(|f| shown_path(Path::new(&cwd), f))
                .collect(),
            total: dry.total(),
            insertions: dry.insertions,
            deletions: dry.deletions,
        };
        if !consent.confirm(&request) {
            return Ok(RewindAnswer::Cancelled);
        }
        if let Some(reason) = busy_reason(&self.session(key)?.state) {
            return Ok(RewindAnswer::Unavailable {
                reason: reason.to_string(),
            });
        }
        let real = self.rewind_call(key, uuid, false)?;
        if !real.can_rewind {
            return Ok(RewindAnswer::Unavailable {
                reason: real.refusal(),
            });
        }
        // Some agent versions name no files in the real run, so the dry run's stand for it.
        let done = if real.files_changed.is_empty() {
            &dry
        } else {
            &real
        };
        let files_changed: Vec<String> = done
            .files_changed
            .iter()
            .map(|f| shown_path(Path::new(&cwd), f))
            .collect();
        self.shared
            .notice(key, rewound_notice(done.total(), real.skipped));
        Ok(RewindAnswer::Rewound {
            files_changed,
            insertions: done.insertions,
            deletions: done.deletions,
            skipped: real.skipped,
        })
    }

    fn rewind_call(&self, key: &str, uuid: &str, dry_run: bool) -> Result<RewindResult, String> {
        let params = json!({ "sessionKey": key, "uuid": uuid, "dryRun": dry_run });
        let result = self.call(key, "session/rewindFiles", params)?;
        serde_json::from_value(result).map_err(|_| "the agent sent no rewind result".to_string())
    }

    fn session(&self, key: &str) -> Result<LiveSession, String> {
        self.list()
            .into_iter()
            .find(|s| s.key == key)
            .ok_or_else(|| format!("unknown session {key}"))
    }

    fn simple(&self, key: &str, method: &str, params: Value) -> Result<(), String> {
        self.call(key, method, params).map(|_| ())
    }

    fn call(&self, key: &str, method: &str, params: Value) -> Result<Value, String> {
        let (sidecar, _) = self.shared.transition(key, |_| None)?;
        self.shared.request(&sidecar, method, params)
    }

    fn ensure_sidecar(&self) -> Result<Arc<Sidecar>, String> {
        let _guard = lock(&self.shared.spawn);
        if self.shared.stopping.load(Ordering::SeqCst) {
            return Err("Peroun is shutting down".to_string());
        }
        if let Some(existing) = lock(&self.shared.inner).sidecar.clone() {
            return Ok(existing);
        }
        let spec = &self.shared.spec;
        let node = lock(&self.shared.node).clone();
        let node = node.ok_or_else(|| {
            let looked = spec
                .searched
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            format!("Node.js not found; looked in: {looked}")
        })?;
        if !spec.script.is_file() {
            return Err(SIDECAR_NOT_BUILT.to_string());
        }
        let sidecar = self.shared.spawn_sidecar(&node)?;
        let init = self.shared.request(&sidecar, "initialize", json!({}));
        if let Err(e) = init {
            {
                let mut inner = lock(&self.shared.inner);
                if inner
                    .sidecar
                    .as_ref()
                    .is_some_and(|s| s.generation == sidecar.generation)
                {
                    inner.sidecar = None;
                }
            }
            sidecar.force_kill();
            return Err(format!("agent sidecar did not start: {e}"));
        }
        Ok(sidecar)
    }
}

impl Drop for AgentHost {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl Shared {
    fn spawn_sidecar(self: &Arc<Self>, node: &Path) -> Result<Arc<Sidecar>, String> {
        let mut command = Command::new(node);
        let own: Vec<(std::ffi::OsString, std::ffi::OsString)> = std::env::vars_os().collect();
        for (name, _) in &own {
            if name.to_str().is_some_and(is_loader_or_prefixed) {
                command.env_remove(name);
            }
        }
        command
            .arg(&self.spec.script)
            .envs(sidecar_vars(&own, &self.spec.env))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for name in std::env::vars_os()
            .map(|(k, _)| k)
            .chain(self.spec.env.iter().map(|(k, _)| k.into()))
        {
            if is_session_var(&name) {
                command.env_remove(name);
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        let mut child = command
            .spawn()
            .map_err(|e| format!("could not start Node.js at {}: {e}", node.display()))?;
        #[cfg(windows)]
        let job = hold_in_job(child.id());
        let (Some(stdin), Some(stdout), Some(stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            let _ = child.kill();
            return Err("could not open the agent sidecar's pipes".to_string());
        };
        let generation = {
            let mut inner = lock(&self.inner);
            inner.generation += 1;
            inner.generation
        };
        let pid = child.id();
        let sidecar = Arc::new(Sidecar {
            generation,
            pid,
            done: AtomicBool::new(false),
            agents_ended: AtomicBool::new(false),
            stdin: Mutex::new(Some(stdin)),
            child: Mutex::new(child),
            pending: Mutex::new(Some(HashMap::new())),
            next_id: AtomicU64::new(1),
            #[cfg(windows)]
            job: Mutex::new(job),
        });
        lock(&self.inner).sidecar = Some(Arc::clone(&sidecar));
        let (shared, sc) = (Arc::clone(self), Arc::clone(&sidecar));
        let spawned = std::thread::Builder::new()
            .name("peroun-agent-reader".to_string())
            .spawn(move || shared.read_loop(&sc, stdout));
        std::thread::Builder::new()
            .name("peroun-agent-stderr".to_string())
            .spawn(move || log_stderr(stderr))
            .ok();
        if let Err(e) = spawned {
            sidecar.force_kill();
            sidecar.end_job();
            lock(&self.inner).sidecar = None;
            return Err(format!("could not start the agent reader: {e}"));
        }
        Ok(sidecar)
    }

    fn read_loop(&self, sidecar: &Arc<Sidecar>, stdout: impl std::io::Read) {
        let mut reader = BufReader::new(stdout);
        let mut buf = Vec::new();
        loop {
            match rpc::read_line(&mut reader, &mut buf) {
                Ok(Line::Data) => self.dispatch(sidecar, &buf),
                Ok(Line::TooLong) => eprintln!("[agent] dropped an oversized protocol line"),
                Ok(Line::Eof) | Err(_) => break,
            }
        }
        self.on_exit(sidecar);
    }

    fn dispatch(&self, sidecar: &Sidecar, line: &[u8]) {
        match rpc::parse(line) {
            Incoming::Response { id, result } => {
                let tx = lock(&sidecar.pending)
                    .as_mut()
                    .and_then(|pending| pending.remove(&id));
                if let Some(tx) = tx {
                    let _ = tx.send(result);
                }
            }
            Incoming::Event { key, event } => {
                if let Some((seq, event, change)) =
                    self.apply_event(sidecar.generation, &key, event)
                {
                    self.emit_event(&key, event, seq);
                    self.tell(change);
                }
            }
            Incoming::Process {
                pid,
                start_ms,
                running,
            } => {
                let mut inner = lock(&self.inner);
                let generation = sidecar.generation;
                inner
                    .agent_pids
                    .retain(|(g, p)| !(*g == generation && p.pid == pid));
                if running {
                    inner
                        .agent_pids
                        .push((generation, AgentPid { pid, start_ms }));
                }
            }
            Incoming::Ignored => {}
        }
    }

    fn emit_event(&self, key: &str, event: Value, seq: u64) {
        if !self.stopping.load(Ordering::SeqCst) {
            let event = for_page(event);
            (self.emit)(
                "agent-event",
                json!({ "sessionKey": key, "event": event, "seq": seq }),
            );
        }
    }

    fn record(&self, key: &str, event: Value) {
        lock(&self.inner).record(key, event);
    }

    fn notice(&self, key: &str, text: String) {
        let event = json!({ "kind": "notice", "text": text });
        let seq = lock(&self.inner).record(key, event.clone());
        if let Some(seq) = seq {
            self.emit_event(key, event, seq);
        }
    }

    // Returns None for a session this sidecar does not own, so nothing crosses sessions;
    // otherwise records the event and returns it with its sequence number. The default agent's
    // mode list applies to its own sessions only.
    fn apply_event(
        &self,
        generation: u64,
        key: &str,
        mut event: Value,
    ) -> Option<(u64, Value, Option<TurnChange>)> {
        let mut inner = lock(&self.inner);
        let session = inner
            .sessions
            .iter_mut()
            .find(|s| s.live.key == key && s.generation == generation)?;
        if !session.is_acp() {
            drop_disallowed_mode_updates(&mut event);
        }
        let live = &mut session.live;
        let from = live.state.clone();
        match event["kind"].as_str() {
            // A ready event while idle starts a turn the agent began by itself.
            Some("ready") => {
                let known = live.agent_session_id.is_some();
                live.agent_session_id = event["agentSessionId"].as_str().map(str::to_string);
                if live.state == "starting" {
                    live.state = "ready".to_string();
                } else if live.state == "ready" && known {
                    live.state = "running".to_string();
                }
            }
            Some("turnEnd") if live.state != "closed" => live.state = "ready".to_string(),
            // Held messages come back only when no turn of theirs started.
            Some("promptsReturned") if live.state == "running" => {
                live.state = "ready".to_string();
            }
            Some("permissionRequest" | "questionRequest" | "planRequest")
                if live.state != "closed" =>
            {
                live.state = "waiting".to_string();
            }
            Some("requestCancelled") if live.state == "waiting" => {
                live.state = "running".to_string();
            }
            Some("closed") => live.state = "closed".to_string(),
            _ => {}
        }
        let change = TurnChange::of(live, &from);
        let seq = inner.record(key, event.clone())?;
        Some((seq, event, change))
    }

    fn tell(&self, changes: impl IntoIterator<Item = TurnChange>) {
        let mut changes = changes.into_iter().peekable();
        if changes.peek().is_none() {
            return;
        }
        let observers = lock(&self.observers).clone();
        for change in changes {
            for observer in &observers {
                observer(&change);
            }
        }
    }

    fn on_exit(&self, sidecar: &Arc<Sidecar>) {
        {
            // Before the wait, so the group id cannot have been reused yet.
            let mut child = lock(&sidecar.child);
            kill_tree(sidecar.pid);
            let _ = child.kill();
            let _ = child.wait();
            sidecar.done.store(true, Ordering::SeqCst);
        }
        // Dropping the senders wakes every waiting request.
        lock(&sidecar.pending).take();
        let (closed, agents, changes) = {
            let mut inner = lock(&self.inner);
            if inner
                .sidecar
                .as_ref()
                .is_some_and(|s| s.generation == sidecar.generation)
            {
                inner.sidecar = None;
            }
            let (ended, kept) = std::mem::take(&mut inner.agent_pids)
                .into_iter()
                .partition(|(g, _)| *g == sidecar.generation);
            inner.agent_pids = kept;
            let mut changes = Vec::new();
            let keys: Vec<String> = inner
                .sessions
                .iter_mut()
                .filter(|s| s.generation == sidecar.generation && s.live.state != "closed")
                .map(|s| {
                    let from = std::mem::replace(&mut s.live.state, "closed".to_string());
                    changes.extend(TurnChange::of(&s.live, &from));
                    s.live.key.clone()
                })
                .collect();
            let closed: Vec<(String, u64)> = keys
                .into_iter()
                .filter_map(|key| {
                    let seq = inner.record(&key, exit_event())?;
                    Some((key, seq))
                })
                .collect();
            (closed, ended, changes)
        };
        end_agents(agents);
        sidecar.end_job();
        sidecar.agents_ended.store(true, Ordering::SeqCst);
        for (key, seq) in closed {
            self.emit_event(&key, exit_event(), seq);
        }
        self.tell(changes);
    }

    // Each entry is taken out of the list before its tree is ended, so none is ended twice.
    fn end_all_agents(&self) {
        let agents = std::mem::take(&mut lock(&self.inner).agent_pids);
        end_agents(agents);
    }

    fn request(&self, sidecar: &Sidecar, method: &str, params: Value) -> Result<Value, String> {
        self.request_within(sidecar, method, params, self.timeout)
    }

    // A longer time-out shrinks with the host's own, so tests can shorten every one alike.
    fn scaled(&self, timeout: Duration) -> Duration {
        timeout.mul_f64(self.timeout.as_secs_f64() / REQUEST_TIMEOUT.as_secs_f64())
    }

    fn request_within(
        &self,
        sidecar: &Sidecar,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, String> {
        let id = sidecar.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        match lock(&sidecar.pending).as_mut() {
            Some(pending) => pending.insert(id, tx),
            None => return Err(EXIT_REASON.to_string()),
        };
        let line = rpc::request_line(id, method, params);
        let written = {
            match lock(&sidecar.stdin).as_mut() {
                Some(stdin) => stdin.write_all(&line).and_then(|()| stdin.flush()),
                None => Err(std::io::ErrorKind::BrokenPipe.into()),
            }
        };
        if written.is_err() {
            self.forget(sidecar, id);
            return Err(EXIT_REASON.to_string());
        }
        match rx.recv_timeout(timeout) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => {
                self.forget(sidecar, id);
                Err(format!(
                    "{method} timed out after {} s",
                    timeout.as_secs_f32()
                ))
            }
            Err(RecvTimeoutError::Disconnected) => Err(EXIT_REASON.to_string()),
        }
    }

    fn forget(&self, sidecar: &Sidecar, id: u64) {
        if let Some(pending) = lock(&sidecar.pending).as_mut() {
            pending.remove(&id);
        }
    }

    // Applies `next` to the session's state before the request is sent, so a fast event
    // from the sidecar is never overwritten. Returns the previous state for a revert.
    fn transition(
        &self,
        key: &str,
        next: impl FnOnce(&str) -> Option<&'static str>,
    ) -> Result<(Arc<Sidecar>, String), String> {
        let (begun, change) = {
            let mut inner = lock(&self.inner);
            let begun = transition_in(&mut inner, key, next)?;
            let change = changed(&inner, key, &begun.1);
            (begun, change)
        };
        self.tell(change);
        Ok(begun)
    }

    // The id check, its record and the state change share one lock, so no two prompts share an id.
    fn begin_prompt(
        &self,
        key: &str,
        uuid: Option<&str>,
    ) -> Result<(Arc<Sidecar>, String), String> {
        let mut inner = lock(&self.inner);
        if let Some(id) = uuid
            && inner
                .sessions
                .iter()
                .any(|s| s.live.key == key && s.used_ids.set.contains(id))
        {
            return Err(AttachError::UsedId.into());
        }
        if inner
            .sessions
            .iter()
            .any(|s| s.live.key == key && s.rewinding)
        {
            return Err(REWINDING.to_string());
        }
        let begun = transition_in(&mut inner, key, |_| Some("running"))?;
        if let Some(id) = uuid
            && let Some(session) = inner.sessions.iter_mut().find(|s| s.live.key == key)
        {
            session.used_ids.insert(id);
        }
        let change = changed(&inner, key, &begun.1);
        drop(inner);
        self.tell(change);
        Ok(begun)
    }

    // Marks the session as rewinding unless it is busy; one rewind runs at a time.
    fn begin_rewind(&self, key: &str) -> Result<Option<&'static str>, String> {
        let mut inner = lock(&self.inner);
        let session = inner
            .sessions
            .iter_mut()
            .find(|s| s.live.key == key)
            .ok_or_else(|| format!("unknown session {key}"))?;
        if let Some(reason) = session_busy(session) {
            return Ok(Some(reason));
        }
        session.rewinding = true;
        Ok(None)
    }

    fn revert(&self, key: &str, expected: &str, previous: &str) {
        let change = {
            let mut inner = lock(&self.inner);
            inner
                .sessions
                .iter_mut()
                .find(|s| s.live.key == key && s.live.state == expected)
                .and_then(|session| {
                    session.live.state = previous.to_string();
                    TurnChange::of(&session.live, expected)
                })
        };
        self.tell(change);
    }
}

fn changed(inner: &Inner, key: &str, from: &str) -> Option<TurnChange> {
    let session = inner.sessions.iter().find(|s| s.live.key == key)?;
    TurnChange::of(&session.live, from)
}

fn transition_in(
    inner: &mut Inner,
    key: &str,
    next: impl FnOnce(&str) -> Option<&'static str>,
) -> Result<(Arc<Sidecar>, String), String> {
    let sidecar = inner.sidecar.clone();
    let session = inner
        .sessions
        .iter_mut()
        .find(|s| s.live.key == key)
        .ok_or_else(|| format!("unknown session {key}"))?;
    let previous = session.live.state.clone();
    if previous == "closed" {
        return Err("session is closed".to_string());
    }
    let sidecar = sidecar
        .filter(|s| s.generation == session.generation)
        .ok_or_else(|| EXIT_REASON.to_string())?;
    if let Some(state) = next(&previous) {
        session.live.state = state.to_string();
    }
    Ok((sidecar, previous))
}

struct Rewinding<'a> {
    shared: &'a Shared,
    key: &'a str,
}

impl Drop for Rewinding<'_> {
    fn drop(&mut self) {
        if let Some(session) = lock(&self.shared.inner)
            .sessions
            .iter_mut()
            .find(|s| s.live.key == self.key)
        {
            session.rewinding = false;
        }
    }
}

fn session_busy(session: &Session) -> Option<&'static str> {
    busy_reason(&session.live.state).or(session.rewinding.then_some(STOP_FIRST))
}

fn busy_reason(state: &str) -> Option<&'static str> {
    match state {
        "ready" => None,
        "closed" => Some("Restart the session first"),
        "starting" => Some("The session has not started yet"),
        _ => Some(STOP_FIRST),
    }
}

fn check_task_id(id: &str) -> Result<(), String> {
    let count = id.chars().count();
    if (1..=MAX_TASK_ID_CHARS).contains(&count) && !id.chars().any(char::is_control) {
        Ok(())
    } else {
        Err(BAD_TASK_ID.to_string())
    }
}

fn same_env_name(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

fn is_loader_or_prefixed(name: &str) -> bool {
    let prefix = peroun_paths::AGENT_ENV_PREFIX;
    peroun_paths::SIDECAR_LOADER_VARS
        .iter()
        .any(|v| same_env_name(v, name))
        || name
            .get(..prefix.len())
            .is_some_and(|head| same_env_name(head, prefix))
}

// The app's own variables overlaid with the spec's, each loader variable moved aside so the
// sidecar's `node` never loads with it and the agents get it back.
fn sidecar_vars(
    own: &[(std::ffi::OsString, std::ffi::OsString)],
    spec: &[(String, String)],
) -> Vec<(String, String)> {
    let mut vars: Vec<(String, String)> = own
        .iter()
        .filter_map(|(k, v)| Some((k.to_str()?.to_string(), v.to_str()?.to_string())))
        .collect();
    for (name, value) in spec {
        match vars.iter_mut().find(|(k, _)| same_env_name(k, name)) {
            Some(entry) => entry.1.clone_from(value),
            None => vars.push((name.clone(), value.clone())),
        }
    }
    peroun_paths::sidecar_env(vars)
}

// The host holds the child's handle, so its pid cannot be reused before it joins.
#[cfg(windows)]
fn hold_in_job(pid: u32) -> Option<peroun_winproc::Job> {
    let job = peroun_winproc::Job::kill_on_close().and_then(|job| job.assign(pid).map(|()| job));
    match job {
        Ok(job) => Some(job),
        Err(e) => {
            eprintln!("[agent] warning: could not hold the sidecar's processes in a job: {e}");
            None
        }
    }
}

fn end_agents(agents: Vec<(u64, AgentPid)>) {
    end_agent_trees(agents.into_iter().map(|(_, entry)| entry).collect());
}

fn exit_event() -> Value {
    json!({ "kind": "closed", "reason": EXIT_REASON })
}

fn log_stderr(stderr: impl std::io::Read) {
    let mut reader = BufReader::new(stderr);
    let mut buf = Vec::new();
    while let Ok(line) = rpc::read_line(&mut reader, &mut buf) {
        match line {
            Line::Data => eprintln!("[agent] {}", String::from_utf8_lossy(&buf)),
            Line::TooLong => eprintln!("[agent] (oversized line dropped)"),
            Line::Eof => break,
        }
    }
}

/// What refuses another agent's start before anything runs, so no consent is asked for it.
pub(crate) fn check_agent_start(req: &StartRequest) -> Result<(), String> {
    check_agent_start_on(req, false)
}

// On a resolved connection the profile is the connection's, so only the mode is refused.
fn check_agent_start_on(req: &StartRequest, on_connection: bool) -> Result<(), String> {
    // A share would be opened by the checks below, a network call before any refusal.
    if !peroun_index::is_plain_local_folder(&req.cwd) {
        return Err(NOT_LOCAL.to_string());
    }
    let refusal = if on_connection {
        mode_refusal(req)
    } else {
        start_refusal(
            req,
            req.agent_id.as_deref().and_then(peroun_agents::table::row),
        )
    };
    if let Some(line) = refusal {
        return Err(line.to_string());
    }
    if let Some(id) = &req.resume_id
        && !valid_acp_session_id(id)
    {
        return Err("invalid session id to resume".to_string());
    }
    check_cwd(&req.cwd)
}

fn check_cwd(cwd: &str) -> Result<(), String> {
    let path = Path::new(cwd);
    if !path.is_absolute() || !path.is_dir() {
        return Err(format!(
            "working directory is not an existing absolute path: {cwd}"
        ));
    }
    Ok(())
}

fn same_launch(a: &Launch, b: &Launch) -> bool {
    a.agent_id == b.agent_id && a.program == b.program && a.args == b.args
}

fn agent_params(launch: &Launch, env: Option<&ConnectionEnv>, connection: Option<&str>) -> Value {
    let mut params = json!({
        "program": launch.program.to_string_lossy(),
        "args": launch.args,
        "name": launch.name,
    });
    if let Some(env) = env {
        let set: serde_json::Map<String, Value> =
            env.set.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
        params["env"] = Value::Object(set);
        params["unset"] = json!(env.unset);
        params["unsetPrefixes"] = json!(env.unset_prefixes);
        if let Some(id) = connection {
            params["connection"] = json!(id);
        }
    }
    params
}

fn is_profile(req: &StartRequest) -> bool {
    req.profile_id
        .as_deref()
        .is_some_and(|id| id != crate::profiles::INHERIT_ID)
}

/// A sign-in method's arguments and variables stay in the core: the page never gets them.
pub(crate) fn without_method_launch(methods: &mut Value) {
    for method in methods.as_array_mut().into_iter().flatten() {
        if let Some(fields) = method.as_object_mut() {
            fields.remove("args");
            fields.remove("env");
        }
    }
}

fn for_page(mut event: Value) -> Value {
    if event["kind"] == "authRequired" {
        without_method_launch(&mut event["methods"]);
    }
    event
}

fn start_params(
    key: &str,
    req: &StartRequest,
    claude: &Path,
    settings: Option<Value>,
    inherit_env: &[(String, String)],
) -> Value {
    let profile = is_profile(req);
    let mut params = json!({
        "sessionKey": key,
        "cwd": req.cwd,
        "claudePath": claude.to_string_lossy(),
    });
    if let Some(id) = &req.resume_id {
        params["resumeId"] = json!(id);
    }
    if let Some(mode) = &req.permission_mode {
        params["permissionMode"] = json!(mode);
    }
    params["connection"] = json!(
        req.profile_id
            .as_deref()
            .unwrap_or(crate::profiles::INHERIT_ID)
    );
    if profile {
        params["stripAuthEnv"] = json!(true);
        if let Some(settings) = &settings {
            params["keepEnv"] = json!(crate::profiles::keep_env(settings));
        }
    } else if !inherit_env.is_empty() {
        let vars: serde_json::Map<String, Value> = inherit_env
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        params["env"] = Value::Object(vars);
    }
    if let Some(settings) = settings {
        params["settings"] = settings;
    }
    params
}

#[cfg(test)]
mod mode_tests {
    use super::*;

    fn host() -> AgentHost {
        let spec = SidecarSpec {
            node: None,
            searched: Vec::new(),
            script: PathBuf::from("/nonexistent/sidecar.js"),
            env: Vec::new(),
        };
        AgentHost::new(spec, |_, _| {})
    }

    #[test]
    fn bypass_is_never_sent() {
        let dir = tempfile::tempdir().unwrap();
        let req = StartRequest {
            cwd: dir.path().to_string_lossy().into_owned(),
            resume_id: None,
            permission_mode: Some(BYPASS_MODE.to_string()),
            profile_id: None,
            agent_id: None,
        };
        let err = host().start(req, Path::new("/x/claude"), None).unwrap_err();
        assert!(err.contains("not allowed"), "{err}");
        let err = host().set_mode("s-1", BYPASS_MODE).unwrap_err();
        assert!(err.contains("not allowed"), "{err}");
        assert!(!valid_permission_mode(BYPASS_MODE));
        assert!(PERMISSION_MODES.iter().all(|m| valid_permission_mode(m)));
    }

    #[test]
    fn bad_models_and_effort_levels_never_reach_the_sidecar() {
        let err = host().set_model("s-1", "two words").unwrap_err();
        assert!(err.contains("not a model id"), "{err}");
        let err = host().set_effort("s-1", "huge").unwrap_err();
        assert!(err.contains("not allowed"), "{err}");
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;

    fn session() -> Session {
        let live = LiveSession {
            key: "s-1".into(),
            cwd: "/tmp".into(),
            resume_id: None,
            agent_session_id: None,
            profile_id: None,
            permission_mode: None,
            model: None,
            state: "ready".into(),
            agent_id: None,
        };
        Session::new(live, 1)
    }

    #[test]
    fn an_agent_history_counts_what_its_deltas_freed() {
        let mut s = session();
        s.live.agent_id = Some("custom-1".into());
        let delta = json!({ "kind": "textDelta", "messageId": "m1", "text": "abc" });
        s.record(1, delta.clone());
        assert_eq!(s.kept_bytes, entry_bytes(1, &delta));
        let message = json!({ "kind": "assistantMessage", "messageId": "m1" });
        s.record(2, message.clone());
        assert_eq!(s.kept_bytes, entry_bytes(2, &message));
        let shown = serde_json::to_vec(&json!({ "seq": 2, "event": message })).unwrap();
        assert_eq!(entry_bytes(2, &message), shown.len());
    }

    #[test]
    fn finished_message_replaces_its_deltas() {
        let mut s = session();
        s.record(
            1,
            json!({ "kind": "textDelta", "messageId": "m1", "text": "a" }),
        );
        s.record(
            2,
            json!({ "kind": "textDelta", "messageId": "m2", "text": "b" }),
        );
        s.record(
            3,
            json!({ "kind": "textDelta", "messageId": "m1", "text": "c" }),
        );
        s.record(
            4,
            json!({ "kind": "assistantMessage", "messageId": "m1", "blocks": [] }),
        );
        let left: Vec<u64> = s.history.iter().map(|(seq, _)| *seq).collect();
        assert_eq!(left, [2, 4]);
    }

    #[test]
    fn closed_agent_sessions_share_one_bound_oldest_closed_first() {
        let mut inner = Inner::default();
        for key in ["s-1", "s-2", "s-3"] {
            let mut s = session();
            s.live.key = key.into();
            s.live.agent_id = Some("custom-1".into());
            inner.sessions.push(s);
        }
        let text = json!({ "kind": "notice", "text": "x".repeat(1_000) });
        for key in ["s-1", "s-2", "s-3"] {
            for _ in 0..3 {
                inner.record(key, text.clone()).unwrap();
            }
        }
        let closed = json!({ "kind": "closed", "reason": "fake" });
        inner.record("s-2", closed.clone()).unwrap();
        inner.record("s-1", closed.clone()).unwrap();
        let kept = |inner: &Inner, key: &str| {
            let s = inner.sessions.iter().find(|s| s.live.key == key).unwrap();
            (s.history.len(), s.kept_bytes)
        };
        let one = kept(&inner, "s-1").1;
        inner.trim_closed_to(one + 100);
        assert_eq!(kept(&inner, "s-2").0, 1);
        assert_eq!(kept(&inner, "s-2").1, entry_bytes(10, &closed));
        assert_eq!(kept(&inner, "s-1"), (4, one));
        assert_eq!(kept(&inner, "s-3").0, 3);
    }

    #[test]
    fn history_is_bounded_oldest_first() {
        let mut s = session();
        for seq in 0..(HISTORY_LIMIT as u64 + 5) {
            s.record(seq, json!({ "kind": "notice", "text": "n" }));
        }
        assert_eq!(s.history.len(), HISTORY_LIMIT);
        assert_eq!(s.history.front().unwrap().0, 5);
    }
}

#[cfg(test)]
mod start_params_tests {
    use super::*;

    fn request() -> StartRequest {
        StartRequest {
            cwd: "/tmp".into(),
            resume_id: None,
            permission_mode: None,
            profile_id: None,
            agent_id: None,
        }
    }

    fn with_profile(id: &str) -> StartRequest {
        StartRequest {
            profile_id: Some(id.into()),
            ..request()
        }
    }

    #[test]
    fn strip_auth_env_only_for_a_profile() {
        let claude = Path::new("/bin/claude");
        let none = start_params("s-1", &request(), claude, None, &[]);
        assert!(none.get("stripAuthEnv").is_none());
        assert!(none.get("settings").is_none());
        let settings = Some(json!({ "env": {} }));
        let inherit = start_params("s-1", &request(), claude, settings.clone(), &[]);
        assert!(inherit.get("stripAuthEnv").is_none());
        assert_eq!(inherit["settings"], json!({ "env": {} }));
        let named = start_params("s-1", &with_profile("inherit"), claude, None, &[]);
        assert!(named.get("stripAuthEnv").is_none());
        let some = start_params("s-1", &with_profile("gw"), claude, settings, &[]);
        assert_eq!(some["stripAuthEnv"], true);
        assert_eq!(some["settings"], json!({ "env": {} }));
        assert_eq!(some["keepEnv"], json!([]));
    }

    #[test]
    fn the_connection_id_goes_with_every_start() {
        let claude = Path::new("/bin/claude");
        let own = start_params("s-1", &request(), claude, None, &[]);
        assert_eq!(own["connection"], "inherit");
        let account = start_params("s-1", &with_profile("acct-fake-1"), claude, None, &[]);
        assert_eq!(account["connection"], "acct-fake-1");
    }

    #[test]
    fn cloud_profiles_send_their_own_keep_list() {
        let claude = Path::new("/bin/claude");
        let bedrock =
            json!({ "env": { "CLAUDE_CODE_USE_BEDROCK": "1", "CLAUDE_CODE_USE_VERTEX": "" } });
        let p = start_params("s-1", &with_profile("b"), claude, Some(bedrock), &[]);
        assert_eq!(
            p["keepEnv"],
            json!([
                "ANTHROPIC_BEDROCK_",
                "ANTHROPIC_SMALL_FAST_MODEL_AWS_REGION"
            ])
        );
        let vertex =
            json!({ "env": { "CLAUDE_CODE_USE_VERTEX": "1", "CLAUDE_CODE_USE_BEDROCK": "" } });
        let p = start_params("s-1", &with_profile("v"), claude, Some(vertex.clone()), &[]);
        assert_eq!(p["keepEnv"], json!(["ANTHROPIC_VERTEX_"]));
        let inherit = start_params("s-1", &request(), claude, Some(vertex), &[]);
        assert!(inherit.get("keepEnv").is_none());
    }

    #[test]
    fn login_shell_vars_go_only_to_inherit_sessions() {
        let claude = Path::new("/bin/claude");
        let vars = [("ANTHROPIC_MODEL".to_string(), "m".to_string())];
        let inherit = start_params("s-1", &request(), claude, None, &vars);
        assert_eq!(inherit["env"], json!({ "ANTHROPIC_MODEL": "m" }));
        let profile = start_params("s-1", &with_profile("gw"), claude, None, &vars);
        assert!(profile.get("env").is_none());
        assert!(
            start_params("s-1", &request(), claude, None, &[])
                .get("env")
                .is_none()
        );
    }
}
