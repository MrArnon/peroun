//! Taking one change of a file back, in the core, saved through the editor's rule.

use peroun_git::FileDiff;
use peroun_git::hunks::ChangeRef;
use serde::Serialize;
use tauri::AppHandle;

use super::NOT_AVAILABLE;
use crate::config::types::ConfigDeps;
use crate::editor::EditBase;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RevertOutcome {
    /// `before`: the text to undo with.
    Reverted {
        base: EditBase,
        before: String,
    },
    Moved,
    Changed,
    Refused {
        line: String,
    },
}

pub fn change_revert_with(
    _deps: &ConfigDeps<'_>,
    _id: &str,
    _cwd: &str,
    _change: &ChangeRef,
    _base_hash: &str,
    _diff: &dyn Fn(&str, &str) -> Result<FileDiff, String>,
) -> Result<RevertOutcome, String> {
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn viewer_change_revert(
    app: AppHandle,
    id: String,
    cwd: String,
    change: ChangeRef,
    base_hash: String,
) -> Result<RevertOutcome, String> {
    let _ = (app, id, cwd, change, base_hash);
    Err(NOT_AVAILABLE.to_string())
}
