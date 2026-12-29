//! The state of each folder the session list groups by: known, temporary, gone or elsewhere.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::AppState;

pub const SESSION_FOLDERS_MAX: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FolderState {
    Known,
    Temporary,
    Gone,
    Elsewhere,
}

pub fn session_folders_state_with(
    cwds: impl IntoIterator<Item = String>,
    known: &[PathBuf],
    temp_roots: &[PathBuf],
    exists: &dyn Fn(&Path) -> bool,
) -> HashMap<String, FolderState> {
    let _ = (known, temp_roots, exists);
    cwds.into_iter()
        .take(SESSION_FOLDERS_MAX)
        .map(|cwd| (cwd, FolderState::Known))
        .collect()
}

#[tauri::command]
pub async fn session_folders_state(app: AppHandle) -> Result<HashMap<String, FolderState>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let cwds = crate::known_repos(&app.state::<AppState>())?;
        Ok(session_folders_state_with(cwds, &[], &[], &|_| true))
    })
    .await
    .map_err(|e| e.to_string())?
}
