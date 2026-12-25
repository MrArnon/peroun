use tauri::AppHandle;

use super::{FileStamp, TextContent, ViewerFile};
use crate::NOT_AVAILABLE;

fn not_available<T>() -> Result<T, String> {
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn viewer_open(app: AppHandle, path: String) -> Result<ViewerFile, String> {
    let _ = (app, path);
    not_available()
}

#[tauri::command]
pub async fn viewer_pick(app: AppHandle) -> Result<Option<ViewerFile>, String> {
    let _ = app;
    not_available()
}

#[tauri::command]
pub async fn viewer_open_relative(
    app: AppHandle,
    id: String,
    rel: String,
) -> Result<ViewerFile, String> {
    let _ = (app, id, rel);
    not_available()
}

#[tauri::command]
pub async fn viewer_text(app: AppHandle, id: String) -> Result<TextContent, String> {
    let _ = (app, id);
    not_available()
}

#[tauri::command]
pub async fn viewer_bytes(app: AppHandle, id: String) -> Result<tauri::ipc::Response, String> {
    let _ = (app, id);
    not_available()
}

#[tauri::command]
pub async fn viewer_stat(app: AppHandle, id: String) -> Result<Option<FileStamp>, String> {
    let _ = (app, id);
    not_available()
}

#[tauri::command]
pub fn viewer_close(app: AppHandle, id: String) -> Result<(), String> {
    let _ = (app, id);
    not_available()
}

#[tauri::command]
pub fn viewer_open_default(app: AppHandle, id: String) -> Result<(), String> {
    let _ = (app, id);
    not_available()
}

#[tauri::command]
pub fn viewer_reveal(app: AppHandle, id: String) -> Result<(), String> {
    let _ = (app, id);
    not_available()
}
