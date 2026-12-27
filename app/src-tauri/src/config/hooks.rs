//! Hook edits through the config write rule. Hook ids are `<settings item id>/<key>`, or
//! `<settings item id>/off-<key>` for a hook turned off.

use super::types::{ConfigDeps, ConfigTarget, HookInput, Preview};
use crate::NOT_AVAILABLE;

pub fn hook_edit_with(
    _deps: &ConfigDeps<'_>,
    _target: &ConfigTarget,
    _hook: &HookInput,
    _hook_id: Option<&str>,
) -> Result<Preview, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn hook_remove_with(_deps: &ConfigDeps<'_>, _hook_id: &str) -> Result<Preview, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn hook_set_on_with(
    _deps: &ConfigDeps<'_>,
    _hook_id: &str,
    _on: bool,
) -> Result<Preview, String> {
    Err(NOT_AVAILABLE.to_string())
}

/// The sample input for a test-run of the hook, as JSON.
pub fn hook_sample(_deps: &ConfigDeps<'_>, _hook_id: &str) -> Result<String, String> {
    Err(NOT_AVAILABLE.to_string())
}
