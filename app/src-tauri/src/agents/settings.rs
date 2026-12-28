//! Settings → Agents: the agents found, the programs chosen and the custom agents.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};

use peroun_agents::custom::{
    self, custom_agent, custom_program_refusal, is_runnable, plain_form, program_refusal,
    validate_custom,
};
use peroun_agents::resolve::{AgentInfo, Launch, Resolved, info, infos, resolve};
use peroun_agents::settings::{AgentSettings, PROGRAM_MISSING, canonical};
use peroun_agents::table::{AGENT_PATHEXT, command, row};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use super::consent::{NativeConsent, command_line};
use super::types::AgentList;
use super::{AgentConsent, AgentsState, history};

const NOT_STARTED: &str = "The agent was not started";
const NOT_A_ROW: &str = "Only a listed agent can use a chosen program";
const UNKNOWN: &str = "This agent is not known";
const NO_SUCH_CUSTOM: &str = "This custom agent no longer exists";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Applies `change` to a copy, saves it, then keeps it; a failed save changes nothing.
fn change<T>(
    state: &AgentsState,
    change: impl FnOnce(&mut AgentSettings) -> Result<T, String>,
) -> Result<T, String> {
    let mut settings = lock(&state.settings);
    let mut next = settings.clone();
    let answer = change(&mut next)?;
    next.save(&state.folder)?;
    *settings = next;
    Ok(answer)
}

pub fn agents_list(state: &AgentsState, path: &OsStr, pathext: Option<&OsStr>) -> AgentList {
    let agents = infos(&lock(&state.settings), path, pathext);
    let notice = lock(&state.notice).take();
    AgentList { agents, notice }
}

/// `agents_list`'s list, its one-time notice left for the Settings view.
pub(crate) fn agents_infos(
    state: &AgentsState,
    path: &OsStr,
    pathext: Option<&OsStr>,
) -> Vec<AgentInfo> {
    infos(&lock(&state.settings), path, pathext)
}

/// The picked program in the plain form it is kept and launched in; a link stays a link, so
/// only consent follows it to its target.
fn picked_program(picked: &Path) -> Result<PathBuf, String> {
    let picked = plain_form(picked);
    if let Some(line) = program_refusal(picked) {
        return Err(line.to_string());
    }
    canonical(picked).ok_or_else(|| PROGRAM_MISSING.to_string())?;
    if let Some(line) = custom_program_refusal(picked) {
        return Err(line.to_string());
    }
    Ok(picked.to_path_buf())
}

/// Keeps the program the owner picks as a row's choice, in its plain form.
pub fn pick_program(
    state: &AgentsState,
    consent: &dyn AgentConsent,
    id: &str,
) -> Result<Option<String>, String> {
    if row(id).is_none() {
        return Err(NOT_A_ROW.to_string());
    }
    let Some(picked) = consent.pick_program() else {
        return Ok(None);
    };
    let program = picked_program(&picked)?;
    let kept = program.to_string_lossy().into_owned();
    change(state, |s| {
        s.chosen.insert(id.to_string(), program);
        Ok(())
    })?;
    Ok(Some(kept))
}

pub fn clear_program(state: &AgentsState, id: &str) -> Result<(), String> {
    change(state, |s| {
        s.chosen.remove(id);
        Ok(())
    })
}

fn is_secret(args: &[String]) -> bool {
    peroun_cli::mcp::redact_args(args) != args
}

/// Validates, asks for the program, shows the command line it will run, then keeps it.
pub fn add_custom(
    state: &AgentsState,
    consent: &dyn AgentConsent,
    name: String,
    args: Vec<String>,
    path: &OsStr,
    pathext: Option<&OsStr>,
) -> Result<Option<AgentInfo>, String> {
    validate_custom(&name, &args)?;
    let Some(picked) = consent.pick_program() else {
        return Ok(None);
    };
    let program = picked_program(&picked)?;
    if !consent.ask_add(&command_line(&program, &args), false, is_secret(&args)) {
        return Ok(None);
    }
    let id = change(state, |s| custom::add_custom(s, &name, program, args))?;
    Ok(info(&lock(&state.settings), &id, path, pathext))
}

/// The program stays; the new name and arguments are confirmed as the add was.
pub fn update_custom(
    state: &AgentsState,
    consent: &dyn AgentConsent,
    id: &str,
    name: String,
    args: Vec<String>,
    path: &OsStr,
    pathext: Option<&OsStr>,
) -> Result<Option<AgentInfo>, String> {
    validate_custom(&name, &args)?;
    let program = custom_agent(&lock(&state.settings), id)
        .map(|agent| agent.program.clone())
        .ok_or_else(|| NO_SUCH_CUSTOM.to_string())?;
    if let Some(line) = program_refusal(&program) {
        return Err(line.to_string());
    }
    if !consent.ask_add(&command_line(&program, &args), true, is_secret(&args)) {
        return Ok(None);
    }
    change(state, |s| custom::update_custom(s, id, &name, args))?;
    Ok(info(&lock(&state.settings), id, path, pathext))
}

/// Saves first, so `forget` runs only once the agent is gone from the settings.
pub fn remove_custom(
    state: &AgentsState,
    id: &str,
    forget: impl FnOnce(&str) -> Result<(), String>,
) -> Result<(), String> {
    // A listed agent's sessions are never forgotten through here; a custom id already gone
    // still is, so a removal whose `forget` failed can be repeated.
    if row(id).is_some() {
        return Err(NO_SUCH_CUSTOM.to_string());
    }
    change(state, |s| {
        custom::remove_custom(s, id);
        Ok(())
    })?;
    forget(id)
}

/// `remove_custom`, also removing the agent's listed sessions from the index at `index`.
pub fn remove_custom_in(state: &AgentsState, index: Option<&Path>, id: &str) -> Result<(), String> {
    remove_custom(state, id, |id| match index {
        Some(index) => history::forget_in(index, id),
        None => Ok(()),
    })
}

/// Drops the consent of the program `id` resolves to now.
pub fn forget(
    state: &AgentsState,
    id: &str,
    path: &OsStr,
    pathext: Option<&OsStr>,
) -> Result<(), String> {
    let resolved = resolve(&lock(&state.settings), id, path, pathext);
    match resolved {
        Resolved::Ready(launch) | Resolved::NeedsConsent(launch) => change(state, |s| {
            s.forget(&launch.program);
            Ok(())
        }),
        Resolved::Unknown => Err(UNKNOWN.to_string()),
        Resolved::NotFound { .. } | Resolved::Refused { .. } => Ok(()),
    }
}

/// Asks before `launch`'s program runs for the first time, and records the answer.
pub fn ensure_consent(
    state: &AgentsState,
    launch: &Launch,
    consent: &dyn AgentConsent,
) -> Result<(), String> {
    if let Some(line) = program_refusal(&launch.program) {
        return Err(line.to_string());
    }
    if lock(&state.settings).is_consented(&launch.program) {
        return Ok(());
    }
    let program = canonical(&launch.program)
        .filter(|p| is_runnable(p))
        .ok_or_else(|| PROGRAM_MISSING.to_string())?;
    // A start that arrives while the dialog for the same program is open takes its answer.
    let Some(_asking) = Asking::start(&program) else {
        return if lock(&state.settings).is_consented(&launch.program) {
            Ok(())
        } else {
            Err(NOT_STARTED.to_string())
        };
    };
    // The owner's name for a custom agent is never shown as what runs.
    let shown = match row(&launch.agent_id) {
        Some(row) => command(row),
        None => command_line(&launch.program, &launch.args),
    };
    if !consent.ask_start(&shown, &program, &launch.program) {
        return Err(NOT_STARTED.to_string());
    }
    change(state, |s| s.consent(&program))
}

fn asking() -> &'static (Mutex<HashSet<PathBuf>>, Condvar) {
    static ASKING: OnceLock<(Mutex<HashSet<PathBuf>>, Condvar)> = OnceLock::new();
    ASKING.get_or_init(Default::default)
}

/// The program whose start dialog is open; dropped once its answer is recorded.
struct Asking(PathBuf);

impl Asking {
    /// `None` after waiting for another caller's dialog for `program` to close.
    fn start(program: &Path) -> Option<Asking> {
        let (open, closed) = asking();
        let mut open = lock(open);
        if !open.contains(program) {
            open.insert(program.to_path_buf());
            return Some(Asking(program.to_path_buf()));
        }
        while open.contains(program) {
            open = closed.wait(open).unwrap_or_else(|e| e.into_inner());
        }
        None
    }
}

impl Drop for Asking {
    fn drop(&mut self) {
        let (open, closed) = asking();
        lock(open).remove(&self.0);
        closed.notify_all();
    }
}

pub(crate) fn pathext() -> Option<&'static OsStr> {
    cfg!(windows).then(|| OsStr::new(AGENT_PATHEXT))
}

/// The login shell's `PATH`, which a GUI launch does not carry, as recently read; `fresh` reads
/// it again.
pub(crate) fn login_path(fresh: bool) -> OsString {
    history::search_path(fresh).0
}

/// Runs `f` off the main thread, where a dialog may wait for the owner.
async fn blocking<R: Runtime, T: Send + 'static>(
    app: AppHandle<R>,
    f: impl FnOnce(&AgentsState, &AppHandle<R>) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || match app.try_state::<AgentsState>() {
        Some(state) => f(&state, &app),
        None => Err("Peroun is still starting".to_string()),
    })
    .await
    .map_err(|e| e.to_string())?
}

// The IPC command `agents_list` shares its name with the function above, so the macros
// `generate_handler!` looks up by that name forward to this command.
#[tauri::command(rename = "agents_list")]
pub(crate) async fn agents_list_command<R: Runtime>(
    app: AppHandle<R>,
) -> Result<AgentList, String> {
    blocking(app, |state, _| {
        Ok(agents_list(state, &login_path(false), pathext()))
    })
    .await
}

#[doc(hidden)]
macro_rules! __cmd__agents_list {
    (@metadata) => {
        $crate::agents::settings::__cmd__agents_list_command!(@metadata)
    };
    ($path:path, $invoke:ident) => {
        $crate::agents::settings::__cmd__agents_list_command!(
            $crate::agents::settings::agents_list_command,
            $invoke
        )
    };
}

#[doc(hidden)]
macro_rules! __tauri_command_name_agents_list {
    () => {
        "agents_list"
    };
}

pub(crate) use {__cmd__agents_list, __tauri_command_name_agents_list};

#[tauri::command]
pub async fn agents_pick_program<R: Runtime>(
    app: AppHandle<R>,
    id: String,
) -> Result<Option<String>, String> {
    blocking(app, move |state, app| {
        pick_program(state, &NativeConsent::new(app.clone()), &id)
    })
    .await
}

#[tauri::command]
pub async fn agents_clear_program<R: Runtime>(app: AppHandle<R>, id: String) -> Result<(), String> {
    blocking(app, move |state, _| clear_program(state, &id)).await
}

#[tauri::command]
pub async fn agents_add_custom<R: Runtime>(
    app: AppHandle<R>,
    name: String,
    args: Vec<String>,
) -> Result<Option<AgentInfo>, String> {
    blocking(app, move |state, app| {
        let consent = NativeConsent::new(app.clone());
        add_custom(state, &consent, name, args, &login_path(false), pathext())
    })
    .await
}

#[tauri::command]
pub async fn agents_update_custom<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    name: String,
    args: Vec<String>,
) -> Result<Option<AgentInfo>, String> {
    blocking(app, move |state, app| {
        let consent = NativeConsent::new(app.clone());
        update_custom(
            state,
            &consent,
            &id,
            name,
            args,
            &login_path(false),
            pathext(),
        )
    })
    .await
}

#[tauri::command]
pub async fn agents_remove_custom<R: Runtime>(app: AppHandle<R>, id: String) -> Result<(), String> {
    blocking(app, move |state, app| {
        let index = app
            .try_state::<crate::AppState>()
            .and_then(|s| s.index_path());
        remove_custom_in(state, index.as_deref(), &id)?;
        let _ = app.emit("index-updated", peroun_index::SyncReport::default());
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn agents_forget<R: Runtime>(app: AppHandle<R>, id: String) -> Result<(), String> {
    blocking(app, move |state, _| {
        forget(state, &id, &login_path(false), pathext())
    })
    .await
}
