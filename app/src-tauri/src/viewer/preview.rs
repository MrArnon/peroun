//! The system's preview of a file the viewers cannot show: a still image on Windows, the
//! desktop's previewer on Linux.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Output;

use tauri::{AppHandle, Manager};

use super::NOT_AVAILABLE;
use super::access::ViewerState;
use super::isolated::ReaderPool;

pub fn system_preview_with(
    _state: &ViewerState,
    _pool: &ReaderPool,
    _id: &str,
) -> Result<Vec<u8>, String> {
    Err(NOT_AVAILABLE.to_string())
}

/// The `gdbus` program when the desktop's previewer answers on the session bus.
pub fn linux_previewer(
    _login_path: &OsStr,
    _run: &dyn Fn(&Path, &[&str]) -> Option<Output>,
) -> Option<PathBuf> {
    None
}

/// The program and arguments that show `path` in the previewer.
pub fn linux_command(_gdbus: &Path, _path: &Path) -> Option<(PathBuf, Vec<OsString>)> {
    None
}

#[tauri::command]
pub async fn viewer_system_preview(
    app: AppHandle,
    id: String,
) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let viewer = app.try_state::<ViewerState>().ok_or(NOT_AVAILABLE)?;
        let pool = app.try_state::<ReaderPool>().ok_or(NOT_AVAILABLE)?;
        system_preview_with(&viewer, &pool, &id).map(tauri::ipc::Response::new)
    })
    .await
    .map_err(|_| NOT_AVAILABLE.to_string())?
}
