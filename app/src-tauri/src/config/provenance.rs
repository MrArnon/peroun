//! Which source the agent's own merge took each setting from, asked of the sidecar.

use std::path::Path;

use tauri::{AppHandle, Manager};

use super::types::ConfigProvenance;
use crate::NOT_AVAILABLE;
use crate::agent::{AgentHost, AgentState};

pub fn resolve_with(_host: &AgentHost, _cwd: &Path) -> Result<ConfigProvenance, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn resolve(app: &AppHandle, cwd: &Path) -> Result<ConfigProvenance, String> {
    let agents = app.try_state::<AgentState>().ok_or(NOT_AVAILABLE)?;
    resolve_with(agents.host(), cwd)
}
