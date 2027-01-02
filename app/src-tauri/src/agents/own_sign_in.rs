//! The agent's own sign-in: a terminal tab that runs the agent's documented sign-in command in
//! the owner's own setup, and the one list of the rows and their kinds.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use peroun_agents::own::OwnSignIn;
use peroun_agents::table::AgentRow;
use peroun_paths::Os;
use serde::Serialize;
use tauri::AppHandle;

use super::signin::{PtySpecParts, TerminalOpened};
use super::{AgentConsent, AgentsState};
use crate::editor::consent::EditConsent;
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

/// Every row of the table, in its order, with its kind on `os`.
pub fn account_rows_with(
    _os: Os,
    _found: &dyn Fn(&AgentRow) -> Option<PathBuf>,
    _path: &OsStr,
) -> Vec<AgentAccountRow> {
    Vec::new()
}

pub fn own_tab_parts(
    _row: &AgentRow,
    _own: &OwnSignIn,
    _program: &Path,
    _os: Os,
) -> Result<PtySpecParts, String> {
    Err(crate::NOT_AVAILABLE.to_string())
}

/// Opens the own sign-in tab of row `id`, its program resolved on `path`.
#[allow(clippy::too_many_arguments)]
pub fn own_sign_in_with(
    _host: &AgentHost,
    _ptys: &PtyHub,
    _agents: &AgentsState,
    _agent_consent: &dyn AgentConsent,
    _tab_consent: &dyn EditConsent,
    _id: &str,
    _path: &OsStr,
    _os: Os,
    _cwd: &Path,
) -> Result<Option<TerminalOpened>, String> {
    Err(crate::NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn agents_account_rows(app: AppHandle) -> Vec<AgentAccountRow> {
    let _ = app;
    Vec::new()
}

#[tauri::command]
pub async fn agents_own_sign_in(app: AppHandle, id: String) -> Result<TerminalOpened, String> {
    let _ = (app, id);
    Err(crate::NOT_AVAILABLE.to_string())
}
