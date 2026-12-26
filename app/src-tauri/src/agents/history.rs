//! Other agents' sessions as their own lists give them, kept in the session index.

use std::path::Path;

use serde_json::Value;
use tauri::{AppHandle, Runtime};

use super::types::HistoryReport;
use crate::NOT_AVAILABLE;

#[tauri::command]
pub async fn agents_refresh_history<R: Runtime>(
    _app: AppHandle<R>,
    _id: String,
) -> Result<HistoryReport, String> {
    Err(NOT_AVAILABLE.to_string())
}

/// Removes the agent's listed sessions from the index at `index`.
pub fn forget_in(_index: &Path, _agent_id: &str) -> Result<(), String> {
    Ok(())
}

/// Runs for every agent event the host emits; `key` is the session's.
pub fn after_event<R: Runtime>(_app: &AppHandle<R>, _key: &str, _event: &Value) {}
