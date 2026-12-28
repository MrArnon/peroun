//! A hook's sample input taken from a session's history.

use serde_json::Value;

use super::types::{ConfigDeps, SampleSession, SessionSample};
use crate::NOT_AVAILABLE;

pub fn sample_sessions_with(
    _deps: &ConfigDeps<'_>,
    _hook_id: &str,
) -> Result<Vec<SampleSession>, String> {
    Ok(Vec::new())
}

pub fn session_sample_with(
    _deps: &ConfigDeps<'_>,
    _history: &dyn Fn(&str) -> Result<Vec<Value>, String>,
    _hook_id: &str,
    _session_key: &str,
) -> Result<SessionSample, String> {
    Err(NOT_AVAILABLE.to_string())
}
