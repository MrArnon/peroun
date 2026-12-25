use tauri::AppHandle;

use crate::NOT_AVAILABLE;

/// The system's quick preview, while one is open.
#[derive(Default)]
pub struct QuickLookState {}

#[tauri::command]
pub fn viewer_quick_look(app: AppHandle, id: String) -> Result<(), String> {
    let _ = (app, id);
    Err(NOT_AVAILABLE.to_string())
}
