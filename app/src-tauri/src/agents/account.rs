//! The default agent's own account: its state, signing in and out, and the stored default
//! connection.

use serde::Serialize;

use super::signin::{SignedOut, TerminalOpened};
use crate::NOT_AVAILABLE;

/// The event a sign-in in progress sends to the page.
pub const ACCOUNT_SIGN_IN_EVENT: &str = "account-sign-in";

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

#[tauri::command]
pub fn account_auth_status(connection: String) -> Result<AccountStatus, String> {
    let _ = connection;
    Ok(AccountStatus {
        state: AccountState::NotChecked,
        kind: None,
        routed: None,
    })
}

#[tauri::command]
pub fn account_sign_in_choices(connection: String) -> Result<Vec<AccountChoice>, String> {
    let _ = connection;
    Ok(Vec::new())
}

#[tauri::command]
pub fn account_sign_in(connection: String, choice_id: String) -> Result<LoginStarted, String> {
    let _ = (connection, choice_id);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn account_sign_in_cancel(login_id: String) -> Result<(), String> {
    let _ = login_id;
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn account_sign_in_terminal(
    connection: String,
    choice_id: Option<String>,
) -> Result<TerminalOpened, String> {
    let _ = (connection, choice_id);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn account_sign_out(connection: String) -> Result<SignedOut, String> {
    let _ = connection;
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn profiles_default_get() -> Result<String, String> {
    Ok("inherit".to_string())
}

#[tauri::command]
pub fn profiles_default_set(id: String) -> Result<(), String> {
    let _ = id;
    Err(NOT_AVAILABLE.to_string())
}
