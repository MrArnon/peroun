//! Signing in and out of the other agents from Settings and the start card.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use peroun_agents::custom::has_hidden;
use peroun_agents::resolve::{Launch, Resolved, resolve};
use peroun_paths::Os;
use peroun_pty::PtySpec;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use super::AgentsState;
use super::consent::{NativeConsent as AgentNativeConsent, command_line};
use super::settings::{login_path, pathext};
use crate::agent::commands::{AgentState, consented_launch};
use crate::agent::host::AgentHost;
use crate::config::confirm::{confirm_fits, shown};
use crate::editor::consent::{EditConsent, NativeConsent};
use crate::pty::{PtyHub, Runs};
use crate::state::AppState;

const NOT_TERMINAL: &str = "This sign-in method does not run in a terminal";
const TOO_LONG: &str = "This sign-in command is too long to show";
const HIDDEN: &str = "This sign-in command holds a hidden or control character";
const TOO_MANY: &str = "This sign-in method has too many or too long arguments or variables";
const BAD_NAME: &str = "This sign-in method sets a variable with an invalid name";
const WINDOWS_UNSAFE: &str =
    "This agent's command cannot be run safely on Windows; choose its .exe instead";
const NO_AGENT: &str = "This session's agent is no longer available";
const STARTING: &str = "Peroun is still starting";

const MAX_AUTH_ARGS: usize = 32;
const MAX_AUTH_ARG_CHARS: usize = 4_096;
const MAX_AUTH_ENV: usize = 64;
const COLS: u16 = 80;
const ROWS: u16 = 24;

// The sidecar's own limits (initialize, then the request) and room to start and stop.
const STATUS_TIMEOUT: Duration = Duration::from_secs(75);
const LOGOUT_TIMEOUT: Duration = Duration::from_secs(75);
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(345);

/// Variables that change program lookup, loading, or proxy and certificate trust.
const REFUSED_VARS: &[&str] = &[
    "PATH",
    "PATHEXT",
    "NODE_OPTIONS",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "NODE_EXTRA_CA_CERTS",
    "NODE_TLS_REJECT_UNAUTHORIZED",
    "GIT_SSL_NO_VERIFY",
    "NODE_PATH",
    "BASH_ENV",
    "ENV",
    "ZDOTDIR",
    "PYTHONPATH",
    "PYTHONSTARTUP",
    "PYTHONHOME",
    "RUBYOPT",
    "PERL5OPT",
    "JAVA_TOOL_OPTIONS",
    "_JAVA_OPTIONS",
    "ELECTRON_RUN_AS_NODE",
    "COMSPEC",
    "SystemRoot",
];
const REFUSED_PREFIXES: &[&str] = &["DYLD_", "LD_"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuthState {
    Authenticated,
    Unauthenticated,
    NotRequired,
    Unknown,
    NotDeclared,
    NotChecked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub state: AuthState,
    pub account: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalOpened {
    pub pty_id: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedOut {
    pub supported: bool,
    pub done: bool,
}

/// A sign-in method as the sidecar gives it to the core, `args` and `env` included.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AuthMethodRecord {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub terminal: bool,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

/// What a sign-in terminal runs: the program, its arguments, and the variables it sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtySpecParts {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

fn refused_var(name: &str) -> bool {
    REFUSED_VARS.iter().any(|v| v.eq_ignore_ascii_case(name))
        || REFUSED_PREFIXES.iter().any(|p| {
            name.len() >= p.len()
                && name.is_char_boundary(p.len())
                && name[..p.len()].eq_ignore_ascii_case(p)
        })
}

fn check_method(launch: &Launch, method: &AuthMethodRecord) -> Result<(), String> {
    let too_long = |s: &String| s.chars().count() > MAX_AUTH_ARG_CHARS;
    if method.args.len() > MAX_AUTH_ARGS
        || method.env.len() > MAX_AUTH_ENV
        || method.args.iter().any(too_long)
        || method.env.iter().any(|(k, v)| too_long(k) || too_long(v))
    {
        return Err(TOO_MANY.to_string());
    }
    let program = launch.program.to_string_lossy();
    let words = launch.args.iter().chain(&method.args).map(String::as_str);
    let vars = method
        .env
        .iter()
        .flat_map(|(k, v)| [k.as_str(), v.as_str()]);
    if std::iter::once(program.as_ref())
        .chain(words)
        .chain(vars)
        .any(has_hidden)
    {
        return Err(HIDDEN.to_string());
    }
    for name in method.env.keys() {
        if name.is_empty() || name.contains('=') {
            return Err(BAD_NAME.to_string());
        }
        if refused_var(name) {
            return Err(format!(
                "This sign-in method sets {name}, which a sign-in may not change"
            ));
        }
    }
    Ok(())
}

// cmd.exe acts on these even inside quotes, so no quoting makes them safe.
fn unsafe_for_cmd(text: &str) -> bool {
    text.contains(['"', '&', '|', '<', '>', '^', '%', '!', '(', ')', '\r', '\n'])
        || text.ends_with('\\')
}

fn system_root() -> String {
    let root = std::env::var("SystemRoot").unwrap_or_default();
    let b = root.as_bytes();
    let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\';
    if drive {
        root
    } else {
        r"C:\Windows".to_string()
    }
}

/// How the program runs on Windows: an `.exe` as it is, a `.cmd` or `.bat` through cmd.exe.
fn windows_command(program: &Path, args: Vec<String>) -> Result<(PathBuf, Vec<String>), String> {
    let text = program.to_string_lossy();
    if text.starts_with(r"\\") || text.starts_with("//") {
        return Err(WINDOWS_UNSAFE.to_string());
    }
    let ext = program
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "exe" {
        return Ok((program.to_path_buf(), args));
    }
    if ext != "cmd" && ext != "bat" {
        return Err(WINDOWS_UNSAFE.to_string());
    }
    if unsafe_for_cmd(&text) || args.iter().any(|a| unsafe_for_cmd(a)) {
        return Err(WINDOWS_UNSAFE.to_string());
    }
    // The pty quotes each word; a first word in quotes would lose them to `/s`, so `call` leads.
    let mut out: Vec<String> = ["/d", "/s", "/c"].map(String::from).to_vec();
    if text.contains(char::is_whitespace) {
        out.push("call".to_string());
    }
    out.push(text.into_owned());
    out.extend(args);
    let cmd = PathBuf::from(format!(r"{}\System32\cmd.exe", system_root()));
    Ok((cmd, out))
}

/// The launch's program and arguments, then the method's arguments, and the method's variables;
/// a method that could change what runs, or hides characters, is refused.
pub fn terminal_command(
    launch: &Launch,
    method: &AuthMethodRecord,
    os: Os,
) -> Result<PtySpecParts, String> {
    check_method(launch, method)?;
    let mut args = launch.args.clone();
    args.extend(method.args.iter().cloned());
    let (program, args) = match os {
        Os::Windows => windows_command(&launch.program, args)?,
        _ => (launch.program.clone(), args),
    };
    let env = method
        .env
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    Ok(PtySpecParts { program, args, env })
}

fn this_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

fn question(launch: &Launch, parts: &PtySpecParts) -> (String, String) {
    let name = shown(&launch.name, true);
    let mut text = format!(
        "Sign in to {name} in a terminal tab:\n\n{}",
        command_line(&parts.program, &parts.args)
    );
    if !parts.env.is_empty() {
        text.push_str("\n\nIt sets:");
        for (k, v) in &parts.env {
            text.push_str(&format!("\n{k}={v}"));
        }
    }
    text.push_str("\n\nIt runs as you.");
    ("Sign in in a terminal?".to_string(), text)
}

/// Asks, then opens the sign-in terminal in `cwd` with the agent's environment and the method's
/// variables over it; `None` when the owner cancels.
fn open_signed_in(
    host: &AgentHost,
    ptys: &PtyHub,
    consent: &dyn EditConsent,
    launch: &Launch,
    method: &AuthMethodRecord,
    cwd: &Path,
) -> Result<Option<TerminalOpened>, String> {
    if !method.terminal {
        return Err(NOT_TERMINAL.to_string());
    }
    let parts = terminal_command(launch, method, this_os())?;
    let (title, text) = question(launch, &parts);
    if !confirm_fits(&text) {
        return Err(TOO_LONG.to_string());
    }
    if !consent.confirm_run(&title, &text) {
        return Ok(None);
    }
    let windows = this_os() == Os::Windows;
    let same = |a: &str, b: &str| {
        if windows {
            a.eq_ignore_ascii_case(b)
        } else {
            a == b
        }
    };
    let mut env: Vec<(String, String)> = host
        .agent_env()
        .vars
        .iter()
        .filter(|(k, _)| !parts.env.iter().any(|(m, _)| same(k, m)))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    env.extend(parts.env);
    let spec = PtySpec {
        program: parts.program,
        args: parts.args,
        cwd: cwd.to_path_buf(),
        env,
        cols: COLS,
        rows: ROWS,
    };
    let title = terminal_title(launch);
    let pty_id = ptys.open_command(spec, title.clone(), Runs::Agent)?;
    Ok(Some(TerminalOpened { pty_id, title }))
}

fn terminal_title(launch: &Launch) -> String {
    format!("Sign in: {}", shown(&launch.name, true))
}

fn methods_of(value: &Value) -> Vec<AuthMethodRecord> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| serde_json::from_value(m.clone()).ok())
        .collect()
}

fn terminal_method(methods: &Value, method_id: &str) -> Result<AuthMethodRecord, String> {
    methods_of(methods)
        .into_iter()
        .find(|m| m.id == method_id && m.terminal)
        .ok_or_else(|| NOT_TERMINAL.to_string())
}

/// A terminal sign-in from a session's start card: the method comes from the session's latest
/// `authRequired` event in the core's record, the launch from the session's agent id.
pub fn sign_in_terminal_with(
    host: &AgentHost,
    ptys: &PtyHub,
    consent: &dyn EditConsent,
    resolve: &dyn Fn(&str) -> Option<Launch>,
    key: &str,
    method_id: &str,
) -> Result<Option<TerminalOpened>, String> {
    let history = host.history(key)?;
    let latest = history
        .iter()
        .rev()
        .map(|e| &e["event"])
        .find(|e| e["kind"] == "authRequired")
        .ok_or_else(|| NOT_TERMINAL.to_string())?;
    let method = terminal_method(&latest["methods"], method_id)?;
    let session = host.list().into_iter().find(|s| s.key == key);
    let session = session.ok_or_else(|| format!("unknown session {key}"))?;
    let agent_id = session.agent_id.ok_or(NO_AGENT)?;
    let launch = resolve(&agent_id).ok_or(NO_AGENT)?;
    open_signed_in(
        host,
        ptys,
        consent,
        &launch,
        &method,
        Path::new(&session.cwd),
    )
}

/// A terminal sign-in for a method the core holds, in `home`.
pub fn sign_in_terminal_for_agent_with(
    host: &AgentHost,
    ptys: &PtyHub,
    consent: &dyn EditConsent,
    launch: &Launch,
    method: &AuthMethodRecord,
    home: &Path,
) -> Result<Option<TerminalOpened>, String> {
    open_signed_in(host, ptys, consent, launch, method, home)
}

/// A terminal sign-in from Settings: the method comes from the core's own description of the
/// agent, made now when this run has none.
pub fn sign_in_terminal_described_with(
    host: &AgentHost,
    ptys: &PtyHub,
    consent: &dyn EditConsent,
    launch: &Launch,
    method_id: &str,
    home: &Path,
) -> Result<Option<TerminalOpened>, String> {
    let description = match described(host, launch) {
        Some(d) => d,
        None => describe(host, launch, home)?,
    };
    let method = terminal_method(&description["authMethods"], method_id)?;
    open_signed_in(host, ptys, consent, launch, &method, home)
}

/// The agent's sign-in state; "not checked" for one not described this run unless `check`.
pub fn auth_status_with(
    host: &AgentHost,
    launch: &Launch,
    home: &Path,
    check: bool,
) -> Result<AuthStatus, String> {
    if !check && described(host, launch).is_none() {
        return Ok(AuthStatus {
            state: AuthState::NotChecked,
            account: None,
        });
    }
    let answer = host.agent_request("agent/authStatus", launch, home, json!({}), STATUS_TIMEOUT)?;
    serde_json::from_value(answer).map_err(|e| e.to_string())
}

/// The agent's own sign-in method, on a short-lived process in `home`.
pub fn sign_in_with(
    host: &AgentHost,
    launch: &Launch,
    method_id: &str,
    home: &Path,
) -> Result<(), String> {
    let extra = json!({ "methodId": method_id });
    host.agent_request("agent/signIn", launch, home, extra, SIGN_IN_TIMEOUT)?;
    Ok(())
}

// Only a description this run made can say so; without one the agent is asked.
fn cannot_sign_out(description: Option<&Value>) -> bool {
    description.is_some_and(|d| d["logout"] == false)
}

/// Asks natively, then signs out on a short-lived process in `home`.
pub fn sign_out_with(
    host: &AgentHost,
    consent: &dyn EditConsent,
    launch: &Launch,
    home: &Path,
) -> Result<SignedOut, String> {
    if cannot_sign_out(described(host, launch).as_ref()) {
        return Ok(SignedOut {
            supported: false,
            done: false,
        });
    }
    let text = format!(
        "Sign out of {}? Its open sessions may stop working until you sign in again.",
        shown(&launch.name, true)
    );
    if !consent.confirm_run("Sign out?", &text) {
        return Ok(SignedOut {
            supported: true,
            done: false,
        });
    }
    let answer = host.agent_request("agent/logout", launch, home, json!({}), LOGOUT_TIMEOUT)?;
    let supported = answer["supported"] == true;
    Ok(SignedOut {
        supported,
        done: supported,
    })
}

// The descriptions this core made itself, per host, agent id and launch, for the app run. A host
// is named by its shared state's address and its home, so moving it keeps the name and a later
// host at a reused address with another home does not inherit it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DescribedKey {
    host: usize,
    home: PathBuf,
    agent_id: String,
    program: PathBuf,
    args: Vec<String>,
}

static DESCRIBED: std::sync::Mutex<Vec<(DescribedKey, Value)>> = std::sync::Mutex::new(Vec::new());

fn described_key(host: &AgentHost, launch: &Launch) -> DescribedKey {
    let env = host.agent_env();
    DescribedKey {
        host: std::ptr::from_ref(env) as usize,
        home: env.home.clone(),
        agent_id: launch.agent_id.clone(),
        program: launch.program.clone(),
        args: launch.args.clone(),
    }
}

fn remember(list: &mut Vec<(DescribedKey, Value)>, key: DescribedKey, answer: Value) {
    list.retain(|(k, _)| *k != key);
    list.push((key, answer));
}

fn described_list() -> std::sync::MutexGuard<'static, Vec<(DescribedKey, Value)>> {
    DESCRIBED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The description this run made of the agent's launch.
fn described(host: &AgentHost, launch: &Launch) -> Option<Value> {
    let key = described_key(host, launch);
    described_list()
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, d)| d.clone())
}

fn describe(host: &AgentHost, launch: &Launch, home: &Path) -> Result<Value, String> {
    let answer = host.describe_agent(launch, home)?;
    remember(
        &mut described_list(),
        described_key(host, launch),
        answer.clone(),
    );
    Ok(answer)
}

// The dialogs and the short-lived processes block, so the commands run off the async threads.
async fn blocking<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppHandle, &AgentsState, &AgentHost) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let agents = app.try_state::<AgentsState>().ok_or(STARTING)?;
        let state = app.try_state::<AgentState>().ok_or(STARTING)?;
        f(&app, &agents, state.host())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn launch_for(app: &AppHandle, agents: &AgentsState, id: &str) -> Result<Launch, String> {
    consented_launch(agents, &AgentNativeConsent::new(app.clone()), id, false)
}

fn home(host: &AgentHost) -> PathBuf {
    host.agent_env().home.clone()
}

#[tauri::command]
pub async fn agents_auth_status(
    app: AppHandle,
    id: String,
    check: Option<bool>,
) -> Result<AuthStatus, String> {
    let check = check == Some(true);
    blocking(app, move |app, agents, host| {
        if check {
            let launch = launch_for(app, agents, &id)?;
            return auth_status_with(host, &launch, &home(host), true);
        }
        let resolved = {
            let settings = agents
                .settings
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            resolve(&settings, &id, &login_path(false), pathext())
        };
        match resolved {
            Resolved::Ready(launch) => auth_status_with(host, &launch, &home(host), false),
            _ => Ok(AuthStatus {
                state: AuthState::NotChecked,
                account: None,
            }),
        }
    })
    .await
}

#[tauri::command]
pub async fn agents_sign_in(app: AppHandle, id: String, method_id: String) -> Result<(), String> {
    blocking(app, move |app, agents, host| {
        let launch = launch_for(app, agents, &id)?;
        sign_in_with(host, &launch, &method_id, &home(host))
    })
    .await
}

#[tauri::command]
pub async fn agents_sign_in_terminal(
    app: AppHandle,
    id: String,
    method_id: String,
) -> Result<Option<TerminalOpened>, String> {
    blocking(app, move |app, agents, host| {
        let launch = launch_for(app, agents, &id)?;
        let ptys = app.try_state::<AppState>().ok_or(STARTING)?;
        let consent = NativeConsent(app.clone());
        sign_in_terminal_described_with(
            host,
            ptys.ptys(),
            &consent,
            &launch,
            &method_id,
            &home(host),
        )
    })
    .await
}

#[tauri::command]
pub async fn agents_sign_out(app: AppHandle, id: String) -> Result<SignedOut, String> {
    blocking(app, move |app, agents, host| {
        let launch = launch_for(app, agents, &id)?;
        sign_out_with(host, &NativeConsent(app.clone()), &launch, &home(host))
    })
    .await
}

#[tauri::command]
pub async fn agent_sign_in_terminal(
    app: AppHandle,
    key: String,
    method_id: String,
) -> Result<Option<TerminalOpened>, String> {
    blocking(app, move |app, agents, host| {
        let ptys = app.try_state::<AppState>().ok_or(STARTING)?;
        let consent = NativeConsent(app.clone());
        let resolver = |id: &str| launch_for(app, agents, id).ok();
        sign_in_terminal_with(host, ptys.ptys(), &consent, &resolver, &key, &method_id)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::host::SidecarSpec;
    use std::collections::HashMap;

    fn launch(name: &str) -> Launch {
        Launch {
            agent_id: "custom-fake".to_string(),
            name: name.to_string(),
            program: PathBuf::from("/fake/bin/fake-agent"),
            args: vec!["--fake-acp".to_string()],
        }
    }

    fn method(env: &[(&str, &str)]) -> AuthMethodRecord {
        AuthMethodRecord {
            id: "fake-terminal".to_string(),
            name: String::new(),
            description: None,
            terminal: true,
            args: vec![],
            env: env
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
        }
    }

    fn host(home: &str) -> AgentHost {
        let spec = SidecarSpec {
            node: None,
            searched: vec![],
            script: PathBuf::from("/fake/sidecar.mjs"),
            env: vec![],
        };
        AgentHost::new(spec, |_, _| {}).with_env(peroun_paths::Env {
            os: this_os(),
            home: PathBuf::from(home),
            vars: HashMap::new(),
            path: vec![],
        })
    }

    #[test]
    fn variable_names_and_values_are_capped() {
        let fits = "v".repeat(MAX_AUTH_ARG_CHARS);
        let over = "v".repeat(MAX_AUTH_ARG_CHARS + 1);
        let l = launch("fake-agent");
        assert!(terminal_command(&l, &method(&[("FAKE_VAR", &fits)]), Os::Linux).is_ok());
        let fits_name = format!("F{}", &fits[1..]);
        assert!(terminal_command(&l, &method(&[(&fits_name, "x")]), Os::Linux).is_ok());
        let long_value = terminal_command(&l, &method(&[("FAKE_VAR", &over)]), Os::Linux);
        assert_eq!(long_value.unwrap_err(), TOO_MANY);
        let long_name = format!("F{}", &over[1..]);
        let long_name = terminal_command(&l, &method(&[(&long_name, "x")]), Os::Linux);
        assert_eq!(long_name.unwrap_err(), TOO_MANY);
    }

    #[test]
    fn the_title_marks_hidden_characters() {
        assert_eq!(
            terminal_title(&launch("fake\u{202E}agent")),
            "Sign in: fake<U+202E>agent"
        );
        assert_eq!(terminal_title(&launch("fake-agent")), "Sign in: fake-agent");
    }

    #[test]
    fn a_description_is_kept_once_per_launch() {
        let host = host("/fake/home-kept-once");
        let key = described_key(&host, &launch("fake-agent"));
        let mut list = Vec::new();
        remember(&mut list, key.clone(), json!({ "n": 1 }));
        remember(&mut list, key.clone(), json!({ "n": 2 }));
        assert_eq!(list, vec![(key, json!({ "n": 2 }))]);
    }

    #[test]
    fn another_host_does_not_see_the_description() {
        let one = host("/fake/home-one");
        let other = host("/fake/home-other");
        let l = launch("fake-agent");
        remember(&mut described_list(), described_key(&one, &l), json!({}));
        assert!(described(&one, &l).is_some());
        assert!(described(&other, &l).is_none());
    }

    #[test]
    fn sign_out_does_not_ask_an_agent_that_cannot_sign_out() {
        assert!(cannot_sign_out(Some(&json!({ "logout": false }))));
        assert!(!cannot_sign_out(Some(&json!({ "logout": true }))));
        assert!(!cannot_sign_out(None));
    }
}
