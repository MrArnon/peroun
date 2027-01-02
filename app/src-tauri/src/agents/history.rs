//! Other agents' sessions as their own lists give them, kept in the session index.

use std::any::Any;
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use peroun_agents::resolve::{Launch, Resolved, resolve};
use peroun_agents::settings::AgentSettings;
use peroun_index::{Listed, ListedSession, MAX_LISTED_PER_AGENT, SessionSource, Store, SyncReport};
use serde::Deserialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use super::consent::NativeConsent;
use super::settings::ensure_consent;
use super::types::HistoryReport;
use super::{AgentConsent, AgentsState};
use crate::agent::{AgentHost, AgentState, LiveSession};
use crate::state::AppState;

const NO_INDEX: &str = "The session index is not available";
const ALREADY_READING: &str = "Reading this agent's sessions already";
const UNREADABLE: &str = "Could not read the agent's sessions";
const STARTING: &str = "Peroun is still starting";
const INDEX_EVENT: &str = "index-updated";
const LOGIN_SHELL_TIMEOUT: Duration = Duration::from_secs(5);
const PATH_REUSE: Duration = Duration::from_secs(30);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    supported: bool,
    #[serde(default)]
    sessions: Vec<Value>,
    #[serde(default)]
    truncated: bool,
    #[serde(default)]
    dropped: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    session_id: String,
    cwd: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    updated_ms: Option<i64>,
}

fn rows_of(listing: Listing) -> (Vec<ListedSession>, bool, u32) {
    let mut truncated = listing.truncated;
    let mut dropped = listing.dropped;
    let mut rows = Vec::new();
    for value in listing.sessions {
        let row = serde_json::from_value::<Entry>(value)
            .ok()
            .map(|e| ListedSession {
                session_id: e.session_id,
                cwd: e.cwd,
                title: e.title,
                updated_ms: e.updated_ms,
            })
            .filter(ListedSession::is_storable);
        match row {
            Some(_) if rows.len() == MAX_LISTED_PER_AGENT => {
                truncated = true;
                break;
            }
            Some(row) => rows.push(row),
            None => dropped = dropped.saturating_add(1),
        }
    }
    (rows, truncated, dropped)
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Lists `launch`'s sessions and replaces its listed rows in the index at `index`, through a
/// connection of its own.
pub fn refresh(
    index: &Path,
    launch: &Launch,
    list: impl FnOnce(&Launch) -> Result<Value, String>,
) -> Result<HistoryReport, String> {
    let listing: Listing =
        serde_json::from_value(list(launch)?).map_err(|_| UNREADABLE.to_string())?;
    if !listing.supported {
        return Ok(HistoryReport {
            supported: false,
            count: 0,
            truncated: false,
            dropped: 0,
        });
    }
    let (rows, truncated, dropped) = rows_of(listing);
    let offered = rows.len();
    let store = Store::open(index).map_err(|e| e.to_string())?;
    let mut source = Listed {
        agent: launch.agent_id.clone(),
        rows,
        store,
    };
    let written = source.sync().map_err(|e| e.to_string())?.files_changed;
    Ok(HistoryReport {
        supported: true,
        count: written,
        truncated,
        dropped: dropped.saturating_add(count(offered).saturating_sub(written)),
    })
}

/// The command's steps with the resolving and listing injected; `resolve` includes consent.
pub fn refresh_command(
    index: Option<&Path>,
    resolve: impl FnOnce() -> Result<Launch, String>,
    list: impl FnOnce(&Launch) -> Result<Value, String>,
) -> Result<HistoryReport, String> {
    let index = index.ok_or(NO_INDEX)?;
    let launch = resolve()?;
    refresh(index, &launch, list)
}

/// Removes the agent's listed sessions from the index at `index`.
pub fn forget_in(index: &Path, agent_id: &str) -> Result<(), String> {
    Store::open(index)
        .and_then(|mut store| store.replace_listed(agent_id, &[]))
        .map(drop)
        .map_err(|e| e.to_string())
}

/// The agent whose sessions to read again after `event`: only a consented agent's `closed`.
pub fn should_refresh(
    live: &LiveSession,
    event: &Value,
    consented: impl Fn(&str) -> bool,
) -> Option<String> {
    if event["kind"].as_str() != Some("closed") {
        return None;
    }
    live.agent_id.clone().filter(|id| consented(id))
}

fn running() -> &'static Mutex<HashSet<String>> {
    static RUNNING: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    RUNNING.get_or_init(Mutex::default)
}

/// Marks a refresh of one agent as running until dropped.
struct Running(String);

impl Running {
    fn start(id: &str) -> Option<Running> {
        let mut set = running().lock().unwrap_or_else(|e| e.into_inner());
        set.insert(id.to_string()).then(|| Running(id.to_string()))
    }
}

/// Runs `work` unless a refresh of `id` runs; spares a second refresh the login shell.
fn unless_running<T>(id: &str, work: impl FnOnce() -> T) -> Result<T, String> {
    let busy = running()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains(id);
    if busy {
        return Err(ALREADY_READING.to_string());
    }
    Ok(work())
}

impl Drop for Running {
    fn drop(&mut self) {
        running()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&self.0);
    }
}

fn settings_of(agents: &AgentsState) -> MutexGuard<'_, AgentSettings> {
    agents.settings.lock().unwrap_or_else(|e| e.into_inner())
}

fn resolve_launch(
    agents: &AgentsState,
    consent: &dyn AgentConsent,
    id: &str,
    path: &OsStr,
    pathext: Option<&OsStr>,
) -> Result<Launch, String> {
    let resolved = resolve(&settings_of(agents), id, path, pathext);
    match resolved {
        Resolved::Ready(launch) => Ok(launch),
        Resolved::NeedsConsent(launch) => {
            ensure_consent(agents, &launch, consent)?;
            Ok(launch)
        }
        Resolved::NotFound { hint } if hint.is_empty() => {
            Err("The agent program was not found".to_string())
        }
        Resolved::NotFound { hint } => Err(format!(
            "The agent program was not found; install it with {hint}"
        )),
        Resolved::Refused { reason } => Err(reason),
        Resolved::Unknown => Err("Unknown agent".to_string()),
    }
}

/// Never asks: a session's close reads an agent's sessions only once it has consent.
struct NoDialog;

impl AgentConsent for NoDialog {
    fn ask_start(&self, _command: &str, _program: &Path, _launch: &Path) -> bool {
        false
    }

    fn ask_add(&self, _command_line: &str, _editing: bool, _secret_warning: bool) -> bool {
        false
    }

    fn pick_program(&self) -> Option<PathBuf> {
        None
    }
}

/// Keeps the last value for a while; callers arriving together wait for one computation.
struct Recent<T> {
    slot: Mutex<Option<(Instant, T)>>,
    reuse: Duration,
}

impl<T: Clone> Recent<T> {
    const fn new(reuse: Duration) -> Self {
        Recent {
            slot: Mutex::new(None),
            reuse,
        }
    }

    fn get(&self, fresh: bool, compute: impl FnOnce() -> T) -> T {
        let mut slot = self.slot.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, value)) = slot.as_ref().filter(|_| !fresh)
            && at.elapsed() < self.reuse
        {
            return value.clone();
        }
        let value = compute();
        *slot = Some((Instant::now(), value.clone()));
        value
    }
}

// Every agent lookup reads this one PATH, so Settings, starts and refreshes find the same program.
static LOGIN_PATH: Recent<OsString> = Recent::new(PATH_REUSE);

fn login_path_with(fresh: bool, compute: impl FnOnce() -> OsString) -> OsString {
    LOGIN_PATH.get(fresh, compute)
}

/// The login shell's `PATH`, and on Windows the agents' own `PATHEXT`. `fresh` runs the shell
/// even when it ran a moment ago.
pub(crate) fn search_path(fresh: bool) -> (OsString, Option<OsString>) {
    let path = login_path_with(fresh, || {
        let read = if fresh {
            peroun_paths::shell::with_fresh_login_shell
        } else {
            peroun_paths::with_login_shell
        };
        let (env, _) = read(peroun_paths::Env::current(), LOGIN_SHELL_TIMEOUT);
        std::env::join_paths(&env.path).unwrap_or_default()
    });
    let pathext = cfg!(windows).then(|| OsString::from(peroun_agents::table::AGENT_PATHEXT));
    (path, pathext)
}

fn is_consented(agents: &AgentsState, id: &str, path: &OsStr, pathext: Option<&OsStr>) -> bool {
    let settings = settings_of(agents);
    match resolve(&settings, id, path, pathext) {
        Resolved::Ready(launch) | Resolved::NeedsConsent(launch) => {
            settings.is_consented(&launch.program)
        }
        _ => false,
    }
}

/// The command's body: resolve with consent, list through the host, replace the listed rows.
#[allow(clippy::too_many_arguments)]
pub fn refresh_agent(
    agents: &AgentsState,
    host: &AgentHost,
    index: Option<&Path>,
    data: &Path,
    consent: &dyn AgentConsent,
    id: &str,
    path: &OsStr,
    pathext: Option<&OsStr>,
) -> Result<HistoryReport, String> {
    let _running = Running::start(id).ok_or(ALREADY_READING)?;
    refresh_command(
        index,
        || resolve_launch(agents, consent, id, path, pathext),
        |launch| host.list_agent_sessions(launch, data),
    )
}

/// `after_event`'s body: reads a consented agent's sessions again once one of its sessions
/// closed, unless a refresh of that agent runs; never asks the owner.
pub fn after_event_with(
    agents: &AgentsState,
    host: &AgentHost,
    index: Option<&Path>,
    data: &Path,
    live: &LiveSession,
    event: &Value,
) -> Option<Result<HistoryReport, String>> {
    if event["kind"].as_str() != Some("closed") {
        return None;
    }
    live.agent_id.as_ref()?;
    // At quit every session closes; a login shell started then would outlive the app.
    if host.is_stopping() {
        return None;
    }
    // Sessions closing together share one login shell; the guard waits for consent.
    let (path, pathext) = search_path(false);
    let pathext = pathext.as_deref();
    let id = should_refresh(live, event, |id| is_consented(agents, id, &path, pathext))?;
    let _running = Running::start(&id)?;
    Some(refresh_command(
        index,
        || resolve_launch(agents, &NoDialog, &id, &path, pathext),
        |launch| host.list_agent_sessions(launch, data),
    ))
}

fn notify_sidebar<R: Runtime>(app: &AppHandle<R>, report: &HistoryReport) {
    if !report.supported {
        return;
    }
    let sync = SyncReport {
        files_changed: report.count,
        ..SyncReport::default()
    };
    let _ = app.emit(INDEX_EVENT, sync);
}

fn data_folder<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

// Only the native runtime has dialogs; elsewhere nothing is asked, as if the owner cancelled.
fn consent_of<R: Runtime>(app: &AppHandle<R>) -> Box<dyn AgentConsent> {
    match (app as &dyn Any).downcast_ref::<AppHandle>() {
        Some(native) => Box::new(NativeConsent::new(native.clone())),
        None => Box::new(NoDialog),
    }
}

#[tauri::command]
pub async fn agents_refresh_history<R: Runtime>(
    app: AppHandle<R>,
    id: String,
) -> Result<HistoryReport, String> {
    let worker = app.clone();
    let report = tauri::async_runtime::spawn_blocking(move || {
        let agents = worker.try_state::<AgentsState>().ok_or(STARTING)?;
        let agent = worker.try_state::<AgentState>().ok_or(STARTING)?;
        let index = worker.try_state::<AppState>().ok_or(STARTING)?.index_path();
        let data = data_folder(&worker)?;
        let (path, pathext) = unless_running(&id, || search_path(true))?;
        let consent = consent_of(&worker);
        refresh_agent(
            &agents,
            agent.host(),
            index.as_deref(),
            &data,
            consent.as_ref(),
            &id,
            &path,
            pathext.as_deref(),
        )
    })
    .await
    .map_err(|e| e.to_string())??;
    notify_sidebar(&app, &report);
    Ok(report)
}

/// Runs for every agent event the host emits; `key` is the session's.
pub fn after_event<R: Runtime>(app: &AppHandle<R>, key: &str, event: &Value) {
    if event["kind"].as_str() != Some("closed") {
        return;
    }
    let (app, key, event) = (app.clone(), key.to_string(), event.clone());
    std::thread::spawn(move || {
        let (Some(agents), Some(agent), Some(state)) = (
            app.try_state::<AgentsState>(),
            app.try_state::<AgentState>(),
            app.try_state::<AppState>(),
        ) else {
            return;
        };
        let Ok(data) = data_folder(&app) else {
            return;
        };
        let host = agent.host();
        let Some(live) = host.list().into_iter().find(|s| s.key == key) else {
            return;
        };
        let index = state.index_path();
        if let Some(Ok(report)) =
            after_event_with(&agents, host, index.as_deref(), &data, &live, &event)
        {
            notify_sidebar(&app, &report);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn listing(sessions: Vec<Value>) -> Listing {
        serde_json::from_value(json!({ "supported": true, "sessions": sessions })).unwrap()
    }

    #[test]
    fn refused_entries_do_not_use_up_the_cap() {
        let mut sessions = vec![json!({ "sessionId": "bad id", "cwd": "/w" })];
        sessions.extend(
            (0..MAX_LISTED_PER_AGENT).map(|i| json!({ "sessionId": format!("s{i}"), "cwd": "/w" })),
        );
        let (rows, truncated, dropped) = rows_of(listing(sessions));
        assert_eq!(rows.len(), MAX_LISTED_PER_AGENT);
        assert!(!truncated);
        assert_eq!(dropped, 1);
    }

    #[test]
    fn entries_past_the_cap_truncate() {
        let sessions = (0..=MAX_LISTED_PER_AGENT)
            .map(|i| json!({ "sessionId": format!("s{i}"), "cwd": "/w" }))
            .collect();
        let (rows, truncated, dropped) = rows_of(listing(sessions));
        assert_eq!(rows.len(), MAX_LISTED_PER_AGENT);
        assert!(truncated);
        assert_eq!(dropped, 0);
    }

    #[test]
    fn an_unreadable_listing_quotes_nothing_from_it() {
        let dir = tempfile::tempdir().unwrap();
        let launch = Launch {
            agent_id: "beta-agent".into(),
            name: "Beta".into(),
            program: PathBuf::from("/fake/beta"),
            args: Vec::new(),
        };
        let err = refresh(&dir.path().join("index.db"), &launch, |_| {
            Ok(json!({ "supported": "fake-secret-value" }))
        })
        .unwrap_err();
        assert_eq!(err, UNREADABLE);
    }

    #[test]
    fn a_running_refresh_spares_the_second_its_work() {
        let id = "unit-busy-agent";
        let held = Running::start(id).unwrap();
        let mut ran = false;
        let err = unless_running(id, || ran = true).unwrap_err();
        assert_eq!(err, ALREADY_READING);
        assert!(!ran);
        drop(held);
        assert_eq!(unless_running(id, || 7), Ok(7));
    }

    #[test]
    fn a_recent_value_is_reused_until_it_ages_or_is_asked_fresh() {
        let recent = Recent::new(Duration::from_secs(60));
        let runs = std::sync::atomic::AtomicU32::new(0);
        let compute = || runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        assert_eq!(recent.get(false, compute), 1);
        assert_eq!(recent.get(false, compute), 1);
        assert_eq!(recent.get(true, compute), 2);
        assert_eq!(recent.get(false, compute), 2);
        let aged = Recent::new(Duration::ZERO);
        assert_eq!(aged.get(false, compute), 3);
        assert_eq!(aged.get(false, compute), 4);
    }

    #[test]
    fn callers_arriving_together_share_one_computation() {
        let recent = Recent::new(Duration::from_secs(60));
        let runs = std::sync::atomic::AtomicU32::new(0);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    recent.get(false, || {
                        std::thread::sleep(Duration::from_millis(50));
                        runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
                    })
                });
            }
        });
        assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[test]
    fn settings_starts_and_refreshes_read_one_recent_path() {
        let seeded = login_path_with(true, || OsString::from("/fake/seeded/bin"));
        assert_eq!(crate::agents::settings::login_path(false), seeded);
        assert_eq!(search_path(false).0, seeded);
    }

    #[test]
    fn no_refresh_starts_once_the_host_is_stopping() {
        use crate::agent::SidecarSpec;
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("fake-closing-agent");
        std::fs::write(&program, b"#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(&program, mode).unwrap();
        }
        let mut settings = AgentSettings::default();
        let id = peroun_agents::custom::add_custom(&mut settings, "Fake", program.clone(), vec![])
            .unwrap();
        settings.consent(&program).unwrap();
        let agents = AgentsState {
            folder: dir.path().to_path_buf(),
            settings: Mutex::new(settings),
            notice: Mutex::new(None),
        };
        let spec = SidecarSpec {
            node: None,
            searched: vec![],
            script: dir.path().join("missing-sidecar.js"),
            env: vec![],
        };
        let host = AgentHost::new(spec, |_, _| {});
        host.shutdown();
        let live = LiveSession {
            key: "s-1".into(),
            cwd: "/fake/work".into(),
            resume_id: None,
            agent_session_id: None,
            profile_id: None,
            permission_mode: None,
            model: None,
            state: "closed".into(),
            agent_id: Some(id),
        };
        let closed = json!({ "kind": "closed", "reason": "fake reason" });
        login_path_with(true, || OsString::from("/fake/seeded/bin"));
        let report = after_event_with(&agents, &host, None, dir.path(), &live, &closed);
        assert!(report.is_none(), "{report:?}");
    }
}
