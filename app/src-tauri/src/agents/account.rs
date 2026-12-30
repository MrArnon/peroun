//! The default agent's own account: its state, signing in and out, and the stored default
//! connection.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use peroun_edit::files::{SystemTrash, Trash};
use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use super::signin::{SignInTabState, SignedOut, TerminalOpened};
use crate::config::confirm::{confirm_fits, shown};
use crate::config::consent::ask;
use crate::editor::consent::{EditConsent, NativeConsent};
use crate::profiles::{CREDENTIAL_ENV, ENDPOINT_ENV, INHERIT_ID, PROVIDER_SWITCHES, ProfileKind};
use crate::{AppState, NOT_AVAILABLE, ProfileStore, PtyHub, PtySpec, Runs};

/// The event a sign-in in progress sends to the page.
pub const ACCOUNT_SIGN_IN_EVENT: &str = "account-sign-in";
pub const ACCOUNT_RECOGNISE_MS: u64 = 20_000;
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

/// The program's versions whose account commands are known.
const RULED_VERSIONS: [&str; 1] = ["2.1.358"];
const STATUS_ARGS: [&str; 2] = ["auth", "status"];
const LOGIN_ARGS: [&str; 2] = ["auth", "login"];
const LOGOUT_ARGS: [&str; 2] = ["auth", "logout"];
const VISIT_LINE: &str = "If the browser didn't open, visit:";
const WAITING_PROMPT: &str = "Paste code here if prompted >";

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

const TEXT_NOT_RULED: &str = "Peroun does not know this version's sign-in; sign in from a terminal";
const TEXT_UNKNOWN_CHOICE: &str = "This sign-in choice is not offered";
const TEXT_SIGNED_IN: &str = "This connection is signed in already";
const TEXT_CANCELLED: &str = "Cancelled";
const TEXT_TOO_LONG: &str = "Signing in took too long";
const TEXT_NOT_FINISHED: &str = "The sign-in did not finish";
const TEXT_NOT_STARTED: &str = "The agent program could not be started";
const TEXT_NOT_ACCOUNT: &str = "Not an account connection";
const TEXT_SIGN_OUT: &str = "Its sessions stop working until you sign in again.";
const TEXT_NO_PROGRAM: &str = "The agent program was not found";
const TEXT_NO_FOLDER: &str = "This connection's folder cannot be used";
const WHY_NO_PROGRAM: &str = "the agent program was not found";
const WHY_NO_FOLDER: &str = "its folder cannot be used";
const TEXT_ANYWAY: &str = "If it is still signed in, sign it out in a terminal first. Delete the \
                           connection and move its folder to the Trash anyway?";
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
}

impl AccountStatus {
    fn unknown() -> AccountStatus {
        AccountStatus {
            state: AccountState::Unknown,
            kind: None,
            routed: None,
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
    pub open_url: &'a dyn Fn(&str),
    pub consent: &'a dyn EditConsent,
    pub version: &'a str,
    pub now: &'a dyn Fn() -> Instant,
    /// Opens the fallback tab for a choice and answers its pty id.
    pub open_tab: &'a dyn Fn(Option<&str>) -> Result<String, String>,
}

impl AccountDeps<'_> {
    fn ruled(&self) -> bool {
        let version = self.version.split_whitespace().next().unwrap_or("");
        RULED_VERSIONS.contains(&version)
    }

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
    job: Option<peroun_winproc::Job>,
}

fn spawn(deps: &AccountDeps<'_>, args: &[&str], interactive: bool) -> Option<Run> {
    // The login waits on stdin for a pasted code; a closed stdin would end it at once.
    let (stdin, stderr) = if interactive {
        (Stdio::piped(), Stdio::piped())
    } else {
        (Stdio::null(), Stdio::null())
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
        .and_then(|job| job.assign(child.id()).map(|()| job))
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
}

/// A run that only answers: its exit code and output, or `None` when it could not start or
/// outlived `limit_ms` on the deps' clock.
fn run_quiet(deps: &AccountDeps<'_>, args: &[&str], limit_ms: u64) -> Option<(i32, String)> {
    let start = (deps.now)();
    let mut run = spawn(deps, args, false)?;
    let mut out = Vec::new();
    let code = loop {
        while let Ok(chunk) = run.output.try_recv() {
            keep_tail(&mut out, &chunk);
        }
        if let Some(code) = run.exited() {
            break code;
        }
        if deps.elapsed_ms(start) >= limit_ms {
            run.stop();
            return None;
        }
        std::thread::sleep(POLL);
    };
    let until = Instant::now() + DRAIN;
    while let Some(wait) = until.checked_duration_since(Instant::now()) {
        match run.output.recv_timeout(wait) {
            Ok(chunk) => keep_tail(&mut out, &chunk),
            Err(_) => break,
        }
    }
    Some((code, String::from_utf8_lossy(&out).into_owned()))
}

/// Appends, keeping at most `ACCOUNT_OUTPUT_MAX` bytes: the newest.
fn keep_tail(kept: &mut Vec<u8>, chunk: &[u8]) {
    kept.extend_from_slice(chunk);
    if kept.len() > ACCOUNT_OUTPUT_MAX {
        kept.drain(..kept.len() - ACCOUNT_OUTPUT_MAX);
    }
}

/// The program's status, read by its known fields; anything else is unknown.
pub fn status_with(deps: &AccountDeps<'_>) -> AccountStatus {
    if !deps.ruled() {
        return AccountStatus::unknown();
    }
    let Some((_, out)) = run_quiet(deps, &STATUS_ARGS, STATUS_MS) else {
        return AccountStatus::unknown();
    };
    let Ok(Value::Object(answer)) = serde_json::from_str::<Value>(out.trim()) else {
        return AccountStatus::unknown();
    };
    let (state, kind) = match answer.get("loggedIn") {
        Some(Value::Bool(false)) => (AccountState::SignedOut, None),
        Some(Value::Bool(true)) => {
            let kind = match answer.get("authMethod").and_then(Value::as_str) {
                Some("api_key") => Some(AccountKind::Key),
                _ => None,
            };
            (AccountState::SignedIn, kind)
        }
        _ => return AccountStatus::unknown(),
    };
    AccountStatus {
        state,
        kind,
        routed: None,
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

/// The account choices the program's version offers; none outside the ruled versions.
pub fn choices_with(deps: &AccountDeps<'_>) -> Vec<AccountChoice> {
    if !deps.ruled() {
        return Vec::new();
    }
    CHOICES
        .iter()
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

/// The offers of the program's version: a sign-in here only on the ruled versions.
pub fn offers_with(deps: &AccountDeps<'_>) -> Result<Offers, String> {
    Ok(Offers {
        login: deps.ruled(),
        status: true,
        logout: true,
        choices: choices_with(deps).into_iter().map(|c| c.id).collect(),
    })
}

/// A sign-in code, trimmed, once its shape is checked; no code is taken yet.
pub fn check_code<'a>(code: &'a str, state: Option<&str>) -> Result<&'a str, String> {
    let _ = (code, state);
    Err(TEXT_NOT_A_CODE.to_string())
}

/// The core's sign-in tabs and their tapped output.
#[derive(Debug, Default)]
pub struct SignInTabs {}

/// The sign-in tab's spec, its title, and whether it runs a login command.
pub fn terminal_spec_with(
    deps: &AccountDeps<'_>,
    folder: Option<&Path>,
    choice: Option<&str>,
) -> (PtySpec, String, bool) {
    let args = login_args(choice).unwrap_or_else(|| LOGIN_ARGS.to_vec());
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
        cwd: std::env::temp_dir(),
        env,
        cols: 120,
        rows: 40,
    };
    (spec, format!("Sign in: {name}"), true)
}

/// Writes a code into a sign-in tab waiting at its paste prompt.
pub fn tab_code_with(
    hub: &PtyHub,
    tabs: &SignInTabs,
    pty_id: &str,
    code: &str,
) -> Result<(), String> {
    let _ = (hub, tabs, pty_id, code);
    Err(TEXT_PASTE_IN_TERMINAL.to_string())
}

/// What a sign-in tab's output and exit say.
pub fn tab_state_with(
    hub: &PtyHub,
    tabs: &SignInTabs,
    pty_id: &str,
) -> Result<SignInTabState, String> {
    let _ = (hub, tabs, pty_id);
    Err(TEXT_NOT_A_TAB.to_string())
}

/// The status asked while a sign-in waits.
pub fn status_during_with(deps: &AccountDeps<'_>) -> AccountStatus {
    status_with(deps)
}

/// The login's arguments for a choice, the plain login for none.
fn login_args(choice: Option<&str>) -> Option<Vec<&'static str>> {
    let mut args = LOGIN_ARGS.to_vec();
    if let Some(id) = choice {
        args.push(CHOICES.iter().find(|c| c.id == id)?.option);
    }
    Some(args)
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
    if !deps.ruled() {
        return SignedOut {
            supported: false,
            done: false,
        };
    }
    let title = format!("Sign out of {}?", shown(connection_name, true));
    if !deps.consent.confirm_run(&title, TEXT_SIGN_OUT) {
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
/// `Ok(false)` when the owner cancels. For a ruled version a failed sign-out keeps the folder and
/// the connection; for another version the stable logout runs, and when it fails the owner is
/// asked again before the folder goes.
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
        if deps.ruled() {
            return Err(format!(
                "Could not sign out of {name}: {what}; its folder is kept"
            ));
        }
        let why = format!("Peroun does not know this version's sign-out, and {what}");
        if !confirm_anyway(deps.consent, &name, &why) {
            return Ok(false);
        }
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

fn confirm_anyway(consent: &dyn EditConsent, name: &str, why: &str) -> bool {
    let name = shown(name, true);
    let title = format!("Delete {name} without signing out?");
    let text = format!("Peroun could not sign {name} out: {why}. {TEXT_ANYWAY}");
    consent.confirm_run(&title, &text)
}

fn forget(store: &ProfileStore, id: &str, name: &str, trash: &dyn Trash) -> Result<bool, String> {
    if let Some(dir) = store.account_dir(id).filter(|d| own_entry(d)) {
        trash
            .delete(&dir)
            .map_err(|_| format!("Could not move the folder of {name} to the Trash"))?;
    }
    store.delete(id)?;
    Ok(true)
}

// The folder's own entry, a link moved as the link, and only under a plain accounts folder.
fn own_entry(dir: &Path) -> bool {
    let plain = |p: &Path| {
        std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !crate::profiles::is_link(&m))
    };
    dir.parent().is_some_and(plain) && std::fs::symlink_metadata(dir).is_ok()
}

/// Whether `id` names an account connection, whose delete signs out and trashes its folder.
pub fn is_account(store: &ProfileStore, id: &str) -> bool {
    store
        .profile(id)
        .is_ok_and(|p| matches!(p.kind, ProfileKind::Account { .. }))
}

/// `delete_with` with the native questions and the system's Trash; without the program or a
/// usable folder, `delete_unsigned_with`.
pub async fn delete_account(app: AppHandle, id: String) -> Result<bool, String> {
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
struct DeleteConsent(NativeConsent);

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

struct Active {
    key: String,
    cancel: Arc<AtomicBool>,
}

fn active() -> MutexGuard<'static, HashMap<String, Active>> {
    static RUNS: OnceLock<Mutex<HashMap<String, Active>>> = OnceLock::new();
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

/// Registers a run for `key`, or answers the id of the one already running.
fn register(key: &str) -> Result<(String, Arc<AtomicBool>), String> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut runs = active();
    if let Some((id, _)) = runs.iter().find(|(_, a)| a.key == key) {
        return Err(id.clone());
    }
    let id = format!(
        "login-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let cancel = Arc::new(AtomicBool::new(false));
    runs.insert(
        id.clone(),
        Active {
            key: key.to_string(),
            cancel: Arc::clone(&cancel),
        },
    );
    Ok((id, cancel))
}

struct Registered(String);

impl Drop for Registered {
    fn drop(&mut self) {
        active().remove(&self.0);
    }
}

/// Stops a sign-in in progress; its outcome is `failed` with "Cancelled".
pub fn sign_in_cancel(login_id: &str) {
    if let Some(run) = active().get(login_id) {
        run.cancel.store(true, Ordering::SeqCst);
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
    if !deps.ruled() {
        return Err(TEXT_NOT_RULED.to_string());
    }
    if !CHOICES.iter().any(|c| c.id == choice) {
        return Err(TEXT_UNKNOWN_CHOICE.to_string());
    }
    if let Some(host) = routed_with(&Map::new(), deps.env) {
        return Err(routed_text(&host));
    }
    // Checked before joining a run, so an id handed out always gets an outcome.
    if status_with(deps).state == AccountState::SignedIn {
        return Err(TEXT_SIGNED_IN.to_string());
    }
    let (login_id, cancel) = match register(&connection_key(deps.env)) {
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
    // The ruled versions open the page themselves (through `BROWSER`), so `open_url` stays
    // unused and one sign-in opens one page.
    let outcome = watch_login(deps, choice, start, &cancel, &|url| {
        emit(event(SignInPhase::Url, Some(url), None, None));
    });
    drop(registered);
    emit(match outcome {
        Outcome::Done => event(SignInPhase::Done, None, None, None),
        Outcome::Failed(message) => event(SignInPhase::Failed, None, Some(message), None),
        Outcome::Fallback(pty) => event(SignInPhase::Fallback, None, None, Some(pty)),
    });
    Ok(login_id)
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

/// What the login's output asks of the run.
enum Seen {
    Nothing,
    Address(String),
    Fallback,
}

/// The login's output, read line by line: only the unfinished line (bounded) and the last
/// line's cleaned text are kept.
struct Output {
    pending: Vec<u8>,
    last: String,
    after_visit: bool,
    address_shown: bool,
    data_at: Instant,
}

impl Output {
    fn new() -> Output {
        Output {
            pending: Vec::new(),
            last: String::new(),
            after_visit: false,
            address_shown: false,
            data_at: Instant::now(),
        }
    }

    fn push(&mut self, chunk: &[u8]) -> Seen {
        self.data_at = Instant::now();
        let mut seen = Seen::Nothing;
        let mut parts = chunk.split(|&b| b == b'\n').peekable();
        while let Some(part) = parts.next() {
            keep_tail(&mut self.pending, part);
            if parts.peek().is_none() {
                break;
            }
            let line = std::mem::take(&mut self.pending);
            match self.line(&String::from_utf8_lossy(&line)) {
                Seen::Nothing => {}
                Seen::Fallback => return Seen::Fallback,
                address => seen = address,
            }
        }
        seen
    }

    fn line(&mut self, raw: &str) -> Seen {
        let text = strip_escapes(raw);
        // A line printed after the program's own wait prompt shares its terminal line.
        let text = text.trim();
        let text = text
            .strip_prefix(WAITING_PROMPT)
            .map_or(text, str::trim_start);
        let shown = peroun_cli::text::clean_line(text, usize::MAX);
        if !shown.is_empty() {
            self.last = shown.chars().take(MESSAGE_MAX).collect();
        }
        let visit = std::mem::replace(&mut self.after_visit, text == VISIT_LINE);
        if !visit || self.address_shown {
            return Seen::Nothing;
        }
        if !good_address(text) {
            return Seen::Fallback;
        }
        self.address_shown = true;
        Seen::Address(text.to_string())
    }

    /// An unfinished line the program has stopped at, other than its own wait for the browser.
    fn asks(&self) -> bool {
        if self.pending.is_empty() || self.data_at.elapsed() < PROMPT_SETTLE {
            return false;
        }
        let text = strip_escapes(&String::from_utf8_lossy(&self.pending));
        let text = text.trim();
        !text.is_empty() && text != WAITING_PROMPT
    }

    fn finish(&mut self) {
        let line = std::mem::take(&mut self.pending);
        if !line.is_empty() {
            let _ = self.line(&String::from_utf8_lossy(&line));
        }
    }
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
fn strip_escapes(text: &str) -> String {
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

/// Watches the hidden login until it signs in, fails, is cancelled, or needs the tab; its
/// limits count from `start`, when the sign-in was asked for.
fn watch_login(
    deps: &AccountDeps<'_>,
    choice: &str,
    start: Instant,
    cancel: &AtomicBool,
    show_address: &dyn Fn(String),
) -> Outcome {
    let Some(args) = login_args(Some(choice)) else {
        return Outcome::Failed(TEXT_UNKNOWN_CHOICE.to_string());
    };
    let Some(mut run) = spawn(deps, &args, true) else {
        return Outcome::Failed(TEXT_NOT_STARTED.to_string());
    };
    let mut output = Output::new();
    let fall_back = |run: &mut Run| {
        run.stop();
        match (deps.open_tab)(Some(choice)) {
            Ok(pty) => Outcome::Fallback(pty),
            Err(e) => Outcome::Failed(e),
        }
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
            match output.push(&bytes) {
                Seen::Nothing => {}
                Seen::Address(url) => show_address(url),
                Seen::Fallback => return fall_back(&mut run),
            }
            chunk = run.output.try_recv().ok();
        }
        if cancel.load(Ordering::SeqCst) {
            run.stop();
            return Outcome::Failed(TEXT_CANCELLED.to_string());
        }
        if let Some(code) = run.exited() {
            return ended(deps, &mut run, &mut output, code);
        }
        let elapsed = deps.elapsed_ms(start);
        if elapsed >= ACCOUNT_SIGN_IN_MS {
            run.stop();
            return Outcome::Failed(TEXT_TOO_LONG.to_string());
        }
        if (!output.address_shown && elapsed >= ACCOUNT_RECOGNISE_MS) || output.asks() {
            return fall_back(&mut run);
        }
    }
}

/// The program exited: signed in only when it exited 0 and its status agrees.
fn ended(deps: &AccountDeps<'_>, run: &mut Run, output: &mut Output, code: i32) -> Outcome {
    let until = Instant::now() + DRAIN;
    while let Some(wait) = until.checked_duration_since(Instant::now()) {
        match run.output.recv_timeout(wait) {
            Ok(chunk) => {
                let _ = output.push(&chunk);
            }
            Err(_) => break,
        }
    }
    output.finish();
    if code == 0 && status_with(deps).state == AccountState::SignedIn {
        return Outcome::Done;
    }
    let last = std::mem::take(&mut output.last);
    Outcome::Failed(if code != 0 && !last.is_empty() {
        last
    } else {
        TEXT_NOT_FINISHED.to_string()
    })
}

/// The owner's environment, with the login shell's PATH and exports, as the agent's sessions
/// get it; worked out once.
struct Owner {
    env: Vec<(String, String)>,
    program: Option<PathBuf>,
    home: PathBuf,
    config: PathBuf,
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
            home: merged.home.clone(),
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

fn program_version(program: &Path, env: &[(String, String)]) -> String {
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
    run_quiet(&deps, &["--version"], VERSION_MS)
        .filter(|(code, _)| *code == 0)
        .map(|(_, out)| out.trim().to_string())
        .unwrap_or_default()
}

/// Opens the sign-in in a terminal tab: the same program, choice and environment.
fn open_terminal(
    app: &AppHandle,
    connection: &str,
    choice: Option<&str>,
) -> Result<TerminalOpened, String> {
    let owner = owner();
    let program = owner.program.as_deref().ok_or(TEXT_NO_PROGRAM)?;
    let args = login_args(choice).ok_or(TEXT_UNKNOWN_CHOICE)?;
    let store = app
        .try_state::<ProfileStore>()
        .ok_or_else(|| TEXT_STARTING.to_string())?;
    let mut env = run_env_with(&store, connection, &owner.env)?;
    if connection != INHERIT_ID {
        let folder = connection_key(&env);
        env.retain(|(k, _)| !account_removed().any(|r| same_name(k, r)));
        env.extend(tab_env(Path::new(&folder)));
    }
    let state = app
        .try_state::<AppState>()
        .ok_or_else(|| TEXT_STARTING.to_string())?;
    let name = program
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let title = format!("Sign in: {name}");
    let spec = PtySpec {
        program: program.to_path_buf(),
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: owner.home.clone(),
        env,
        cols: 120,
        rows: 40,
    };
    let pty_id = state
        .ptys()
        .open_command(spec, title.clone(), Runs::Agent)?;
    Ok(TerminalOpened {
        pty_id,
        title,
        login: Some(true),
    })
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
        let open_url = |url: &str| {
            let _ = tauri_plugin_opener::open_url(url, None::<&str>);
        };
        let open_tab =
            |choice: Option<&str>| open_terminal(&app, &connection, choice).map(|t| t.pty_id);
        let deps = AccountDeps {
            program,
            env: &env,
            open_url: &open_url,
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
) -> Result<AccountStatus, String> {
    let _ = during;
    let shown = connection.clone();
    let status = with_deps(app, connection, move |deps, _| AccountStatus {
        routed: routed_for(&shown, deps.env),
        ..status_with(deps)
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
    with_deps(app, connection, |deps, _| choices_with(deps)).await
}

#[tauri::command]
pub async fn account_sign_in(
    app: AppHandle,
    connection: String,
    choice_id: String,
) -> Result<LoginStarted, String> {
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
pub fn account_sign_in_cancel(login_id: String) -> Result<(), String> {
    sign_in_cancel(&login_id);
    Ok(())
}

#[tauri::command]
pub fn account_sign_in_code(login_id: String, code: String) -> Result<(), String> {
    let _ = (login_id, code);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn account_sign_in_tab_code<R: Runtime>(
    app: AppHandle<R>,
    pty_id: String,
    code: String,
) -> Result<(), String> {
    let _ = (app, pty_id, code);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn account_sign_in_tab_state<R: Runtime>(
    app: AppHandle<R>,
    pty_id: String,
) -> Result<SignInTabState, String> {
    let _ = (app, pty_id);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn account_sign_in_terminal(
    app: AppHandle,
    connection: String,
    choice_id: Option<String>,
) -> Result<TerminalOpened, String> {
    tauri::async_runtime::spawn_blocking(move || {
        open_terminal(&app, &connection, choice_id.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn account_sign_out(app: AppHandle, connection: String) -> Result<SignedOut, String> {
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
        assert!(is_account(&store, "acct-fake-1"));
        assert!(!is_account(&store, "gw-fake-1"));
        assert!(!is_account(&store, INHERIT_ID));
        assert!(!is_account(&store, "none-fake"));
    }

    #[test]
    fn the_sign_out_title_shows_hidden_characters() {
        let consent = crate::editor::consent::FakeConsent::answering(false);
        let no_tab = |_: Option<&str>| Err(String::new());
        let deps = AccountDeps {
            program: Path::new("/fake/bin/agent"),
            env: &[],
            open_url: &|_| {},
            consent: &consent,
            version: RULED_VERSIONS[0],
            now: &Instant::now,
            open_tab: &no_tab,
        };
        let answer = sign_out_with(&deps, "Fake\u{202e}name\n");
        assert!(!answer.done);
        let asked = consent.asked();
        let title = asked[0].lines().next().unwrap_or_default();
        assert_eq!(title, "Sign out of Fake<U+202E>name<U+000A>?");
    }

    #[test]
    fn only_the_line_after_visit_is_the_address() {
        let mut out = Output::new();
        let help = "https://example.invalid/help\n";
        assert!(matches!(out.push(help.as_bytes()), Seen::Nothing));
        let visit = format!("{VISIT_LINE}\nhttps://example.invalid/oauth/authorize?state=fake\n");
        match out.push(visit.as_bytes()) {
            Seen::Address(url) => assert!(url.ends_with("state=fake"), "{url}"),
            _ => panic!("the address after the visit line is shown"),
        }
    }
}
