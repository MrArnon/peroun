//! The default agent's own account: its state, signing in and out, and the stored default
//! connection.

use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_edit::files::{SystemTrash, Trash};
use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use super::agent_account::{self, AgentAccountDeps, AgentSignedOut};
use super::signin::{SignInTabState, SignedOut, TerminalOpened};
use crate::config::confirm::{confirm_fits, shown};
use crate::config::consent::ask;
use crate::editor::consent::{EditConsent, NativeConsent};
use crate::profiles::{CREDENTIAL_ENV, ENDPOINT_ENV, INHERIT_ID, PROVIDER_SWITCHES, ProfileKind};
use crate::{AppState, ProfileStore, PtyHub, PtySpec, Runs};

/// The event a sign-in in progress sends to the page.
pub const ACCOUNT_SIGN_IN_EVENT: &str = "account-sign-in";
pub const ACCOUNT_SIGN_IN_MS: u64 = 600_000;
pub const ACCOUNT_OUTPUT_MAX: usize = 65_536;
pub const ACCOUNT_HELP_MS: u64 = 21_000;
pub const ACCOUNT_STATUS_POLL_MS: u64 = 5_000;
pub const ACCOUNT_CODE_MIN: usize = 8;
pub const ACCOUNT_CODE_MAX: usize = 512;
pub const ACCOUNT_DONE_DRAIN_MS: u64 = 2_000;
pub const ACCOUNT_CANCEL_MS: u64 = 1_000;
pub const ACCOUNT_TAB_KEEP_MS: u64 = 60_000;
/// The plain login's choice when the login's help lists no option.
pub const PLAIN_CHOICE: &str = "plain";

const STATUS_MS: u64 = 30_000;
const LOGOUT_MS: u64 = 30_000;
const VERSION_MS: u64 = 5_000;
const ADDRESS_MAX: usize = 2_048;
const MESSAGE_MAX: usize = 300;
// A partial line that stays unanswered this long is the program asking something.
const PROMPT_SETTLE: Duration = Duration::from_millis(500);
const POLL: Duration = Duration::from_millis(20);
const DRAIN: Duration = Duration::from_secs(2);

const STATUS_ARGS: [&str; 2] = ["auth", "status"];
const LOGIN_ARGS: [&str; 2] = ["auth", "login"];
const LOGOUT_ARGS: [&str; 2] = ["auth", "logout"];
const AUTH_HELP_ARGS: [&str; 2] = ["auth", "--help"];
const LOGIN_HELP_ARGS: [&str; 3] = ["auth", "login", "--help"];
const VISIT_LINE: &str = "If the browser didn't open, visit:";
const WAITING_PROMPT: &str = "Paste code here if prompted >";
const COULD_NOT: &str = "Couldn't log in:";
const CTRL_C: &[u8] = b"\x03";

struct Choice {
    id: &'static str,
    label: &'static str,
    option: &'static str,
}

const CHOICES: [Choice; 3] = [
    Choice {
        id: "subscription",
        label: "Subscription account",
        option: "--claudeai",
    },
    Choice {
        id: "organization",
        label: "Organization account (SSO)",
        option: "--sso",
    },
    Choice {
        id: "console",
        label: "Developer console account",
        option: "--console",
    },
];

const PLAIN_LABEL: &str = "Sign in";

const TEXT_IN_A_TERMINAL: &str = "This agent signs in in a terminal";
const TEXT_NO_CODE: &str = "This sign-in takes no code here";
const AGENT_KEY: &str = "agent:";
const TEXT_NO_LOGIN: &str = "This agent offers no sign-in Peroun can run; sign in from a terminal";
const TEXT_NO_ANSWER: &str = "The agent did not answer; try again.";
const TEXT_STILL_ENDING: &str = "The last sign-in is still ending; try again.";
const TEXT_NOT_WAITING: &str = "The sign-in is not waiting for a code.";
const TEXT_ENDED: &str = "This sign-in has ended.";
const TEXT_CODE_FAILED: &str = "The agent did not accept the code";
const TEXT_UNKNOWN_CHOICE: &str = "This sign-in choice is not offered";
const TEXT_SIGNED_IN: &str = "This connection is signed in already";
const TEXT_CANCELLED: &str = "Cancelled";
const TEXT_TOO_LONG: &str = "Signing in took too long";
const TEXT_NOT_FINISHED: &str = "The sign-in did not finish";
const TEXT_NOT_STARTED: &str = "The agent program could not be started";
const TEXT_NOT_ACCOUNT: &str = "Not an account connection";
pub(crate) const TEXT_SIGN_OUT: &str = "Its sessions stop working until you sign in again.";
const TEXT_NO_PROGRAM: &str = "The agent program was not found";
const TEXT_NO_FOLDER: &str = "This connection's folder cannot be used";
pub(crate) const WHY_NO_PROGRAM: &str = "the agent program was not found";
const WHY_NO_FOLDER: &str = "its folder cannot be used";
const TEXT_ANYWAY: &str = "If it is still signed in, sign it out in a terminal first.";
const TRASH_ANYWAY: &str = "Delete the connection and move its folder to the Trash anyway?";
pub(crate) const FOR_GOOD_ANYWAY: &str =
    "Delete the connection and remove its folder for good anyway?";
const DELETE_ANYWAY: &str = "Delete anyway";
const TEXT_STARTING: &str = "Peroun is still starting";
const TEXT_NOT_A_CODE: &str = "This does not look like a sign-in code.";
const TEXT_PASTE_IN_TERMINAL: &str = "Paste it in the terminal";
const TEXT_NOT_A_TAB: &str = "Not a sign-in tab";
const ANOTHER_PROVIDER: &str = "another provider";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AccountState {
    SignedIn,
    SignedOut,
    Unknown,
    NotChecked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AccountKind {
    Subscription,
    Organization,
    Console,
    Key,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountStatus {
    pub state: AccountState,
    pub kind: Option<AccountKind>,
    pub routed: Option<String>,
    /// What to do about a state that reads as no answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl AccountStatus {
    pub(crate) fn unknown() -> AccountStatus {
        AccountStatus::of(AccountState::Unknown)
    }

    pub(crate) fn of(state: AccountState) -> AccountStatus {
        AccountStatus {
            state,
            kind: None,
            routed: None,
            message: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountChoice {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginStarted {
    pub login_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SignInPhase {
    Url,
    Done,
    Failed,
    Fallback,
    CodeRefused,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSignInEvent {
    pub login_id: String,
    pub phase: SignInPhase,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pty_id: Option<String>,
    /// On the `url` event: the agent said it could not open the browser.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_browser: bool,
}

/// What an account run borrows: the program, its whole environment, and the side effects the
/// tests replace.
pub struct AccountDeps<'a> {
    pub program: &'a Path,
    pub env: &'a [(String, String)],
    /// Never called: the agent opens its own pages.
    pub open_url: &'a dyn Fn(&str),
    pub consent: &'a dyn EditConsent,
    /// Kept for the record; the help decides what runs.
    pub version: &'a str,
    pub now: &'a dyn Fn() -> Instant,
    /// Opens the fallback tab for a choice and answers its pty id.
    pub open_tab: &'a dyn Fn(Option<&str>) -> Result<String, String>,
}

impl AccountDeps<'_> {
    fn elapsed_ms(&self, since: Instant) -> u64 {
        let ms = (self.now)().saturating_duration_since(since).as_millis();
        u64::try_from(ms).unwrap_or(u64::MAX)
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn same_name(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

/// A run of the program in its own process group (a job object on Windows), its output read on
/// two threads into one bounded channel.
struct Run {
    child: Child,
    output: Receiver<Vec<u8>>,
    #[cfg(windows)]
    job: Option<Arc<peroun_winproc::Job>>,
}

/// Stops a run's process group from another thread.
#[derive(Clone)]
struct Kill {
    pid: u32,
    #[cfg(windows)]
    job: Option<Arc<peroun_winproc::Job>>,
}

impl Kill {
    fn kill(&self) {
        #[cfg(windows)]
        if let Some(job) = &self.job {
            let _ = job.terminate();
            return;
        }
        crate::guard::kill_tree(self.pid);
    }
}

fn spawn(deps: &AccountDeps<'_>, args: &[&str], interactive: bool) -> Option<Run> {
    spawn_io(deps, args, interactive, interactive)
}

fn spawn_io(deps: &AccountDeps<'_>, args: &[&str], interactive: bool, errors: bool) -> Option<Run> {
    // The login waits on stdin for a pasted code; a closed stdin would end it at once.
    let stdin = if interactive {
        Stdio::piped()
    } else {
        Stdio::null()
    };
    let stderr = if errors {
        Stdio::piped()
    } else {
        Stdio::null()
    };
    let mut command = Command::new(deps.program);
    command
        .args(args)
        .env_clear()
        .envs(
            deps.env
                .iter()
                .filter(|(k, _)| !peroun_paths::is_nested_session_var(k.as_ref()))
                .map(|(k, v)| (k, v)),
        )
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(stderr);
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
    let mut child = command.spawn().ok()?;
    #[cfg(windows)]
    let job = peroun_winproc::Job::kill_on_close()
        .and_then(|job| job.assign(child.id()).map(|()| Arc::new(job)))
        .ok();
    let (tx, output) = sync_channel(64);
    if let Some(out) = child.stdout.take() {
        read_into(out, tx.clone());
    }
    if let Some(err) = child.stderr.take() {
        read_into(err, tx);
    }
    Some(Run {
        child,
        output,
        #[cfg(windows)]
        job,
    })
}

fn read_into(mut from: impl Read + Send + 'static, to: SyncSender<Vec<u8>>) {
    std::thread::spawn(move || {
        let mut buf = vec![0u8; 8192];
        loop {
            match from.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if to.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
    });
}

impl Run {
    /// Ends the program and everything it started.
    fn stop(&mut self) {
        #[cfg(windows)]
        if let Some(job) = &self.job {
            let _ = job.terminate();
        }
        crate::guard::kill_tree(self.child.id());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn exited(&mut self) -> Option<i32> {
        match self.child.try_wait() {
            Ok(Some(status)) => Some(status.code().unwrap_or(-1)),
            Ok(None) => None,
            Err(_) => Some(-1),
        }
    }

    fn kill(&self) -> Kill {
        Kill {
            pid: self.child.id(),
            #[cfg(windows)]
            job: self.job.clone(),
        }
    }
}

/// A run that only answers, read without blocking so a loop can watch it beside other work.
struct Quiet {
    run: Run,
    out: Vec<u8>,
    start: Instant,
    limit_ms: u64,
    exited: Option<(i32, Instant)>,
}

impl Quiet {
    fn start(deps: &AccountDeps<'_>, args: &[&str], limit_ms: u64) -> Option<Quiet> {
        Quiet::start_io(deps, args, limit_ms, false)
    }

    fn start_io(
        deps: &AccountDeps<'_>,
        args: &[&str],
        limit_ms: u64,
        errors: bool,
    ) -> Option<Quiet> {
        let start = (deps.now)();
        Some(Quiet {
            run: spawn_io(deps, args, false, errors)?,
            out: Vec::new(),
            start,
            limit_ms,
            exited: None,
        })
    }

    /// `None` while it runs; then its exit code and output, or `None` once it outlived its limit
    /// on the deps' clock (and was stopped).
    fn poll(&mut self, deps: &AccountDeps<'_>) -> Option<Option<(i32, String)>> {
        let closed = loop {
            match self.run.output.try_recv() {
                Ok(chunk) => keep_tail(&mut self.out, &chunk),
                Err(TryRecvError::Empty) => break false,
                Err(TryRecvError::Disconnected) => break true,
            }
        };
        if self.exited.is_none() {
            if let Some(code) = self.run.exited() {
                self.exited = Some((code, Instant::now()));
            } else if deps.elapsed_ms(self.start) > self.limit_ms {
                self.run.stop();
                return Some(None);
            }
        }
        let (code, at) = self.exited?;
        (closed || at.elapsed() >= DRAIN)
            .then(|| Some((code, String::from_utf8_lossy(&self.out).into_owned())))
    }
}

/// A run that only answers: its exit code and output, or `None` when it could not start or
/// outlived `limit_ms` on the deps' clock.
fn run_quiet(deps: &AccountDeps<'_>, args: &[&str], limit_ms: u64) -> Option<(i32, String)> {
    wait_quiet(deps, Quiet::start(deps, args, limit_ms)?)
}

/// [`run_quiet`] with what the program writes to its error output read too.
pub(crate) fn run_answer(
    deps: &AccountDeps<'_>,
    args: &[&str],
    limit_ms: u64,
) -> Option<(i32, String)> {
    wait_quiet(deps, Quiet::start_io(deps, args, limit_ms, true)?)
}

fn wait_quiet(deps: &AccountDeps<'_>, mut quiet: Quiet) -> Option<(i32, String)> {
    loop {
        if let Some(answer) = quiet.poll(deps) {
            return answer;
        }
        std::thread::sleep(POLL);
    }
}

/// Appends, keeping at most `ACCOUNT_OUTPUT_MAX` bytes: the newest.
fn keep_tail(kept: &mut Vec<u8>, chunk: &[u8]) {
    kept.extend_from_slice(chunk);
    if kept.len() > ACCOUNT_OUTPUT_MAX {
        kept.drain(..kept.len() - ACCOUNT_OUTPUT_MAX);
    }
}

/// The program's status, read by its known fields; anything else is unknown.
/// The row's ask: a connection whose own folder is missing or empty reads signed out with no
/// run, since a status run would write into it.
pub fn status_with(deps: &AccountDeps<'_>) -> AccountStatus {
    if fresh_folder(deps.env) {
        return AccountStatus::of(AccountState::SignedOut);
    }
    status_during_with(deps)
}

/// The status asked while a sign-in waits; it always runs when the help offers it.
pub fn status_during_with(deps: &AccountDeps<'_>) -> AccountStatus {
    if !offers_with(deps).is_ok_and(|o| o.status) {
        return AccountStatus::unknown();
    }
    match run_quiet(deps, &STATUS_ARGS, STATUS_MS) {
        Some((_, out)) => read_status(&out),
        None => AccountStatus::unknown(),
    }
}

fn fresh_folder(env: &[(String, String)]) -> bool {
    let dir = connection_key(env);
    if dir.is_empty() {
        return false;
    }
    match std::fs::read_dir(&dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

fn read_status(out: &str) -> AccountStatus {
    let Ok(Value::Object(answer)) = serde_json::from_str::<Value>(out.trim()) else {
        return AccountStatus::unknown();
    };
    let field = |name: &str| answer.get(name).and_then(Value::as_str);
    let (state, kind) = match answer.get("loggedIn") {
        Some(Value::Bool(false)) => (AccountState::SignedOut, None),
        Some(Value::Bool(true)) => {
            let kind = match (field("authMethod"), field("subscriptionType")) {
                (Some("api_key"), _) => Some(AccountKind::Key),
                (Some("claude.ai"), Some("enterprise")) => Some(AccountKind::Organization),
                (Some("claude.ai"), _) => Some(AccountKind::Subscription),
                _ => None,
            };
            (AccountState::SignedIn, kind)
        }
        _ => return AccountStatus::unknown(),
    };
    AccountStatus {
        kind,
        ..AccountStatus::of(state)
    }
}

fn is_set(value: &Value) -> bool {
    match value {
        Value::String(s) => !s.trim().is_empty(),
        Value::Null => false,
        Value::Bool(b) => *b,
        _ => true,
    }
}

/// Where "Use my settings" sends runs instead of the agent's own account: the base address's
/// host, "another provider" for a key, token, provider switch or key helper, else `None`. The
/// settings' value wins over the environment's, as the program reads them.
pub fn routed_with(
    user_settings_env: &Map<String, Value>,
    env: &[(String, String)],
) -> Option<String> {
    let lookup = |name: &str| -> Option<Value> {
        if let Some(v) = user_settings_env.get(name) {
            return Some(v.clone());
        }
        env.iter()
            .rev()
            .find(|(k, _)| same_name(k, name))
            .map(|(_, v)| Value::String(v.clone()))
    };
    if let Some(base) = lookup("ANTHROPIC_BASE_URL").filter(is_set) {
        let host = base
            .as_str()
            .and_then(|b| url::Url::parse(b.trim()).ok())
            .and_then(|u| u.host_str().map(String::from));
        return Some(host.unwrap_or_else(|| ANOTHER_PROVIDER.to_string()));
    }
    let switched =
        |name: &str| lookup(name).is_some_and(|v| is_set(&v) && v != "0" && v != "false");
    let elsewhere = CREDENTIAL_ENV
        .iter()
        .chain(ENDPOINT_ENV.iter())
        .any(|n| lookup(n).is_some_and(|v| is_set(&v)))
        || PROVIDER_SWITCHES.iter().any(|n| switched(n))
        || user_settings_env.get("apiKeyHelper").is_some_and(is_set);
    elsewhere.then(|| ANOTHER_PROVIDER.to_string())
}

/// The choices the login's help lists, in 1.1.0's order; the plain login when it lists none;
/// nothing when the help offers no sign-in here or did not answer.
pub fn choices_with(deps: &AccountDeps<'_>) -> Vec<AccountChoice> {
    let Some(offers) = offers_with(deps).ok().filter(Offers::signs_in) else {
        return Vec::new();
    };
    if offers.choices.is_empty() {
        return vec![AccountChoice {
            id: PLAIN_CHOICE.to_string(),
            label: PLAIN_LABEL.to_string(),
        }];
    }
    CHOICES
        .iter()
        .filter(|c| offers.choices.iter().any(|o| o == c.id))
        .map(|c| AccountChoice {
            id: c.id.to_string(),
            label: c.label.to_string(),
        })
        .collect()
}

/// What the program's help offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offers {
    pub login: bool,
    pub status: bool,
    pub logout: bool,
    pub choices: Vec<String>,
}

impl Offers {
    fn signs_in(&self) -> bool {
        self.login && self.status
    }

    fn takes(&self, choice: &str) -> bool {
        if self.choices.is_empty() {
            choice == PLAIN_CHOICE
        } else {
            self.choices.iter().any(|c| c == choice)
        }
    }
}

type HelpKey = (PathBuf, Option<SystemTime>);

fn help_cache() -> MutexGuard<'static, HashMap<HelpKey, Offers>> {
    static HELP: OnceLock<Mutex<HashMap<HelpKey, Offers>>> = OnceLock::new();
    lock(HELP.get_or_init(Mutex::default))
}

fn program_key(program: &Path) -> HelpKey {
    let modified = std::fs::metadata(program).and_then(|m| m.modified()).ok();
    (program.to_path_buf(), modified)
}

/// What the program's help offers, asked as the owner once per program and modification time;
/// `Err` when the help did not answer, which is asked again next time.
pub fn offers_with(deps: &AccountDeps<'_>) -> Result<Offers, String> {
    let key = program_key(deps.program);
    if let Some(offers) = help_cache().get(&key) {
        return Ok(offers.clone());
    }
    let env: Vec<(String, String)> = deps
        .env
        .iter()
        .filter(|(k, _)| {
            !["CLAUDE_CONFIG_DIR", "CLAUDE_SECURESTORAGE_CONFIG_DIR"]
                .iter()
                .any(|n| same_name(k, n))
        })
        .cloned()
        .collect();
    let owner = AccountDeps { env: &env, ..*deps };
    let no_answer = || TEXT_NO_ANSWER.to_string();
    let (code, auth) = run_quiet(&owner, &AUTH_HELP_ARGS, ACCOUNT_HELP_MS).ok_or_else(no_answer)?;
    let mut offers = read_auth_help(code, &auth);
    if offers.login {
        let (_, login) =
            run_quiet(&owner, &LOGIN_HELP_ARGS, ACCOUNT_HELP_MS).ok_or_else(no_answer)?;
        offers.choices = read_login_help(&login);
    }
    help_cache().insert(key, offers.clone());
    Ok(offers)
}

/// `text` starts with `word` and the word ends there.
fn word_at(text: &str, word: &str) -> bool {
    text.strip_prefix(word)
        .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
}

/// The first line reads `Usage: <program> <words…>`.
fn usage_of(text: &str, words: &str) -> bool {
    let first = text.lines().next().unwrap_or("").trim_end_matches('\r');
    first
        .strip_prefix("Usage: ")
        .and_then(|rest| rest.split_once(' '))
        .is_some_and(|(program, rest)| {
            !program.is_empty() && !program.contains(char::is_whitespace) && word_at(rest, words)
        })
}

/// An indented line starting with `word`.
fn listed(line: &str, word: &str) -> bool {
    let rest = line.trim_start();
    rest.len() < line.len() && word_at(rest, word)
}

fn read_auth_help(code: i32, text: &str) -> Offers {
    let mut offers = Offers {
        login: false,
        status: false,
        logout: false,
        choices: Vec::new(),
    };
    if code != 0 || !usage_of(text, "auth") {
        return offers;
    }
    let commands = text
        .lines()
        .skip_while(|l| !l.starts_with("Commands:"))
        .skip(1);
    for line in commands {
        offers.login |= listed(line, "login");
        offers.status |= listed(line, "status");
        offers.logout |= listed(line, "logout");
    }
    offers
}

fn read_login_help(text: &str) -> Vec<String> {
    if !usage_of(text, "auth login") {
        return Vec::new();
    }
    CHOICES
        .iter()
        .filter(|c| text.lines().any(|l| listed(l, c.option)))
        .map(|c| c.id.to_string())
        .collect()
}

/// A sign-in code, trimmed: 8 to 512 printable ASCII characters with exactly one `#` that has a
/// character on each side. The agent's printed address carries no state to bind it to.
pub fn check_code<'a>(code: &'a str, state: Option<&str>) -> Result<&'a str, String> {
    let _ = state;
    let code = code.trim();
    let printable = code.bytes().all(|b| (b'!'..=b'~').contains(&b));
    let hashed = code.matches('#').count() == 1 && !code.starts_with('#') && !code.ends_with('#');
    let sized = (ACCOUNT_CODE_MIN..=ACCOUNT_CODE_MAX).contains(&code.len());
    if printable && hashed && sized {
        Ok(code)
    } else {
        Err(TEXT_NOT_A_CODE.to_string())
    }
}

/// The login's arguments for a choice; the plain login for none or the plain choice.
fn login_args(choice: Option<&str>) -> Vec<&'static str> {
    let mut args = LOGIN_ARGS.to_vec();
    if let Some(c) = choice.and_then(|id| CHOICES.iter().find(|c| c.id == id)) {
        args.push(c.option);
    }
    args
}

/// Runs the program's logout; what went wrong, or `None` once it answered 0.
fn logout_failure(deps: &AccountDeps<'_>) -> Option<String> {
    match run_quiet(deps, &LOGOUT_ARGS, LOGOUT_MS) {
        Some((0, _)) => None,
        Some((code, _)) => Some(format!("the sign-out ended with code {code}")),
        None => Some("the agent program did not answer".to_string()),
    }
}

fn logout(deps: &AccountDeps<'_>) -> bool {
    logout_failure(deps).is_none()
}

/// Asks, then runs the program's own logout.
pub fn sign_out_with(deps: &AccountDeps<'_>, connection_name: &str) -> SignedOut {
    if !offers_with(deps).is_ok_and(|o| o.logout) {
        return SignedOut {
            supported: false,
            done: false,
        };
    }
    if !deps
        .consent
        .confirm_run(&sign_out_title(connection_name), TEXT_SIGN_OUT)
    {
        return SignedOut {
            supported: true,
            done: false,
        };
    }
    SignedOut {
        supported: true,
        done: logout(deps),
    }
}

pub(crate) fn sign_out_title(connection_name: &str) -> String {
    format!("Sign out of {}?", shown(connection_name, true))
}

/// What an account's runs never take from the owner's environment: the isolation policy's
/// names, the base address, and the owner's own configuration and secure storage folders.
fn account_removed() -> impl Iterator<Item = &'static str> {
    CREDENTIAL_ENV
        .into_iter()
        .chain(PROVIDER_SWITCHES)
        .chain(ENDPOINT_ENV)
        .chain([
            "ANTHROPIC_BASE_URL",
            "CLAUDE_CONFIG_DIR",
            "CLAUDE_SECURESTORAGE_CONFIG_DIR",
        ])
}

/// What a terminal tab of an account connection sets over Peroun's own environment, which the
/// tab inherits: every removed name blanked, and the configuration and secure storage folders
/// set to the account's own.
pub(crate) fn tab_env(folder: &Path) -> Vec<(String, String)> {
    let folder = folder.to_string_lossy().into_owned();
    account_removed()
        .map(|name| {
            let value = match name {
                "CLAUDE_CONFIG_DIR" | "CLAUDE_SECURESTORAGE_CONFIG_DIR" => folder.clone(),
                _ => String::new(),
            };
            (name.to_string(), value)
        })
        .collect()
}

/// The environment a connection's account runs get: the owner's for "inherit", else the
/// account's own folder with the isolation policy's names and the owner's folder removed.
/// Session variables of a surrounding agent are removed either way.
pub fn run_env_with(
    store: &ProfileStore,
    connection: &str,
    owner_env: &[(String, String)],
) -> Result<Vec<(String, String)>, String> {
    let mut env: Vec<(String, String)> = owner_env
        .iter()
        .filter(|(k, _)| !peroun_paths::is_nested_session_var(k.as_ref()))
        .cloned()
        .collect();
    if connection == INHERIT_ID {
        return Ok(env);
    }
    let profile = store.profile(connection)?;
    if !matches!(profile.kind, ProfileKind::Account { .. }) {
        return Err(TEXT_NOT_ACCOUNT.to_string());
    }
    let dir = store
        .config_dir_for(connection)
        .ok_or_else(|| TEXT_NO_FOLDER.to_string())?;
    env.retain(|(k, _)| !account_removed().any(|r| same_name(k, r)));
    env.push((
        "CLAUDE_CONFIG_DIR".to_string(),
        dir.to_string_lossy().into_owned(),
    ));
    Ok(env)
}

/// Deletes an account connection: asks, signs it out, then moves its folder to the Trash.
/// `Ok(false)` when the owner cancels. A failed sign-out keeps the folder and the connection.
pub fn delete_with(
    store: &ProfileStore,
    id: &str,
    deps: &AccountDeps<'_>,
    trash: &dyn Trash,
) -> Result<bool, String> {
    let name = account_name(store, id)?;
    if !deps.consent.confirm_delete(&name, None) {
        return Ok(false);
    }
    if let Some(what) = logout_failure(deps) {
        return Err(format!(
            "Could not sign out of {name}: {what}; its folder is kept"
        ));
    }
    forget(store, id, &name, trash)
}

/// Deletes an account connection no sign-out can run for (`why`), after a second question.
pub fn delete_unsigned_with(
    store: &ProfileStore,
    id: &str,
    why: &str,
    consent: &dyn EditConsent,
    trash: &dyn Trash,
) -> Result<bool, String> {
    let name = account_name(store, id)?;
    if !consent.confirm_delete(&name, None) || !confirm_anyway(consent, &name, why) {
        return Ok(false);
    }
    forget(store, id, &name, trash)
}

fn account_name(store: &ProfileStore, id: &str) -> Result<String, String> {
    let profile = store.profile(id)?;
    if !matches!(profile.kind, ProfileKind::Account { .. }) {
        return Err(TEXT_NOT_ACCOUNT.to_string());
    }
    Ok(profile.name)
}

pub(crate) fn confirm_anyway(consent: &dyn EditConsent, name: &str, why: &str) -> bool {
    confirm_anyway_then(consent, name, why, TRASH_ANYWAY)
}

/// The second question, `closing` saying what happens to the folder.
pub(crate) fn confirm_anyway_then(
    consent: &dyn EditConsent,
    name: &str,
    why: &str,
    closing: &str,
) -> bool {
    let name = shown(name, true);
    let title = format!("Delete {name} without signing out?");
    let text = format!("Peroun could not sign {name} out: {why}. {TEXT_ANYWAY} {closing}");
    consent.confirm_run(&title, &text)
}

fn forget(store: &ProfileStore, id: &str, name: &str, trash: &dyn Trash) -> Result<bool, String> {
    let key = store
        .config_dir_for(id)
        .map(|dir| dir.to_string_lossy().into_owned());
    if let Some(dir) = store.account_dir(id).filter(|d| own_entry(d)) {
        trash
            .delete(&dir)
            .map_err(|_| format!("Could not move the folder of {name} to the Trash"))?;
    }
    store.delete(id)?;
    // Only once it is deleted: a failed delete keeps the connection with its waiting sign-in.
    if let Some(key) = key {
        cancel_waiting(&key);
        forget_urls(&key);
    }
    Ok(true)
}

// The folder's own entry, a link moved as the link, and only under a plain accounts folder.
pub(crate) fn own_entry(dir: &Path) -> bool {
    let plain = |p: &Path| {
        std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !crate::profiles::is_link(&m))
    };
    dir.parent().is_some_and(plain) && std::fs::symlink_metadata(dir).is_ok()
}

/// Whether `id` names an account or agent connection, whose delete signs out and removes its
/// folder.
pub fn is_account(store: &ProfileStore, id: &str) -> bool {
    store.profile(id).is_ok_and(|p| {
        matches!(
            p.kind,
            ProfileKind::Account { .. } | ProfileKind::AgentAccount { .. }
        )
    })
}

/// `delete_with` with the native questions and the system's Trash; without the program or a
/// usable folder, `delete_unsigned_with`.
pub async fn delete_account(app: AppHandle, id: String) -> Result<bool, String> {
    if let Some(agent) = agent_connection(&app, &id) {
        return agent_account::delete(app, id, agent).await;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let store = app
            .try_state::<ProfileStore>()
            .ok_or_else(|| TEXT_STARTING.to_string())?;
        let consent = DeleteConsent(NativeConsent(app.clone()));
        let unsigned = |why: &str| delete_unsigned_with(&store, &id, why, &consent, &SystemTrash);
        let owner = owner();
        let Some(program) = owner.program.as_deref() else {
            return unsigned(WHY_NO_PROGRAM);
        };
        let env = match run_env_with(&store, &id, &owner.env) {
            Err(e) if e == TEXT_NO_FOLDER => return unsigned(WHY_NO_FOLDER),
            env => env?,
        };
        let version = program_version(program, &env);
        let no_tab = |_: Option<&str>| Err(String::new());
        let deps = AccountDeps {
            program,
            env: &env,
            open_url: &|_| {},
            consent: &consent,
            version: &version,
            now: &Instant::now,
            open_tab: &no_tab,
        };
        delete_with(&store, &id, &deps, &SystemTrash)
    })
    .await
    .map_err(|e| e.to_string())?
}

// The delete-anyway question names its own button.
pub(crate) struct DeleteConsent(pub(crate) NativeConsent);

impl EditConsent for DeleteConsent {
    fn confirm_delete(&self, name: &str, folder_items: Option<(u32, bool)>) -> bool {
        self.0.confirm_delete(name, folder_items)
    }
    fn confirm_discard(&self, names: &[String], kept: &[String], hunk: bool) -> bool {
        self.0.confirm_discard(names, kept, hunk)
    }
    fn confirm_run(&self, title: &str, text: &str) -> bool {
        confirm_fits(text) && ask(&self.0.0, title, text.to_string(), DELETE_ANYWAY)
    }
}

/// A hidden sign-in, shared by its loop, Cancel and the code command.
struct Live {
    key: String,
    cancel: AtomicBool,
    ended: AtomicBool,
    login: Mutex<Option<Kill>>,
    status: Mutex<Option<Kill>>,
    watch: Mutex<Watch>,
    url: Mutex<Option<String>>,
}

/// The login's output and input, and what its last code met.
struct Watch {
    out: Output,
    input: Option<ChildStdin>,
    refused: bool,
    coded: bool,
}

impl Live {
    fn new(key: &str) -> Live {
        Live {
            key: key.to_string(),
            cancel: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            login: Mutex::new(None),
            status: Mutex::new(None),
            watch: Mutex::new(Watch {
                out: Output::new(),
                input: None,
                refused: false,
                coded: false,
            }),
            url: Mutex::new(None),
        }
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    fn stop(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        if let Some(kill) = lock(&self.login).as_ref() {
            kill.kill();
        }
        if let Some(kill) = lock(&self.status).take() {
            kill.kill();
        }
    }
}

/// The waiting sign-ins by login id, and the cancelled ones whose output is still open.
#[derive(Default)]
struct Registry {
    active: HashMap<String, Arc<Live>>,
    ending: Vec<Arc<Live>>,
}

fn registry() -> MutexGuard<'static, Registry> {
    static RUNS: OnceLock<Mutex<Registry>> = OnceLock::new();
    lock(RUNS.get_or_init(Mutex::default))
}

/// A run is one connection's: the folder its environment names, or the agent's own.
fn connection_key(env: &[(String, String)]) -> String {
    env.iter()
        .rev()
        .find(|(k, _)| same_name(k, "CLAUDE_CONFIG_DIR"))
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

fn waiting_for(key: &str) -> Option<String> {
    registry()
        .active
        .iter()
        .find(|(_, l)| l.key == key)
        .map(|(id, _)| id.clone())
}

/// Registers a run for `key`, or answers the id of the one already running.
fn register(key: &str) -> Result<(String, Arc<Live>), String> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut runs = registry();
    if let Some((id, _)) = runs.active.iter().find(|(_, l)| l.key == key) {
        return Err(id.clone());
    }
    let id = format!(
        "login-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let live = Arc::new(Live::new(key));
    runs.active.insert(id.clone(), Arc::clone(&live));
    Ok((id, live))
}

/// Waits up to `ACCOUNT_CANCEL_MS` for a cancelled run of `key` to end.
fn wait_ended(key: &str) -> Result<(), String> {
    let until = Instant::now() + Duration::from_millis(ACCOUNT_CANCEL_MS);
    loop {
        let ending = registry()
            .ending
            .iter()
            .any(|l| l.key == key && !l.ended.load(Ordering::SeqCst));
        if !ending {
            return Ok(());
        }
        if Instant::now() >= until {
            return Err(TEXT_STILL_ENDING.to_string());
        }
        std::thread::sleep(POLL);
    }
}

/// Marks the run ended once nothing holds its output open any more.
fn end_when_closed(live: Arc<Live>, output: Option<Receiver<Vec<u8>>>) {
    let close = move || {
        if let Some(output) = output {
            while output.recv().is_ok() {}
        }
        live.ended.store(true, Ordering::SeqCst);
        registry().ending.retain(|l| !Arc::ptr_eq(l, &live));
    };
    if let Err(e) = std::thread::Builder::new()
        .name("peroun-sign-in-end".into())
        .spawn(close)
    {
        eprintln!("[account] warning: could not watch a sign-in's end: {e}");
    }
}

struct Registered(String);

impl Drop for Registered {
    fn drop(&mut self) {
        registry().active.remove(&self.0);
    }
}

/// Stops a sign-in in progress and any status run of it, and unregisters it before it answers;
/// its outcome is `failed` with "Cancelled".
pub fn sign_in_cancel(login_id: &str) {
    let live = {
        let mut runs = registry();
        let live = runs.active.remove(login_id);
        if let Some(live) = &live {
            runs.ending.push(Arc::clone(live));
        }
        live
    };
    if let Some(live) = live {
        lock(&live.url).take();
        live.stop();
    }
}

/// The address the waiting run `login_id` printed, if it passed the address check.
fn kept_url(login_id: &str) -> Option<String> {
    let live = registry().active.get(login_id).cloned()?;
    lock(&live.url).clone()
}

pub(crate) fn forget_urls(key: &str) {
    let runs = registry();
    for live in runs.active.values().chain(&runs.ending) {
        if live.key == key {
            lock(&live.url).take();
        }
    }
}

pub(crate) fn cancel_waiting(key: &str) {
    if let Some(id) = waiting_for(key) {
        sign_in_cancel(&id);
    }
}

/// Runs the program's login for `choice` until its outcome, sending every event with one
/// login id. Answers that id for any run that started; a refusal answers `Err` and runs
/// nothing.
pub fn sign_in_with(
    deps: &AccountDeps<'_>,
    choice: &str,
    emit: &dyn Fn(AccountSignInEvent),
) -> Result<String, String> {
    sign_in_announced(deps, choice, emit, &|_| {})
}

/// [`sign_in_with`], telling `started` the login id as soon as the run is registered.
pub(crate) fn sign_in_announced(
    deps: &AccountDeps<'_>,
    choice: &str,
    emit: &dyn Fn(AccountSignInEvent),
    started: &dyn Fn(&str),
) -> Result<String, String> {
    let start = (deps.now)();
    let offers = offers_with(deps)?;
    if !offers.signs_in() {
        return Err(TEXT_NO_LOGIN.to_string());
    }
    if !offers.takes(choice) {
        return Err(TEXT_UNKNOWN_CHOICE.to_string());
    }
    if let Some(host) = routed_with(&Map::new(), deps.env) {
        return Err(routed_text(&host));
    }
    let key = connection_key(deps.env);
    if let Some(running) = waiting_for(&key) {
        started(&running);
        return Ok(running);
    }
    wait_ended(&key)?;
    // Checked before a run starts, so the poll's first signed-in answer follows a signed-out one.
    let signed_in = status_during_with(deps).state == AccountState::SignedIn;
    let answered = (deps.now)();
    if signed_in {
        return Err(TEXT_SIGNED_IN.to_string());
    }
    let (login_id, live) = match register(&key) {
        Ok(run) => run,
        Err(running) => {
            started(&running);
            return Ok(running);
        }
    };
    let registered = Registered(login_id.clone());
    started(&login_id);
    let event = |phase, url, message, pty_id| AccountSignInEvent {
        login_id: login_id.clone(),
        phase,
        url,
        message,
        pty_id,
        no_browser: false,
    };
    // The agent opens its page itself (through `BROWSER`), so `open_url` stays unused.
    let watched = Watched {
        deps,
        live: &live,
        start,
        answered,
        emit: &|phase, url| emit(event(phase, url, None, None)),
    };
    let (outcome, output) = watch_login(&watched, choice);
    drop(registered);
    lock(&live.url).take();
    end_when_closed(Arc::clone(&live), output);
    emit(match outcome {
        Outcome::Done => event(SignInPhase::Done, None, None, None),
        Outcome::Failed(message) => event(SignInPhase::Failed, None, Some(message), None),
        Outcome::Fallback(pty) => event(SignInPhase::Fallback, None, None, Some(pty)),
    });
    Ok(login_id)
}

/// Writes a code into the waiting sign-in's input, once per appearance of its paste prompt.
fn sign_in_code_with(login_id: &str, code: &str) -> Result<(), String> {
    let live = registry()
        .active
        .get(login_id)
        .cloned()
        .ok_or_else(|| TEXT_ENDED.to_string())?;
    let mut watch = lock(&live.watch);
    if live.cancelled() || !watch.out.armed() {
        return Err(TEXT_NOT_WAITING.to_string());
    }
    let code = check_code(code, None)?;
    let input = watch
        .input
        .as_mut()
        .ok_or_else(|| TEXT_NOT_WAITING.to_string())?;
    let mut line = Vec::with_capacity(code.len() + 1);
    line.extend_from_slice(code.as_bytes());
    line.push(b'\n');
    let written = input.write_all(&line).and_then(|()| input.flush());
    zero(&mut line);
    written.map_err(|_| TEXT_NOT_WAITING.to_string())?;
    watch.out.wrote_code();
    watch.refused = false;
    watch.coded = true;
    Ok(())
}

// `black_box` keeps the optimiser from dropping the writes to a buffer freed right after.
fn zero(bytes: &mut [u8]) {
    bytes.fill(0);
    std::hint::black_box(&*bytes);
}

/// Why "Use my settings" offers no sign-in.
pub fn routed_text(host: &str) -> String {
    format!("Your agent settings send every run to {host}; a sign-in here would not be used")
}

enum Outcome {
    Done,
    Failed(String),
    Fallback(String),
}

/// What a finished line of the login's output says.
enum Seen {
    Address(String),
    BadAddress,
    CouldNot(Option<String>),
}

/// What the line before names: the agent's own "visit" line, or another line ending in `:`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Before {
    Other,
    Visit,
    Colon,
}

/// The login's output, read line by line: only the unfinished line (bounded) and the last
/// line's cleaned text are kept. From a code's write until the next paste prompt no line is
/// kept, so nothing the agent echoes of a code stays.
struct Output {
    pending: Vec<u8>,
    last: String,
    before: Before,
    data_at: Instant,
    wrote: bool,
    prompt_used: bool,
    prompts: u32,
    prompt_counted: bool,
}

impl Output {
    fn new() -> Output {
        Output {
            pending: Vec::new(),
            last: String::new(),
            before: Before::Other,
            data_at: Instant::now(),
            wrote: false,
            prompt_used: false,
            prompts: 0,
            prompt_counted: false,
        }
    }

    fn push(&mut self, chunk: &[u8], at: Instant) -> Vec<Seen> {
        self.data_at = at;
        let mut seen = Vec::new();
        let mut parts = chunk.split(|&b| b == b'\n').peekable();
        while let Some(part) = parts.next() {
            keep_tail(&mut self.pending, part);
            if parts.peek().is_none() {
                break;
            }
            let line = std::mem::take(&mut self.pending);
            self.prompt_used = false;
            self.prompt_counted = false;
            seen.extend(self.line(&line));
        }
        if !self.prompt_counted && visible(&self.pending).ends_with(WAITING_PROMPT) {
            self.prompt_counted = true;
            self.prompts += 1;
        }
        seen
    }

    fn line(&mut self, raw: &[u8]) -> Option<Seen> {
        let text = visible(raw);
        // A line printed after the program's own wait prompt shares its terminal line.
        let text = text
            .strip_prefix(WAITING_PROMPT)
            .map_or(text.as_str(), str::trim_start);
        let could_not = text.starts_with(COULD_NOT);
        if self.wrote {
            self.before = Before::Other;
            return could_not.then_some(Seen::CouldNot(None));
        }
        let shown = peroun_cli::text::clean_line(text, usize::MAX);
        if !shown.is_empty() {
            self.last = shown.chars().take(MESSAGE_MAX).collect();
        }
        let now = if text == VISIT_LINE {
            Before::Visit
        } else if text.ends_with(':') {
            Before::Colon
        } else {
            Before::Other
        };
        if could_not {
            self.before = now;
            return Some(Seen::CouldNot(Some(self.last.clone())));
        }
        match std::mem::replace(&mut self.before, now) {
            Before::Visit | Before::Colon if good_address(text) => {
                Some(Seen::Address(text.to_string()))
            }
            Before::Visit => Some(Seen::BadAddress),
            _ => None,
        }
    }

    /// The settled unfinished line, once the program has stopped at it: whether it is the
    /// agent's paste prompt.
    fn settled(&self) -> Option<bool> {
        if self.pending.is_empty() || self.data_at.elapsed() < PROMPT_SETTLE {
            return None;
        }
        let text = visible(&self.pending);
        (!text.is_empty()).then(|| text.ends_with(WAITING_PROMPT))
    }

    /// At the paste prompt, and this appearance of it has taken no code yet.
    fn armed(&self) -> bool {
        self.settled() == Some(true) && !self.prompt_used
    }

    fn wrote_code(&mut self) {
        self.wrote = true;
        self.prompt_used = true;
    }

    /// The paste prompt appeared anew after a code: the agent did not take it.
    fn prompt_again(&mut self) -> bool {
        let again = self.wrote && self.armed();
        if again {
            self.wrote = false;
        }
        again
    }

    /// An unfinished line the program has stopped at that is no paste prompt and no progress
    /// after a code.
    fn asks(&self) -> bool {
        !self.wrote && self.settled() == Some(false)
    }

    fn finish(&mut self) -> Option<Seen> {
        let line = std::mem::take(&mut self.pending);
        (!line.is_empty()).then(|| self.line(&line)).flatten()
    }
}

/// A terminal line as shown: escape sequences removed, the text after its last carriage return
/// that holds anything, trimmed.
fn visible(raw: &[u8]) -> String {
    let text = strip_escapes(&String::from_utf8_lossy(raw));
    text.rsplit('\r')
        .map(str::trim)
        .find(|part| !part.is_empty())
        .unwrap_or("")
        .to_string()
}

/// https, at most `ADDRESS_MAX` characters, a host, and no control, format or space character.
fn good_address(text: &str) -> bool {
    text.chars().count() <= ADDRESS_MAX
        && text.chars().all(|c| {
            !c.is_control() && !c.is_whitespace() && !peroun_cli::text::is_invisible_format(c)
        })
        && url::Url::parse(text).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some())
}

/// Removes escape sequences only, so the address check still sees every other character.
pub(crate) fn strip_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => {
                while chars
                    .next_if(|c| ('\u{20}'..='\u{3f}').contains(c))
                    .is_some()
                {}
                chars.next_if(|c| ('\u{40}'..='\u{7e}').contains(c));
            }
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\u{7}' || (c == '\u{1b}' && chars.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// What a sign-in's loop works with; its limits count from `start`, when the sign-in was asked
/// for, and its first poll from `answered`, the status taken before it started.
struct Watched<'a, 'd> {
    deps: &'a AccountDeps<'d>,
    live: &'a Live,
    start: Instant,
    answered: Instant,
    emit: &'a dyn Fn(SignInPhase, Option<String>),
}

impl Watched<'_, '_> {
    fn refuse(&self) {
        let first = !std::mem::replace(&mut lock(&self.live.watch).refused, true);
        if first {
            (self.emit)(SignInPhase::CodeRefused, None);
        }
    }

    fn fall_back(&self, run: &mut Run, choice: &str) -> Outcome {
        run.stop();
        match (self.deps.open_tab)(Some(choice)) {
            Ok(pty) => Outcome::Fallback(pty),
            Err(e) => Outcome::Failed(e),
        }
    }

    fn status_unless_cancelled(&self) -> Option<AccountState> {
        if self.live.cancelled() {
            return None;
        }
        let state = self.status_now();
        (!self.live.cancelled()).then_some(state)
    }

    /// The status, stopped by Cancel.
    fn status_now(&self) -> AccountState {
        let Some(mut quiet) = Quiet::start(self.deps, &STATUS_ARGS, STATUS_MS) else {
            return AccountState::Unknown;
        };
        *lock(&self.live.status) = Some(quiet.run.kill());
        let answer = loop {
            if self.live.cancelled() {
                quiet.run.stop();
                break None;
            }
            if let Some(answer) = quiet.poll(self.deps) {
                break answer;
            }
            std::thread::sleep(POLL);
        };
        lock(&self.live.status).take();
        answer.map_or(AccountState::Unknown, |(_, out)| read_status(&out).state)
    }
}

/// The poll beside the run's loop: one status run at a time, the next one
/// `ACCOUNT_STATUS_POLL_MS` after the previous one answered.
struct Poll {
    quiet: Option<Quiet>,
    answered: Instant,
    signed_in: Option<Instant>,
}

impl Drop for Poll {
    fn drop(&mut self) {
        if let Some(quiet) = &mut self.quiet {
            quiet.run.stop();
        }
    }
}

impl Poll {
    fn step(&mut self, w: &Watched<'_, '_>) {
        if self.signed_in.is_some() {
            return;
        }
        let Some(quiet) = &mut self.quiet else {
            if w.deps.elapsed_ms(self.answered) >= ACCOUNT_STATUS_POLL_MS {
                self.quiet = Quiet::start(w.deps, &STATUS_ARGS, STATUS_MS);
                match &self.quiet {
                    Some(q) => *lock(&w.live.status) = Some(q.run.kill()),
                    None => self.answered = (w.deps.now)(),
                }
            }
            return;
        };
        let Some(answer) = quiet.poll(w.deps) else {
            return;
        };
        self.answered = (w.deps.now)();
        self.quiet = None;
        lock(&w.live.status).take();
        if answer.is_some_and(|(_, out)| read_status(&out).state == AccountState::SignedIn) {
            self.signed_in = Some(self.answered);
        }
    }

    /// The status: the one in flight, waited for, when it reads signed in; else a new run after
    /// it, since its read can predate the login's own write. `None` when Cancel comes first.
    fn answer(&mut self, w: &Watched<'_, '_>) -> Option<AccountState> {
        let Some(quiet) = &mut self.quiet else {
            return w.status_unless_cancelled();
        };
        let answer = loop {
            if w.live.cancelled() {
                return None;
            }
            if let Some(answer) = quiet.poll(w.deps) {
                break answer;
            }
            std::thread::sleep(POLL);
        };
        self.quiet = None;
        lock(&w.live.status).take();
        if answer.is_some_and(|(_, out)| read_status(&out).state == AccountState::SignedIn) {
            return Some(AccountState::SignedIn);
        }
        w.status_unless_cancelled()
    }
}

/// Watches the hidden login until it signs in, fails, is cancelled, or needs the tab. Answers
/// the run's output too, so its end can be told once nothing holds it open.
fn watch_login(w: &Watched<'_, '_>, choice: &str) -> (Outcome, Option<Receiver<Vec<u8>>>) {
    let Some(mut run) = spawn(w.deps, &login_args(Some(choice)), true) else {
        return (Outcome::Failed(TEXT_NOT_STARTED.to_string()), None);
    };
    *lock(&w.live.login) = Some(run.kill());
    lock(&w.live.watch).input = run.child.stdin.take();
    let outcome = if w.live.cancelled() {
        run.stop();
        Outcome::Failed(TEXT_CANCELLED.to_string())
    } else {
        drive(w, &mut run, choice)
    };
    lock(&w.live.watch).input = None;
    lock(&w.live.login).take();
    let Run { output, .. } = run;
    (outcome, Some(output))
}

fn drive(w: &Watched<'_, '_>, run: &mut Run, choice: &str) -> Outcome {
    let mut shown = false;
    let mut poll = Poll {
        quiet: None,
        answered: w.answered,
        signed_in: None,
    };
    loop {
        let mut chunk = match run.output.recv_timeout(POLL) {
            Ok(chunk) => Some(chunk),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => {
                std::thread::sleep(POLL);
                None
            }
        };
        while let Some(bytes) = chunk.take() {
            let seen = lock(&w.live.watch).out.push(&bytes, Instant::now());
            for seen in seen {
                match seen {
                    Seen::Address(url) if !shown => {
                        shown = true;
                        *lock(&w.live.url) = Some(url.clone());
                        (w.emit)(SignInPhase::Url, Some(url));
                    }
                    Seen::BadAddress if !shown => return w.fall_back(run, choice),
                    Seen::CouldNot(None) => w.refuse(),
                    Seen::CouldNot(Some(line)) => {
                        run.stop();
                        return Outcome::Failed(line);
                    }
                    _ => {}
                }
            }
            chunk = run.output.try_recv().ok();
        }
        if w.live.cancelled() {
            run.stop();
            return Outcome::Failed(TEXT_CANCELLED.to_string());
        }
        let (again, asks) = {
            let mut watch = lock(&w.live.watch);
            (watch.out.prompt_again(), watch.out.asks())
        };
        if again {
            w.refuse();
        }
        if asks && poll.signed_in.is_none() {
            return w.fall_back(run, choice);
        }
        if let Some(code) = run.exited() {
            return ended(w, run, &mut poll, code);
        }
        poll.step(w);
        if let Some(at) = poll.signed_in
            && w.deps.elapsed_ms(at) >= ACCOUNT_DONE_DRAIN_MS
        {
            run.stop();
            return Outcome::Done;
        }
        if w.deps.elapsed_ms(w.start) >= ACCOUNT_SIGN_IN_MS {
            run.stop();
            return Outcome::Failed(TEXT_TOO_LONG.to_string());
        }
    }
}

/// The program exited: signed in when the status said so before, or it exited 0 and its status
/// agrees; an exit other than 0 after a code is the agent refusing it.
fn ended(w: &Watched<'_, '_>, run: &mut Run, poll: &mut Poll, code: i32) -> Outcome {
    let until = Instant::now() + DRAIN;
    let mut seen = Vec::new();
    while let Some(wait) = until.checked_duration_since(Instant::now()) {
        match run.output.recv_timeout(wait) {
            Ok(chunk) => seen.extend(lock(&w.live.watch).out.push(&chunk, Instant::now())),
            Err(_) => break,
        }
    }
    let (coded, wrote, last) = {
        let mut watch = lock(&w.live.watch);
        seen.extend(watch.out.finish());
        let last = std::mem::take(&mut watch.out.last);
        (watch.coded, watch.out.wrote, last)
    };
    if seen.iter().any(|s| matches!(s, Seen::CouldNot(None))) {
        w.refuse();
    }
    if w.live.cancelled() {
        return Outcome::Failed(TEXT_CANCELLED.to_string());
    }
    if poll.signed_in.is_some() {
        return Outcome::Done;
    }
    if code == 0 {
        match poll.answer(w) {
            None => return Outcome::Failed(TEXT_CANCELLED.to_string()),
            Some(AccountState::SignedIn) => return Outcome::Done,
            Some(_) => {}
        }
    }
    if code != 0 && wrote {
        w.refuse();
    }
    Outcome::Failed(if code != 0 && coded {
        TEXT_CODE_FAILED.to_string()
    } else if code == 0 || last.is_empty() {
        TEXT_NOT_FINISHED.to_string()
    } else {
        last
    })
}

type TabClock = Arc<dyn Fn() -> Instant + Send + Sync>;

/// The core's sign-in tabs: each one's login flag, connection and tapped tail.
pub struct SignInTabs {
    clock: TabClock,
    tabs: Mutex<HashMap<String, Arc<Tab>>>,
    opening: Mutex<()>,
}

impl Default for SignInTabs {
    fn default() -> SignInTabs {
        SignInTabs::with_clock(Box::new(Instant::now))
    }
}

impl std::fmt::Debug for SignInTabs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let tabs: Vec<String> = lock(&self.tabs).keys().cloned().collect();
        f.debug_struct("SignInTabs").field("tabs", &tabs).finish()
    }
}

impl SignInTabs {
    /// Tabs whose ends are kept by `clock`.
    pub fn with_clock(clock: Box<dyn Fn() -> Instant + Send + Sync>) -> SignInTabs {
        SignInTabs {
            clock: Arc::from(clock),
            tabs: Mutex::default(),
            opening: Mutex::default(),
        }
    }

    fn get(&self, pty_id: &str) -> Option<Arc<Tab>> {
        lock(&self.tabs).get(pty_id).cloned()
    }

    fn forget(&self, pty_id: &str) {
        lock(&self.tabs).remove(pty_id);
    }

    fn all(&self) -> Vec<(String, Arc<Tab>)> {
        lock(&self.tabs)
            .iter()
            .map(|(id, tab)| (id.clone(), Arc::clone(tab)))
            .collect()
    }

    /// The connection's sign-in tab whose program still runs.
    fn live(&self, hub: &PtyHub, key: &str) -> Option<TerminalOpened> {
        self.all()
            .into_iter()
            .find(|(id, tab)| tab.key == key && tab_exit(hub, id).is_none())
            .map(|(pty_id, tab)| TerminalOpened {
                pty_id,
                title: tab.title.clone(),
                login: Some(tab.login),
            })
    }

    /// Whether the tab's unread chunks or its kept tail contain `needle`.
    #[doc(hidden)]
    pub fn holds(&self, pty_id: &str, needle: &str) -> bool {
        let Some(tab) = self.get(pty_id) else {
            return false;
        };
        let needle = needle.as_bytes();
        if lock(&tab.tapped).holds(needle) {
            return true;
        }
        let read = lock(&tab.read);
        contains(&read.out.pending, needle) || contains(read.out.last.as_bytes(), needle)
    }

    /// Forgets the tabs whose end has gone unread for `ACCOUNT_TAB_KEEP_MS`.
    fn sweep(&self, hub: &PtyHub) {
        let now = (self.clock)();
        for (id, tab) in self.all() {
            if tab_exit(hub, &id).is_some() && kept_past(now, tab.read().alive_at) {
                self.forget(&id);
            }
        }
    }
}

fn kept_past(now: Instant, since: Instant) -> bool {
    now.saturating_duration_since(since) > Duration::from_millis(ACCOUNT_TAB_KEEP_MS)
}

/// `None` while the tab's program runs; then its exit code, if any.
fn tab_exit(hub: &PtyHub, pty_id: &str) -> Option<Option<i32>> {
    match hub.list().into_iter().find(|i| i.id == pty_id) {
        Some(info) => info.exited.map(Some),
        None => Some(None),
    }
}

/// What the tap handed on and was not read yet, each chunk with the time it came.
#[derive(Default)]
struct Tapped {
    chunks: VecDeque<(Instant, Vec<u8>)>,
    len: usize,
    alive_at: Option<Instant>,
    drop_line: bool,
}

impl Tapped {
    /// While `drop_line` is set, every byte up to the next line end is dropped: the pty's echo
    /// of a written code never enters the tail.
    fn take(&mut self, at: Instant, clock: Instant, bytes: &[u8]) {
        self.alive_at = Some(clock);
        let bytes = if self.drop_line {
            let Some(end) = bytes.iter().position(|&b| b == b'\n') else {
                return;
            };
            self.drop_line = false;
            &bytes[end..]
        } else {
            bytes
        };
        self.chunks.push_back((at, bytes.to_vec()));
        self.len += bytes.len();
        while self.len > ACCOUNT_OUTPUT_MAX {
            let Some((_, front)) = self.chunks.front_mut() else {
                break;
            };
            let excess = (self.len - ACCOUNT_OUTPUT_MAX).min(front.len());
            front.drain(..excess);
            self.len -= excess;
            if front.is_empty() {
                self.chunks.pop_front();
            }
        }
    }

    fn holds(&self, needle: &[u8]) -> bool {
        let all: Vec<u8> = self
            .chunks
            .iter()
            .flat_map(|(_, c)| c.iter().copied())
            .collect();
        contains(&all, needle)
    }
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle)
}

struct Tab {
    login: bool,
    key: String,
    title: String,
    program: PathBuf,
    env: Vec<(String, String)>,
    tapped: Arc<Mutex<Tapped>>,
    read: Mutex<TabRead>,
}

/// A tab's tail as read so far: the printed address, the signs after a code, and when it was
/// last seen running, by the tabs' clock.
struct TabRead {
    out: Output,
    address: Option<String>,
    refused: bool,
    could_not: bool,
    interrupted: bool,
    alive_at: Instant,
    signed_in_at: Option<(Instant, u32)>,
    /// An agent tab's unfinished line, read for its first address.
    agent_line: Vec<u8>,
}

impl Tab {
    fn is_agent(&self) -> bool {
        self.key.starts_with(AGENT_KEY)
    }

    /// Reads what the tap handed on since the last read.
    fn read(&self) -> MutexGuard<'_, TabRead> {
        let (chunks, alive_at) = {
            let mut tapped = lock(&self.tapped);
            tapped.len = 0;
            (std::mem::take(&mut tapped.chunks), tapped.alive_at.take())
        };
        let mut read = lock(&self.read);
        if let Some(at) = alive_at {
            read.alive_at = read.alive_at.max(at);
        }
        let agent = self.key.starts_with(AGENT_KEY);
        for (at, chunk) in chunks {
            if agent {
                read.agent_address(&chunk);
            }
            for seen in read.out.push(&chunk, at) {
                if agent {
                    continue;
                }
                match seen {
                    Seen::Address(url) => read.address = Some(url),
                    Seen::BadAddress => read.address = None,
                    Seen::CouldNot(None) => read.refused = true,
                    Seen::CouldNot(Some(_)) => read.could_not = true,
                }
            }
        }
        if read.out.prompt_again() {
            read.refused = true;
        }
        read
    }
}

impl TabRead {
    /// Keeps the first good `https` token of an agent tab's finished lines.
    fn agent_address(&mut self, chunk: &[u8]) {
        let mut parts = chunk.split(|&b| b == b'\n').peekable();
        while let Some(part) = parts.next() {
            keep_tail(&mut self.agent_line, part);
            if parts.peek().is_none() {
                break;
            }
            let line = std::mem::take(&mut self.agent_line);
            if self.address.is_none() {
                self.address = first_address(&line);
            }
        }
    }

    fn state(&self, exit: Option<Option<i32>>) -> SignInTabState {
        let failed = matches!(exit, Some(Some(code)) if code != 0);
        SignInTabState {
            address: self.address.clone(),
            at_prompt: exit.is_none() && !self.could_not && self.out.armed(),
            refused: self.refused || (failed && self.out.wrote),
            ended: exit.is_some() || self.could_not,
            code: exit.flatten(),
        }
    }
}

/// A token ends at a space; a trailing `.`, `,` or `)` is not part of it.
fn first_address(raw: &[u8]) -> Option<String> {
    let text = strip_escapes(&String::from_utf8_lossy(raw)).replace('\r', " ");
    text.split_whitespace()
        .map(|token| token.trim_end_matches(['.', ',', ')']))
        .find(|token| good_address(token))
        .map(str::to_string)
}

/// The sign-in tab's spec, its title, and whether it runs a login command: the login of the
/// choice when the help offers one, else the agent itself.
pub fn terminal_spec_with(
    deps: &AccountDeps<'_>,
    folder: Option<&Path>,
    choice: Option<&str>,
) -> (PtySpec, String, bool) {
    let login = offers_with(deps).is_ok_and(|o| o.signs_in());
    let args = if login {
        login_args(choice)
    } else {
        Vec::new()
    };
    let mut env = deps.env.to_vec();
    if let Some(folder) = folder {
        env.retain(|(k, _)| !account_removed().any(|r| same_name(k, r)));
        env.extend(tab_env(folder));
    }
    let name = deps
        .program
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let spec = PtySpec {
        program: deps.program.to_path_buf(),
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: home_of(deps.env).unwrap_or_else(std::env::temp_dir),
        env,
        cols: 120,
        rows: 40,
    };
    (spec, format!("Sign in: {name}"), login)
}

pub(crate) fn home_of(env: &[(String, String)]) -> Option<PathBuf> {
    let names = if cfg!(windows) {
        ["USERPROFILE", "HOME"]
    } else {
        ["HOME", "USERPROFILE"]
    };
    names.iter().find_map(|name| {
        env.iter()
            .rev()
            .find(|(k, v)| same_name(k, name) && !v.is_empty())
            .map(|(_, v)| PathBuf::from(v))
    })
}

/// Opens the connection's sign-in tab, or answers its live one again; a waiting hidden sign-in
/// of the connection is cancelled first.
pub fn sign_in_terminal_with(
    deps: &AccountDeps<'_>,
    hub: &PtyHub,
    tabs: &SignInTabs,
    folder: Option<&Path>,
    choice: Option<&str>,
) -> Result<TerminalOpened, String> {
    offers_with(deps)?;
    tabs.sweep(hub);
    let key = connection_key(deps.env);
    let _opening = lock(&tabs.opening);
    if let Some(open) = tabs.live(hub, &key) {
        return Ok(open);
    }
    cancel_waiting(&key);
    open_tab_with(deps, hub, tabs, folder, choice)
}

fn agent_key(profile_id: &str) -> String {
    format!("{AGENT_KEY}{profile_id}")
}

/// Opens an agent connection's sign-in tab, keyed by its profile, or answers its live one; a
/// connection that reads signed in is refused, since a started sign-in signs it out.
pub fn agent_sign_in_terminal_with(
    deps: &AgentAccountDeps<'_>,
    hub: &PtyHub,
    tabs: &SignInTabs,
    profile_id: &str,
) -> Result<TerminalOpened, String> {
    tabs.sweep(hub);
    let key = agent_key(profile_id);
    if let Some(open) = tabs.live(hub, &key) {
        return Ok(open);
    }
    if !deps.consented {
        return Err(agent_account::TEXT_NOT_ALLOWED.to_string());
    }
    let status = agent_account::status_with(deps);
    if status.state == AccountState::SignedIn {
        return Err(TEXT_SIGNED_IN.to_string());
    }
    if let Some(line) = status
        .message
        .filter(|m| m == agent_account::TEXT_NOT_FINISHED)
    {
        return Err(line);
    }
    agent_account::prepare(deps)?;
    // The status may take its whole limit, so the tabs are held only from here.
    let _opening = lock(&tabs.opening);
    if let Some(open) = tabs.live(hub, &key) {
        return Ok(open);
    }
    let spec = agent_account::sign_in_tab_spec(deps);
    let name = deps
        .program
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    cancel_waiting(&key);
    open_spec_with(hub, tabs, spec, format!("Sign in: {name}"), false, key)
}

/// Ends the connection's sign-in tab and forgets its address.
pub(crate) fn end_agent_tab(hub: &PtyHub, tabs: &SignInTabs, profile_id: &str) {
    let key = agent_key(profile_id);
    let _opening = lock(&tabs.opening);
    for (pty_id, tab) in tabs.all() {
        if tab.key == key {
            lock(&tab.read).address = None;
            hub.close(&pty_id);
            tabs.forget(&pty_id);
        }
    }
    cancel_waiting(&key);
    forget_urls(&key);
}

pub fn agent_sign_out_with(
    deps: &AgentAccountDeps<'_>,
    hub: &PtyHub,
    tabs: &SignInTabs,
    profile_id: &str,
    name: &str,
    live: &dyn Fn(&str) -> bool,
) -> AgentSignedOut {
    end_agent_tab(hub, tabs, profile_id);
    agent_account::sign_out_with(deps, name, live)
}

pub fn agent_delete_with(
    store: &ProfileStore,
    id: &str,
    deps: Option<&AgentAccountDeps<'_>>,
    consent: &dyn EditConsent,
    live: &dyn Fn(&str) -> bool,
    hub: &PtyHub,
    tabs: &SignInTabs,
) -> Result<bool, String> {
    end_agent_tab(hub, tabs, id);
    agent_account::delete_with(store, id, deps, consent, live)
}

pub(crate) fn open_tab_with(
    deps: &AccountDeps<'_>,
    hub: &PtyHub,
    tabs: &SignInTabs,
    folder: Option<&Path>,
    choice: Option<&str>,
) -> Result<TerminalOpened, String> {
    let (spec, title, login) = terminal_spec_with(deps, folder, choice);
    let key = connection_key(deps.env);
    open_spec_with(hub, tabs, spec, title, login, key)
}

fn open_spec_with(
    hub: &PtyHub,
    tabs: &SignInTabs,
    spec: PtySpec,
    title: String,
    login: bool,
    key: String,
) -> Result<TerminalOpened, String> {
    let (program, env) = (spec.program.clone(), spec.env.clone());
    let tapped = Arc::new(Mutex::new(Tapped::default()));
    let (into, clock) = (Arc::clone(&tapped), Arc::clone(&tabs.clock));
    let tap = Box::new(move |bytes: &[u8]| lock(&into).take(Instant::now(), clock(), bytes));
    let pty_id = hub.open_command_tapped(spec, title.clone(), Runs::Agent, tap)?;
    let tab = Tab {
        login,
        key,
        title: title.clone(),
        program,
        env,
        tapped,
        read: Mutex::new(TabRead {
            out: Output::new(),
            address: None,
            refused: false,
            could_not: false,
            interrupted: false,
            alive_at: (tabs.clock)(),
            signed_in_at: None,
            agent_line: Vec::new(),
        }),
    };
    lock(&tabs.tabs).insert(pty_id.clone(), Arc::new(tab));
    Ok(TerminalOpened {
        pty_id,
        title,
        login: Some(login),
    })
}

/// Writes a code into a sign-in tab of the core's, running a login and waiting at a new
/// appearance of its paste prompt.
pub fn tab_code_with(
    hub: &PtyHub,
    tabs: &SignInTabs,
    pty_id: &str,
    code: &str,
) -> Result<(), String> {
    tabs.sweep(hub);
    if tabs.get(pty_id).is_some_and(|t| t.is_agent()) {
        return Err(TEXT_NO_CODE.to_string());
    }
    let refuse = || TEXT_PASTE_IN_TERMINAL.to_string();
    let tab = tabs.get(pty_id).filter(|t| t.login).ok_or_else(refuse)?;
    let mut read = tab.read();
    if tab_exit(hub, pty_id).is_some() || read.could_not || !read.out.armed() {
        return Err(refuse());
    }
    let code = check_code(code, None)?;
    let mut line = Vec::with_capacity(code.len() + 1);
    line.extend_from_slice(code.as_bytes());
    line.push(b'\r');
    lock(&tab.tapped).drop_line = true;
    let sent = hub.write_secret(pty_id, &line);
    zero(&mut line);
    if sent.is_err() {
        lock(&tab.tapped).drop_line = false;
        return Err(refuse());
    }
    read.out.wrote_code();
    read.refused = false;
    Ok(())
}

/// What a sign-in tab's tail and exit say. An ended tab is answered once after its end, then
/// forgotten, and forgotten unread after `ACCOUNT_TAB_KEEP_MS`.
pub fn tab_state_with(
    hub: &PtyHub,
    tabs: &SignInTabs,
    pty_id: &str,
) -> Result<SignInTabState, String> {
    tabs.sweep(hub);
    let tab = tabs.get(pty_id).ok_or_else(|| TEXT_NOT_A_TAB.to_string())?;
    let mut read = tab.read();
    let exit = tab_exit(hub, pty_id);
    let now = (tabs.clock)();
    let mut state = read.state(exit);
    // An agent tab's address lives only while its program runs.
    if tab.is_agent() && exit.is_some() {
        read.address = None;
        state.address = None;
    }
    if exit.is_none() {
        read.alive_at = now;
        return Ok(state);
    }
    let unread = kept_past(now, read.alive_at);
    drop(read);
    tabs.forget(pty_id);
    if unread {
        Err(TEXT_NOT_A_TAB.to_string())
    } else {
        Ok(state)
    }
}

/// [`tab_state_with`], and while the tab waits at its paste prompt, the status: once it reads
/// signed in, the core ends the tab's login with one Ctrl+C on a call `ACCOUNT_DONE_DRAIN_MS`
/// later, by the tabs' clock, if the tab still waits at the same appearance of its prompt.
pub fn tab_state_during_with(
    deps: &AccountDeps<'_>,
    hub: &PtyHub,
    tabs: &SignInTabs,
    pty_id: &str,
) -> Result<SignInTabState, String> {
    let tab = tabs.get(pty_id).ok_or_else(|| TEXT_NOT_A_TAB.to_string())?;
    if tab.is_agent() {
        return tab_state_with(hub, tabs, pty_id);
    }
    let waits = |read: &TabRead| {
        !read.interrupted && read.out.settled() == Some(true) && tab_exit(hub, pty_id).is_none()
    };
    let mut read = tab.read();
    if !waits(&read) {
        drop(read);
    } else {
        let signed_in_at = read.signed_in_at;
        match signed_in_at {
            Some((at, seen)) if seen == read.out.prompts => {
                let drained = (tabs.clock)().saturating_duration_since(at)
                    >= Duration::from_millis(ACCOUNT_DONE_DRAIN_MS);
                if drained && hub.write(pty_id, &STANDARD.encode(CTRL_C)).is_ok() {
                    read.interrupted = true;
                }
                drop(read);
            }
            _ => {
                read.signed_in_at = None;
                let seen = read.out.prompts;
                drop(read);
                if status_during_with(deps).state == AccountState::SignedIn {
                    let mut read = tab.read();
                    if waits(&read) && read.out.prompts == seen {
                        read.signed_in_at = Some(((tabs.clock)(), read.out.prompts));
                    }
                }
            }
        }
    }
    tab_state_with(hub, tabs, pty_id)
}

/// get it; worked out once.
struct Owner {
    env: Vec<(String, String)>,
    program: Option<PathBuf>,
    config: PathBuf,
}

/// The owner's environment, as the agent's own runs take it.
pub(crate) fn owner_env() -> &'static [(String, String)] {
    &owner().env
}

fn owner() -> &'static Owner {
    static OWNER: OnceLock<Owner> = OnceLock::new();
    OWNER.get_or_init(|| {
        let current = peroun_paths::Env::current();
        let terminal = peroun_paths::launched_from_terminal(&current);
        let (merged, shell_vars) = peroun_paths::with_login_shell(current, Duration::from_secs(5));
        let mut env: Vec<(String, String)> = merged
            .vars
            .iter()
            .filter(|(k, _)| !same_name(k, "PATH"))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if !terminal {
            env.extend(shell_vars);
        }
        if let Ok(path) = std::env::join_paths(&merged.path) {
            env.push(("PATH".to_string(), path.to_string_lossy().into_owned()));
        }
        Owner {
            env,
            program: peroun_paths::find_claude(&merged),
            config: peroun_paths::claude_home(&merged),
        }
    })
}

/// The owner's agent user settings' `env`, with its `apiKeyHelper` beside, as `routed_with`
/// reads them.
fn owner_settings_env(config: &Path) -> Map<String, Value> {
    let text = std::fs::read_to_string(config.join("settings.json")).unwrap_or_default();
    let Ok(Value::Object(settings)) = serde_json::from_str::<Value>(&text) else {
        return Map::new();
    };
    let mut env = match settings.get("env") {
        Some(Value::Object(env)) => env.clone(),
        _ => Map::new(),
    };
    if let Some(helper) = settings.get("apiKeyHelper") {
        env.insert("apiKeyHelper".to_string(), helper.clone());
    }
    env
}

fn routed_for(connection: &str, env: &[(String, String)]) -> Option<String> {
    (connection == INHERIT_ID)
        .then(|| routed_with(&owner_settings_env(&owner().config), env))
        .flatten()
}

// A version run asks nothing.
struct NoConsent;

impl EditConsent for NoConsent {
    fn confirm_delete(&self, _name: &str, _folder_items: Option<(u32, bool)>) -> bool {
        false
    }
    fn confirm_discard(&self, _names: &[String], _kept: &[String], _hunk: bool) -> bool {
        false
    }
    fn confirm_run(&self, _title: &str, _text: &str) -> bool {
        false
    }
}

/// The program's version, run once per program and modification time, for the record.
fn program_version(program: &Path, env: &[(String, String)]) -> String {
    static VERSIONS: OnceLock<Mutex<HashMap<HelpKey, String>>> = OnceLock::new();
    let versions = VERSIONS.get_or_init(Mutex::default);
    let key = program_key(program);
    if let Some(version) = lock(versions).get(&key) {
        return version.clone();
    }
    let no_tab = |_: Option<&str>| Err(String::new());
    let deps = AccountDeps {
        program,
        env,
        open_url: &|_| {},
        consent: &NoConsent,
        version: "",
        now: &Instant::now,
        open_tab: &no_tab,
    };
    let version = run_quiet(&deps, &["--version"], VERSION_MS)
        .filter(|(code, _)| *code == 0)
        .map(|(_, out)| out.trim().to_string())
        .unwrap_or_default();
    lock(versions).insert(key, version.clone());
    version
}

/// The app's sign-in tabs.
pub(crate) fn sign_in_tabs() -> &'static SignInTabs {
    static TABS: OnceLock<SignInTabs> = OnceLock::new();
    TABS.get_or_init(SignInTabs::default)
}

fn hub_of<R: Runtime>(app: &AppHandle<R>) -> Result<tauri::State<'_, AppState>, String> {
    app.try_state::<AppState>()
        .ok_or_else(|| TEXT_STARTING.to_string())
}

/// The folder an account connection's tab gets as its own; none for "Use my settings".
fn tab_folder(connection: &str, env: &[(String, String)]) -> Option<PathBuf> {
    (connection != INHERIT_ID).then(|| PathBuf::from(connection_key(env)))
}

/// The deps of a fallback's tab: the run's program and environment, nothing to ask.
fn tab_deps<'a>(program: &'a Path, env: &'a [(String, String)]) -> AccountDeps<'a> {
    AccountDeps {
        program,
        env,
        open_url: &|_| {},
        consent: &NoConsent,
        version: "",
        now: &Instant::now,
        open_tab: &|_| Err(String::new()),
    }
}

/// The agent of `connection` when it is another agent's connection.
fn agent_connection(app: &AppHandle, connection: &str) -> Option<String> {
    let store = app.try_state::<ProfileStore>()?;
    match store.profile(connection).ok()?.kind {
        ProfileKind::AgentAccount { agent } => Some(agent),
        _ => None,
    }
}

/// Runs `f` with the deps of `connection`'s runs, on a thread the native dialog may block.
async fn with_deps<T: Send + 'static>(
    app: AppHandle,
    connection: String,
    f: impl FnOnce(&AccountDeps<'_>, &ProfileStore) -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let owner = owner();
        let program = owner.program.as_deref().ok_or(TEXT_NO_PROGRAM)?;
        let store = app
            .try_state::<ProfileStore>()
            .ok_or_else(|| TEXT_STARTING.to_string())?;
        let env = run_env_with(&store, &connection, &owner.env)?;
        let version = program_version(program, &env);
        let consent = NativeConsent(app.clone());
        let folder = tab_folder(&connection, &env);
        let open_tab = |choice: Option<&str>| {
            let state = hub_of(&app)?;
            let tabs = sign_in_tabs();
            let _opening = lock(&tabs.opening);
            if let Some(open) = tabs.live(state.ptys(), &connection_key(&env)) {
                return Ok(open.pty_id);
            }
            let deps = tab_deps(program, &env);
            open_tab_with(&deps, state.ptys(), tabs, folder.as_deref(), choice).map(|t| t.pty_id)
        };
        let deps = AccountDeps {
            program,
            env: &env,
            open_url: &|_| {},
            consent: &consent,
            version: &version,
            now: &Instant::now,
            open_tab: &open_tab,
        };
        Ok(f(&deps, &store))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn account_auth_status(
    app: AppHandle,
    connection: String,
    during: Option<bool>,
    check: Option<bool>,
) -> Result<AccountStatus, String> {
    if let Some(agent) = agent_connection(&app, &connection) {
        return agent_account::auth_status(app, connection, agent, during, check).await;
    }
    let shown = connection.clone();
    let status = with_deps(app, connection, move |deps, _| {
        let status = if during == Some(true) {
            status_during_with(deps)
        } else {
            status_with(deps)
        };
        AccountStatus {
            routed: routed_for(&shown, deps.env),
            ..status
        }
    })
    .await;
    match status {
        Err(e) if e == TEXT_NO_PROGRAM => Ok(AccountStatus::unknown()),
        other => other,
    }
}

#[tauri::command]
pub async fn account_sign_in_choices(
    app: AppHandle,
    connection: String,
) -> Result<Vec<AccountChoice>, String> {
    if agent_connection(&app, &connection).is_some() {
        return Ok(vec![]);
    }
    with_deps(app, connection, |deps, _| {
        offers_with(deps).map(|_| choices_with(deps))
    })
    .await?
}

#[tauri::command]
pub async fn account_sign_in(
    app: AppHandle,
    connection: String,
    choice_id: String,
) -> Result<LoginStarted, String> {
    if agent_connection(&app, &connection).is_some() {
        return Err(TEXT_IN_A_TERMINAL.to_string());
    }
    let (tx, rx) = std::sync::mpsc::channel::<Result<String, String>>();
    let ended = tx.clone();
    let events = app.clone();
    tauri::async_runtime::spawn(async move {
        let run = with_deps(app, connection.clone(), move |deps, store| {
            if let Some(host) = routed_for(&connection, deps.env) {
                return Err(routed_text(&host));
            }
            let emit = |event: AccountSignInEvent| {
                if event.phase == SignInPhase::Done {
                    let _ = store.default_on_sign_in(&connection);
                }
                let _ = events.emit(ACCOUNT_SIGN_IN_EVENT, &event);
            };
            let started = |id: &str| {
                let _ = tx.send(Ok(id.to_string()));
            };
            sign_in_announced(deps, &choice_id, &emit, &started)
        })
        .await;
        let _ = ended.send(run.and_then(|r| r));
    });
    let first = tauri::async_runtime::spawn_blocking(move || rx.recv())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|_| TEXT_NOT_STARTED.to_string())?;
    first.map(|login_id| LoginStarted { login_id })
}

#[tauri::command]
pub async fn account_sign_in_cancel(login_id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || sign_in_cancel(&login_id))
        .await
        .map_err(|e| e.to_string())
}

/// The last good address a native login run printed; `None` once it ended.
#[tauri::command]
pub fn account_sign_in_url(login_id: String) -> Option<String> {
    kept_url(&login_id)
}

#[tauri::command]
pub fn account_sign_in_code(login_id: String, code: String) -> Result<(), String> {
    if sign_in_tabs().get(&login_id).is_some_and(|t| t.is_agent()) {
        return Err(TEXT_NO_CODE.to_string());
    }
    sign_in_code_with(&login_id, &code)
}

#[tauri::command]
pub async fn account_sign_in_tab_code<R: Runtime>(
    app: AppHandle<R>,
    pty_id: String,
    code: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = hub_of(&app)?;
        tab_code_with(state.ptys(), sign_in_tabs(), &pty_id, &code)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn account_sign_in_tab_state<R: Runtime>(
    app: AppHandle<R>,
    pty_id: String,
) -> Result<SignInTabState, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = hub_of(&app)?;
        let tabs = sign_in_tabs();
        let tab = tabs
            .get(&pty_id)
            .ok_or_else(|| TEXT_NOT_A_TAB.to_string())?;
        let deps = tab_deps(&tab.program, &tab.env);
        tab_state_during_with(&deps, state.ptys(), tabs, &pty_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn account_sign_in_terminal(
    app: AppHandle,
    connection: String,
    choice_id: Option<String>,
) -> Result<TerminalOpened, String> {
    if let Some(agent) = agent_connection(&app, &connection) {
        return agent_account::sign_in_terminal(app, connection, agent).await;
    }
    let shown = connection.clone();
    with_deps(app.clone(), connection, move |deps, _| {
        let state = hub_of(&app)?;
        let folder = tab_folder(&shown, deps.env);
        sign_in_terminal_with(
            deps,
            state.ptys(),
            sign_in_tabs(),
            folder.as_deref(),
            choice_id.as_deref(),
        )
    })
    .await?
}

#[tauri::command]
pub async fn account_sign_out(app: AppHandle, connection: String) -> Result<SignedOut, String> {
    if let Some(agent) = agent_connection(&app, &connection) {
        return agent_account::sign_out(app, connection, agent).await;
    }
    let id = connection.clone();
    with_deps(app, connection, move |deps, store| {
        let name = if id == INHERIT_ID {
            crate::profiles::INHERIT_NAME.to_string()
        } else {
            store.profile(&id)?.name
        };
        Ok(sign_out_with(deps, &name))
    })
    .await?
}

#[tauri::command]
pub async fn profiles_default_get(app: AppHandle) -> Result<String, String> {
    store_blocking(app, |s| Ok(s.default_id())).await
}

#[tauri::command]
pub async fn profiles_default_set(app: AppHandle, id: String) -> Result<(), String> {
    store_blocking(app, move |s| s.set_default_id(&id)).await
}

async fn store_blocking<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&ProfileStore) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || match app.try_state::<ProfileStore>() {
        Some(store) => f(&store),
        None => Err(TEXT_STARTING.to_string()),
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_account_connections_take_the_account_delete() {
        let tmp = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(
            &tmp.path().join("profiles.json"),
            Box::new(peroun_secrets::MemoryStore::new()),
        );
        let profile = |id: &str, kind| crate::profiles::Profile {
            id: id.into(),
            name: "Fake".into(),
            kind,
            models: None,
            default_model: None,
            has_secret: false,
        };
        let sign_in = crate::profiles::AccountSignIn::Subscription;
        store
            .save(
                profile("acct-fake-1", ProfileKind::Account { sign_in }),
                None,
            )
            .unwrap();
        let gateway = ProfileKind::Gateway {
            base_url: "https://gateway.example.invalid/v1".into(),
        };
        store
            .save(profile("gw-fake-1", gateway), Some("fake-key".into()))
            .unwrap();
        // The row's folder kind is not offered on Windows, where its save is refused.
        if cfg!(not(windows)) {
            let agent = ProfileKind::AgentAccount {
                agent: "codex-acp".into(),
            };
            store.save(profile("agent-fake-1", agent), None).unwrap();
            assert!(is_account(&store, "agent-fake-1"));
        }
        assert!(is_account(&store, "acct-fake-1"));
        assert!(!is_account(&store, "gw-fake-1"));
        assert!(!is_account(&store, INHERIT_ID));
        assert!(!is_account(&store, "none-fake"));
    }

    #[test]
    fn the_sign_out_title_shows_hidden_characters() {
        assert_eq!(
            sign_out_title("Fake\u{202e}name\n"),
            "Sign out of Fake<U+202E>name<U+000A>?"
        );
    }

    #[test]
    fn only_the_line_after_visit_is_the_address() {
        let mut out = Output::new();
        let help = "https://example.invalid/help\n";
        assert!(out.push(help.as_bytes(), Instant::now()).is_empty());
        let visit = format!("{VISIT_LINE}\nhttps://example.invalid/oauth/authorize?state=fake\n");
        match out.push(visit.as_bytes(), Instant::now()).pop() {
            Some(Seen::Address(url)) => assert!(url.ends_with("state=fake"), "{url}"),
            _ => panic!("the address after the visit line is shown"),
        }
    }

    #[test]
    fn a_line_after_a_code_is_never_kept() {
        let mut out = Output::new();
        out.push(
            b"fake-line-before\nPaste code here if prompted > ",
            Instant::now(),
        );
        out.wrote_code();
        let seen = out.push(b"FAKE_CODE_0000#FAKE_STATE_0000\r\n", Instant::now());
        assert!(seen.is_empty());
        assert_eq!(out.last, "fake-line-before");
        assert!(out.pending.is_empty());
    }
}
