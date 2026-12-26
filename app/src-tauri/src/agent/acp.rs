//! Commands for sessions of other agents, which speak the Agent Client Protocol.

use std::time::Duration;

use serde_json::Value;
use tauri::{AppHandle, Runtime};

use crate::NOT_AVAILABLE;

/// The most an agent session's history keeps, in bytes of its events' JSON.
pub const MAX_ACP_HISTORY_BYTES: usize = 67_108_864;
/// A mode id, or the value of the option that carries the modes.
pub const MAX_MODE_OR_VALUE_CHARS: usize = 200;
pub const MAX_AUTH_METHOD_ID_CHARS: usize = 64;
pub const MAX_CONFIG_ID_CHARS: usize = 200;
/// How far a running process's start time may be from the one reported for it to be the same.
pub const PID_START_TOLERANCE: Duration = Duration::from_secs(2);

#[tauri::command]
pub async fn agents_describe<R: Runtime>(_app: AppHandle<R>, _id: String) -> Result<Value, String> {
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn agent_set_agent_mode<R: Runtime>(
    _app: AppHandle<R>,
    _key: String,
    _mode_id: String,
) -> Result<(), String> {
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn agent_set_config<R: Runtime>(
    _app: AppHandle<R>,
    _key: String,
    _config_id: String,
    _value: Value,
) -> Result<(), String> {
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn agent_authenticate<R: Runtime>(
    _app: AppHandle<R>,
    _key: String,
    _method_id: String,
) -> Result<(), String> {
    Err(NOT_AVAILABLE.to_string())
}
