use tauri::AppHandle;

use crate::NOT_AVAILABLE;
use crate::changes::FileDiff;

#[tauri::command]
pub async fn git_file_diff_full(
    app: AppHandle,
    cwd: String,
    path: String,
) -> Result<FileDiff, String> {
    let _ = (app, cwd, path);
    Err(NOT_AVAILABLE.to_string())
}
