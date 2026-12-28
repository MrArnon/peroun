//! The PDF character maps, read from the app's own assets by name.

use tauri::AppHandle;

pub use super::cmap_names::CMAP_NAMES;

const UNKNOWN: &str = "Unknown character map";
const UNREADABLE: &str = "The character map could not be read";

fn valid_form(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b))
}

pub fn cmap_with(
    read_asset: &dyn Fn(&str) -> Option<Vec<u8>>,
    name: &str,
) -> Result<Vec<u8>, String> {
    if !valid_form(name) || !CMAP_NAMES.contains(&name) {
        return Err(UNKNOWN.to_string());
    }
    // The asset resolver answers the index page for a missing file.
    match read_asset(&format!("assets/pdf-cmaps/{name}.bcmap")) {
        Some(bytes) if bytes.first().is_some_and(|&b| b != b'<') => Ok(bytes),
        _ => Err(UNREADABLE.to_string()),
    }
}

#[tauri::command]
pub async fn viewer_pdf_cmap(app: AppHandle, name: String) -> Result<tauri::ipc::Response, String> {
    let read = |path: &str| app.asset_resolver().get(path.to_string()).map(|a| a.bytes);
    cmap_with(&read, &name).map(tauri::ipc::Response::new)
}
