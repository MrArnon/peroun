use std::path::PathBuf;

use crate::NOT_AVAILABLE;

pub fn check_known(cwd: &str, known: &[PathBuf]) -> Result<PathBuf, String> {
    let _ = (cwd, known);
    Err(NOT_AVAILABLE.to_string())
}

pub fn known_folders(app: &tauri::AppHandle) -> Vec<PathBuf> {
    let _ = app;
    Vec::new()
}
