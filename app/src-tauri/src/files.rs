use serde::Serialize;
use tauri::AppHandle;

use crate::NOT_AVAILABLE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileMatchKind {
    File,
    Folder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileMatch {
    pub path: String,
    pub kind: FileMatchKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileMatches {
    pub files: Vec<FileMatch>,
    pub truncated: bool,
    pub repo: bool,
}

#[derive(Debug, Default)]
pub struct FileListCache {}

#[tauri::command]
pub fn workspace_files(
    app: AppHandle,
    cwd: String,
    query: String,
    limit: u32,
) -> Result<FileMatches, String> {
    let _ = (app, cwd, query, limit);
    Err(NOT_AVAILABLE.to_string())
}
