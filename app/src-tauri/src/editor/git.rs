use tauri::AppHandle;

use super::{DiffSide, StatusList};
use crate::NOT_AVAILABLE;
use crate::changes::FileDiff;

#[tauri::command]
pub async fn git_status(app: AppHandle, cwd: String) -> Result<StatusList, String> {
    let _ = (app, cwd);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn git_file_diff_side(
    app: AppHandle,
    cwd: String,
    path: String,
    side: DiffSide,
) -> Result<FileDiff, String> {
    let _ = (app, cwd, path, side);
    Err(NOT_AVAILABLE.to_string())
}
