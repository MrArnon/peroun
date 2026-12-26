use tauri::AppHandle;

use super::{EditorText, SaveOutcome, WriteEnds};
use crate::NOT_AVAILABLE;
use crate::changes::FileDiff;

#[tauri::command]
pub async fn editor_open(app: AppHandle, id: String) -> Result<EditorText, String> {
    let _ = (app, id);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn editor_save(
    app: AppHandle,
    id: String,
    text: String,
    base_hash: String,
    line_ends: WriteEnds,
) -> Result<SaveOutcome, String> {
    let _ = (app, id, text, base_hash, line_ends);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn editor_compare(
    app: AppHandle,
    id: String,
    text: String,
    line_ends: WriteEnds,
) -> Result<FileDiff, String> {
    let _ = (app, id, text, line_ends);
    Err(NOT_AVAILABLE.to_string())
}
