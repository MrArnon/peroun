//! Creating, renaming, moving and deleting files and folders from the tree.

use serde::{Deserialize, Serialize};

use crate::NOT_AVAILABLE;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FileOpOutcome {
    Done { from: Option<String>, to: String },
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NewKind {
    File,
    Folder,
}

#[tauri::command]
pub fn files_create(
    cwd: String,
    rel: String,
    name: String,
    kind: NewKind,
) -> Result<FileOpOutcome, String> {
    let _ = (cwd, rel, name, kind);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn files_rename(cwd: String, from: String, to: String) -> Result<FileOpOutcome, String> {
    let _ = (cwd, from, to);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn files_delete(cwd: String, rel: String) -> Result<FileOpOutcome, String> {
    let _ = (cwd, rel);
    Err(NOT_AVAILABLE.to_string())
}
