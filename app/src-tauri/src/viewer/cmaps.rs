//! The PDF character maps, read from the app's own assets by name.

use tauri::AppHandle;

use super::NOT_AVAILABLE;

pub fn cmap_with(
    _read_asset: &dyn Fn(&str) -> Option<Vec<u8>>,
    _name: &str,
) -> Result<Vec<u8>, String> {
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn viewer_pdf_cmap(app: AppHandle, name: String) -> Result<tauri::ipc::Response, String> {
    let read = |path: &str| app.asset_resolver().get(path.to_string()).map(|a| a.bytes);
    cmap_with(&read, &name).map(tauri::ipc::Response::new)
}
