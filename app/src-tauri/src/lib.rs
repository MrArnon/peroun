mod commands;
mod ipc;
mod state;

use tauri::{Emitter, Manager};

pub use commands::{
    get_transcript, index_status, list_sessions, search_sessions, session_children,
};
pub use simargl_index::{ListQuery, MatchField, SearchHit, SessionRow, SyncReport, TranscriptItem};
pub use state::{AppState, IndexStatus};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let projects = simargl_paths::projects_dir(&simargl_paths::Env::current());
            let state = AppState::new(&data_dir.join("index.db"), &projects)?;
            let handle = app.handle().clone();
            state.start_background(move |report| {
                let _ = handle.emit("index-updated", report);
            });
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::list_sessions,
            ipc::search_sessions,
            ipc::session_children,
            ipc::index_status,
            ipc::get_transcript
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
