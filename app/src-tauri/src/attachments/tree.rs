use std::path::PathBuf;

use tauri::AppHandle;

use super::Attachment;
use crate::NOT_AVAILABLE;

pub const TREE_ATTACH_MAX: usize = 20;

pub fn admit_tree_paths(_paths: &[String], _known: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn attachment_add_tree_paths(
    app: AppHandle,
    key: String,
    paths: Vec<String>,
) -> Result<Vec<Attachment>, String> {
    super::open_session(&app, &key)?;
    let admitted = admit_tree_paths(&paths, &crate::known_folders(&app))?;
    super::add_blocking(app, key, admitted).await
}
