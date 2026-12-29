//! The hook entries that let agents in terminals raise a notice, and the second switch.

use serde::Serialize;

use super::types::Preview;
use crate::NOT_AVAILABLE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotifyHooksState {
    pub on: bool,
    pub others: bool,
}

#[tauri::command]
pub fn notify_hooks_preview(on: bool) -> Result<Preview, String> {
    let _ = on;
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn notify_hooks_apply(preview_id: String) -> Result<(), String> {
    let _ = preview_id;
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn notify_hooks_state() -> Result<NotifyHooksState, String> {
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn notify_others_set(on: bool) -> Result<(), String> {
    let _ = on;
    Err(NOT_AVAILABLE.to_string())
}
