use simargl_index::{ListQuery, SearchHit, SessionRow, TranscriptItem};
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::commands;
use crate::pty::PtyEvent;
use crate::state::{AppState, IndexStatus};

#[tauri::command]
pub async fn list_sessions(
    state: State<'_, AppState>,
    q: ListQuery,
) -> Result<Vec<SessionRow>, String> {
    commands::list_sessions(&state, q)
}

#[tauri::command]
pub async fn search_sessions(
    state: State<'_, AppState>,
    text: String,
    limit: u32,
) -> Result<Vec<SearchHit>, String> {
    commands::search_sessions(&state, text, limit)
}

#[tauri::command]
pub async fn session_children(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<SessionRow>, String> {
    commands::session_children(&state, id)
}

#[tauri::command]
pub async fn index_status(state: State<'_, AppState>) -> Result<IndexStatus, String> {
    Ok(commands::index_status(&state))
}

#[tauri::command]
pub async fn get_transcript(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<TranscriptItem>, String> {
    commands::get_transcript(&state, id)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DataPayload {
    id: String,
    data_base64: String,
}

#[derive(Clone, Serialize)]
struct ExitPayload {
    id: String,
    code: Option<i32>,
}

#[tauri::command]
pub async fn pty_open_resume(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    cols: u16,
    rows: u16,
) -> Result<String, String> {
    let emit = Arc::new(move |event: PtyEvent| {
        let _ = match event {
            PtyEvent::Data { id, data_base64 } => {
                app.emit("pty-data", DataPayload { id, data_base64 })
            }
            PtyEvent::Exit { id, code } => app.emit("pty-exit", ExitPayload { id, code }),
        };
    });
    commands::pty_open_resume(&state, session_id, cols, rows, emit)
}

#[tauri::command]
pub async fn pty_write(
    state: State<'_, AppState>,
    id: String,
    data_base64: String,
) -> Result<(), String> {
    commands::pty_write(&state, &id, &data_base64)
}

#[tauri::command]
pub async fn pty_resize(
    state: State<'_, AppState>,
    id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    commands::pty_resize(&state, &id, cols, rows)
}

#[tauri::command]
pub async fn pty_close(state: State<'_, AppState>, id: String) -> Result<(), String> {
    commands::pty_close(&state, &id);
    Ok(())
}

#[tauri::command]
pub async fn session_parent(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<String>, String> {
    commands::session_parent(&state, id)
}
