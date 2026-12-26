use tauri::AppHandle;

use super::FolderList;
use crate::NOT_AVAILABLE;

#[tauri::command]
pub async fn files_list(app: AppHandle, cwd: String, rel: String) -> Result<FolderList, String> {
    let _ = (app, cwd, rel);
    Err(NOT_AVAILABLE.to_string())
}
