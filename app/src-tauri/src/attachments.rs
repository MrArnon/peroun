use serde::Serialize;
use tauri::AppHandle;

use crate::NOT_AVAILABLE;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub kind: AttachmentKind,
    pub name: String,
    pub path: Option<String>,
    pub media_type: Option<String>,
    pub bytes: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub preview_data_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AttachmentKind {
    Image,
    File,
    Folder,
}

#[derive(Debug, Default)]
pub struct AttachmentState {}

#[tauri::command]
pub fn attachment_add_image(
    app: AppHandle,
    key: String,
    media_type: String,
    data_base64: String,
    name: String,
) -> Result<Attachment, String> {
    let _ = (app, key, media_type, data_base64, name);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn attachment_add_paths(
    app: AppHandle,
    key: String,
    paths: Vec<String>,
) -> Result<Vec<Attachment>, String> {
    let _ = (app, key, paths);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn attachment_pick(app: AppHandle, key: String) -> Result<Vec<Attachment>, String> {
    let _ = (app, key);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn attachment_remove(app: AppHandle, key: String, id: String) -> Result<(), String> {
    let _ = (app, key, id);
    Err(NOT_AVAILABLE.to_string())
}

pub fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    let _ = (window, event);
}
