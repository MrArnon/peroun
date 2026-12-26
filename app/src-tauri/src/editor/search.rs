use tauri::AppHandle;

use super::{SearchQuery, SearchResults};
use crate::NOT_AVAILABLE;

#[derive(Default)]
pub struct SearchRuns {}

#[tauri::command]
pub async fn files_search(
    app: AppHandle,
    cwd: String,
    query: SearchQuery,
) -> Result<SearchResults, String> {
    let _ = (app, cwd, query);
    Err(NOT_AVAILABLE.to_string())
}
