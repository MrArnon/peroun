use tauri::AppHandle;

use crate::NOT_AVAILABLE;

#[tauri::command]
pub fn pty_open_shell(
    app: AppHandle,
    cwd: Option<String>,
    cols: u16,
    rows: u16,
) -> Result<String, String> {
    let _ = (app, cwd, cols, rows);
    Err(NOT_AVAILABLE.to_string())
}
