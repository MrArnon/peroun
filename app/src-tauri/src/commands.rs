use simargl_index::{ListQuery, SearchHit, SessionRow};

use crate::state::{AppState, IndexStatus};

pub fn list_sessions(s: &AppState, q: ListQuery) -> Result<Vec<SessionRow>, String> {
    s.store().list(&q).map_err(|e| e.to_string())
}

pub fn search_sessions(s: &AppState, text: String, limit: u32) -> Result<Vec<SearchHit>, String> {
    s.store().search(&text, limit).map_err(|e| e.to_string())
}

pub fn session_children(s: &AppState, id: String) -> Result<Vec<SessionRow>, String> {
    s.store().children(&id).map_err(|e| e.to_string())
}

pub fn index_status(s: &AppState) -> IndexStatus {
    let mut status = s.status();
    match s.store().count_sessions() {
        Ok(n) => status.sessions = n,
        Err(e) => status.last_error = Some(format!("could not count sessions: {e}")),
    }
    status
}
