use simargl_index::{ListQuery, SearchHit, SessionRow, TranscriptItem};
use tauri::State;

use crate::commands;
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
