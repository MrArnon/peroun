//! Signing in and out of the other agents from Settings and the start card.

use serde::{Deserialize, Serialize};

use crate::NOT_AVAILABLE;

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

#[tauri::command]
pub fn agents_auth_status(id: String, check: Option<bool>) -> Result<AuthStatus, String> {
    let _ = (id, check);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn agents_sign_in(id: String, method_id: String) -> Result<(), String> {
    let _ = (id, method_id);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn agents_sign_in_terminal(
    id: String,
    method_id: String,
) -> Result<Option<TerminalOpened>, String> {
    let _ = (id, method_id);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn agents_sign_out(id: String) -> Result<SignedOut, String> {
    let _ = id;
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn agent_sign_in_terminal(
    key: String,
    method_id: String,
) -> Result<Option<TerminalOpened>, String> {
    let _ = (key, method_id);
    Err(NOT_AVAILABLE.to_string())
}
