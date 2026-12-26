//! The close and quit guards for unsaved editors.

use tauri::AppHandle;

use crate::NOT_AVAILABLE;

#[derive(Default)]
pub struct GuardState {}

#[tauri::command]
pub fn editor_dirty(app: AppHandle, count: u32) -> Result<(), String> {
    let _ = (app, count);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub fn editor_exit(app: AppHandle) -> Result<(), String> {
    let _ = app;
    Err(NOT_AVAILABLE.to_string())
}

pub fn on_exit_requested(app: &AppHandle, api: &tauri::ExitRequestApi) {
    let _ = (app, api);
}

pub fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    let _ = (window, event);
}

pub fn on_page_load(app: &AppHandle) {
    let _ = app;
}
