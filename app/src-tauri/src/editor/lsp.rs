use tauri::AppHandle;

use super::lsp_types::{
    ChangeAnswer, CompletionItem, CompletionList, Hover, LanguageInfo, LspDoc, Position, Target,
    TextChange,
};
use crate::NOT_AVAILABLE;

#[derive(Default)]
pub struct LspState {}

fn not_yet<T>() -> Result<T, String> {
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn lsp_languages(app: AppHandle) -> Result<Vec<LanguageInfo>, String> {
    let _ = app;
    not_yet()
}

#[tauri::command]
pub async fn lsp_folders(app: AppHandle) -> Result<Vec<String>, String> {
    let _ = app;
    not_yet()
}

#[tauri::command]
pub async fn lsp_set_folder(app: AppHandle, folder: String, on: bool) -> Result<(), String> {
    let _ = (app, folder, on);
    not_yet()
}

#[tauri::command]
pub async fn lsp_pick_program(app: AppHandle, group: String) -> Result<Option<String>, String> {
    let _ = (app, group);
    not_yet()
}

#[tauri::command]
pub async fn lsp_clear_program(app: AppHandle, group: String) -> Result<(), String> {
    let _ = (app, group);
    not_yet()
}

#[tauri::command]
pub async fn lsp_open(
    app: AppHandle,
    id: String,
    version: i32,
    text: String,
) -> Result<LspDoc, String> {
    let _ = (app, id, version, text);
    not_yet()
}

#[tauri::command]
pub async fn lsp_change(
    app: AppHandle,
    doc_id: String,
    version: i32,
    changes: Vec<TextChange>,
) -> Result<ChangeAnswer, String> {
    let _ = (app, doc_id, version, changes);
    not_yet()
}

#[tauri::command]
pub async fn lsp_save(app: AppHandle, doc_id: String) -> Result<(), String> {
    let _ = (app, doc_id);
    not_yet()
}

#[tauri::command]
pub fn lsp_close(app: AppHandle, doc_id: String) -> Result<(), String> {
    let _ = (app, doc_id);
    not_yet()
}

#[tauri::command]
pub async fn lsp_hover(
    app: AppHandle,
    doc_id: String,
    position: Position,
) -> Result<Option<Hover>, String> {
    let _ = (app, doc_id, position);
    not_yet()
}

#[tauri::command]
pub async fn lsp_definition(
    app: AppHandle,
    doc_id: String,
    position: Position,
) -> Result<Vec<Target>, String> {
    let _ = (app, doc_id, position);
    not_yet()
}

#[tauri::command]
pub async fn lsp_complete(
    app: AppHandle,
    doc_id: String,
    position: Position,
    trigger: Option<String>,
) -> Result<CompletionList, String> {
    let _ = (app, doc_id, position, trigger);
    not_yet()
}

#[tauri::command]
pub async fn lsp_resolve(
    app: AppHandle,
    doc_id: String,
    index: u32,
) -> Result<CompletionItem, String> {
    let _ = (app, doc_id, index);
    not_yet()
}

#[tauri::command]
pub async fn lsp_restart(app: AppHandle, doc_id: String) -> Result<LspDoc, String> {
    let _ = (app, doc_id);
    not_yet()
}

#[tauri::command]
pub async fn lsp_output(app: AppHandle, doc_id: String) -> Result<String, String> {
    let _ = (app, doc_id);
    not_yet()
}
