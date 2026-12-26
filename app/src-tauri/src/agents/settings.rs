//! Settings → Agents: the agents found, the programs chosen and the custom agents.

use peroun_agents::resolve::{AgentInfo, Launch};
use tauri::{AppHandle, Runtime};

use super::types::AgentList;
use super::{AgentConsent, AgentsState};
use crate::NOT_AVAILABLE;

/// Asks before `launch`'s program runs for the first time, and records the answer.
pub fn ensure_consent(
    _state: &AgentsState,
    _launch: &Launch,
    _consent: &dyn AgentConsent,
) -> Result<(), String> {
    Err(NOT_AVAILABLE.to_string())
}

fn not_available<T>() -> Result<T, String> {
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn agents_list<R: Runtime>(_app: AppHandle<R>) -> Result<AgentList, String> {
    not_available()
}

#[tauri::command]
pub async fn agents_pick_program<R: Runtime>(
    _app: AppHandle<R>,
    _id: String,
) -> Result<Option<String>, String> {
    not_available()
}

#[tauri::command]
pub async fn agents_clear_program<R: Runtime>(
    _app: AppHandle<R>,
    _id: String,
) -> Result<(), String> {
    not_available()
}

#[tauri::command]
pub async fn agents_add_custom<R: Runtime>(
    _app: AppHandle<R>,
    _name: String,
    _args: Vec<String>,
) -> Result<Option<AgentInfo>, String> {
    not_available()
}

#[tauri::command]
pub async fn agents_update_custom<R: Runtime>(
    _app: AppHandle<R>,
    _id: String,
    _name: String,
    _args: Vec<String>,
) -> Result<Option<AgentInfo>, String> {
    not_available()
}

#[tauri::command]
pub async fn agents_remove_custom<R: Runtime>(
    _app: AppHandle<R>,
    _id: String,
) -> Result<(), String> {
    not_available()
}

#[tauri::command]
pub async fn agents_forget<R: Runtime>(_app: AppHandle<R>, _id: String) -> Result<(), String> {
    not_available()
}
