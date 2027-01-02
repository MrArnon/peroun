//! The agent's own sign-in: a terminal tab that runs the agent's documented sign-in command in
//! the owner's own setup, and the one list of the rows and their kinds.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_agents::own::{FOLDER_WHY, OwnSignIn, RowConnection, connection_on, own_sign_in};
use peroun_agents::resolve::{Launch, Resolved, resolve};
use peroun_agents::rows::rows;
use peroun_agents::table::{AgentRow, account_on, row};
use peroun_paths::Os;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::agent_account::companion;
use super::consent::NativeConsent as AgentNativeConsent;
use super::settings::{ensure_consent, login_path, pathext};
use super::signin::{
    AuthMethodRecord, PtySpecParts, TerminalOpened, sign_in_terminal_for_agent_with,
    terminal_command,
};
use super::{AgentConsent, AgentsState};
use crate::agent::commands::AgentState;
use crate::editor::consent::{EditConsent, NativeConsent};
use crate::state::AppState;
use crate::{AgentHost, PtyHub};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentAccountRow {
    pub id: String,
    /// The row's program name, no arguments.
    pub command: String,
    /// "folder" or "own".
    pub kind: Option<String>,
    pub ready: bool,
    pub missing: Option<String>,
    pub unavailable: Option<String>,
    pub why: Option<String>,
    pub step: Option<String>,
    pub sign_out: Option<String>,
}

const NOT_INSTALLED: &str = "Not installed";
const OFF_SYSTEM: &str = "Connections for this agent are not available on this system";
const NO_SIGN_OUT: &str = "This agent signs out in its own way; see its help.";

/// The companion a row signs in with on `os`, if any.
fn companion_name(row: &AgentRow, os: Os, kind: Option<RowConnection>) -> Option<&'static str> {
    match kind? {
        RowConnection::Folder => account_on(row, os)?.program,
        RowConnection::Own => own_sign_in(row.id)?.program,
    }
}

/// Every row of the table, in its order, with its kind on `os`.
pub fn account_rows_with(
    os: Os,
    found: &dyn Fn(&AgentRow) -> Option<PathBuf>,
    path: &OsStr,
) -> Vec<AgentAccountRow> {
    rows()
        .iter()
        .map(|row| {
            let kind = connection_on(row, os);
            let program = found(row);
            let missing = companion_name(row, os, kind)
                .filter(|name| companion(row, name, program.as_deref(), path).is_none());
            let unavailable = if program.is_none() {
                Some(NOT_INSTALLED)
            } else if kind.is_none() {
                Some(OFF_SYSTEM)
            } else {
                None
            };
            let own = (kind == Some(RowConnection::Own))
                .then(|| own_sign_in(row.id))
                .flatten();
            let why = match kind {
                Some(RowConnection::Folder) => Some(FOLDER_WHY),
                Some(RowConnection::Own) => own.map(|o| o.why),
                None => None,
            };
            AgentAccountRow {
                id: row.id.to_string(),
                command: row.programs.first().copied().unwrap_or(row.id).to_string(),
                kind: kind.map(|k| kind_name(k).to_string()),
                ready: kind.is_some() && program.is_some() && missing.is_none(),
                missing: missing.map(str::to_string),
                unavailable: unavailable.map(str::to_string),
                why: why.map(str::to_string),
                step: own.and_then(|o| o.step).map(str::to_string),
                sign_out: own.map(|o| o.sign_out.unwrap_or(NO_SIGN_OUT).to_string()),
            }
        })
        .collect()
}

fn kind_name(kind: RowConnection) -> &'static str {
    match kind {
        RowConnection::Folder => "folder",
        RowConnection::Own => "own",
    }
}

const FOLDER_KIND: &str =
    "This agent signs in to a connection of its own; choose one under Connections";
const NO_KIND: &str = "This agent has no sign-in Peroun can start on this system";
const NOT_FOUND: &str = "The agent program was not found";
const NOT_OPENED: &str = "The sign-in tab was not opened";
const STARTING: &str = "Peroun is still starting";
const FOLDER_REFUSED: &str = "The sign-in folder is not a private folder";

fn tab_launch(row: &AgentRow, own: &OwnSignIn, program: &Path) -> Launch {
    let name = own
        .program
        .or(row.programs.first().copied())
        .unwrap_or(row.id);
    Launch {
        agent_id: row.id.to_string(),
        name: name.to_string(),
        program: program.to_path_buf(),
        args: vec![],
    }
}

fn tab_method(row: &AgentRow, own: &OwnSignIn) -> AuthMethodRecord {
    AuthMethodRecord {
        id: row.id.to_string(),
        name: String::new(),
        description: None,
        terminal: true,
        args: own.sign_in.iter().map(|a| a.to_string()).collect(),
        env: BTreeMap::new(),
    }
}

/// What the own sign-in tab runs: `program` with the row's `sign_in`, never its own arguments.
pub fn own_tab_parts(
    row: &AgentRow,
    own: &OwnSignIn,
    program: &Path,
    os: Os,
) -> Result<PtySpecParts, String> {
    terminal_command(&tab_launch(row, own, program), &tab_method(row, own), os)
}

/// The program the own sign-in runs, found but not yet consented.
fn sign_in_program(
    agents: &AgentsState,
    row: &AgentRow,
    own: &OwnSignIn,
    path: &OsStr,
) -> Result<Launch, String> {
    let resolved = {
        let settings = agents
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        resolve(&settings, row.id, path, pathext())
    };
    let launch = match resolved {
        Resolved::Ready(launch) | Resolved::NeedsConsent(launch) => launch,
        Resolved::NotFound { .. } | Resolved::Unknown => return Err(NOT_FOUND.to_string()),
        Resolved::Refused { reason } => return Err(reason),
    };
    let Some(name) = own.program else {
        return Ok(launch);
    };
    let found = companion(row, name, Some(&launch.program), path)
        .ok_or_else(|| format!("This sign-in needs `{name}`, which was not found"))?;
    // Not a row id, so the first-run question shows the companion's own path.
    Ok(Launch {
        agent_id: name.to_string(),
        name: name.to_string(),
        program: found,
        args: vec![],
    })
}

/// Opens the own sign-in tab of row `id`, its program resolved on `path`; `None` when the owner
/// cancels the tab's question.
#[allow(clippy::too_many_arguments)]
pub fn own_sign_in_with(
    host: &AgentHost,
    ptys: &PtyHub,
    agents: &AgentsState,
    agent_consent: &dyn AgentConsent,
    tab_consent: &dyn EditConsent,
    id: &str,
    path: &OsStr,
    os: Os,
    cwd: &Path,
) -> Result<Option<TerminalOpened>, String> {
    let row = row(id).ok_or(NO_KIND)?;
    let own = match connection_on(row, os) {
        Some(RowConnection::Folder) => return Err(FOLDER_KIND.to_string()),
        Some(RowConnection::Own) => own_sign_in(row.id).ok_or(NO_KIND)?,
        None => return Err(NO_KIND.to_string()),
    };
    let program = sign_in_program(agents, row, own, path)?;
    own_tab_parts(row, own, &program.program, os)?;
    ensure_consent(agents, &program, agent_consent)?;
    let launch = tab_launch(row, own, &program.program);
    sign_in_terminal_for_agent_with(host, ptys, tab_consent, &launch, &tab_method(row, own), cwd)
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

// The dialogs and the lookups block, so the commands run off the async threads.
async fn blocking<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppHandle) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || f(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn agents_account_rows(app: AppHandle) -> Vec<AgentAccountRow> {
    blocking(app, |app| {
        let agents = app.try_state::<AgentsState>().ok_or(STARTING)?;
        let path = login_path(false);
        let settings = agents
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let found = |row: &AgentRow| match resolve(&settings, row.id, &path, pathext()) {
            Resolved::Ready(launch) | Resolved::NeedsConsent(launch) => Some(launch.program),
            _ => None,
        };
        Ok(account_rows_with(this_os(), &found, &path))
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
pub async fn agents_own_sign_in(app: AppHandle, id: String) -> Result<TerminalOpened, String> {
    blocking(app, move |app| {
        let agents = app.try_state::<AgentsState>().ok_or(STARTING)?;
        let state = app.try_state::<AgentState>().ok_or(STARTING)?;
        let ptys = app.try_state::<AppState>().ok_or(STARTING)?;
        let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
        let cwd = data.join("own-sign-in");
        private_folder(&cwd)?;
        own_sign_in_with(
            state.host(),
            ptys.ptys(),
            &agents,
            &AgentNativeConsent::new(app.clone()),
            &NativeConsent(app.clone()),
            &id,
            &login_path(false),
            this_os(),
            &cwd,
        )?
        .ok_or_else(|| NOT_OPENED.to_string())
    })
    .await
}

/// Makes `dir` a real folder only the owner can open; a link or a file there is refused.
fn private_folder(dir: &Path) -> Result<(), String> {
    if let Some(parent) = dir.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700);
        builder
    };
    #[cfg(not(unix))]
    let builder = fs::DirBuilder::new();
    match builder.create(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(e.to_string()),
        _ => {}
    }
    let meta = fs::symlink_metadata(dir).map_err(|e| e.to_string())?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(FOLDER_REFUSED.to_string());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o777 != 0o700 {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
