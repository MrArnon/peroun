mod commands;
mod ipc;
mod pty;
mod state;

use tauri::{Emitter, Manager, WebviewWindowBuilder};

pub use commands::{
    get_transcript, index_status, list_sessions, search_sessions, session_children,
};
pub use peroun_index::SessionMeta;
pub use peroun_index::{ListQuery, MatchField, SearchHit, SessionRow, SyncReport, TranscriptItem};
pub use peroun_pty::PtySpec;
pub use pty::{Emit, PtyEvent, PtyHub, PtyInfo, ResumeError, resume_spec};
pub use state::{AppState, IndexStatus};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let data_dir = app.path().app_data_dir().map_err(|e| e.to_string());
            let state = AppState::open(data_dir, &peroun_paths::Env::current());
            let handle = app.handle().clone();
            state.start_background(move |report| {
                let _ = handle.emit("index-updated", report);
            });
            app.manage(state);
            // The window is created only now so the UI's first requests find the state.
            for config in app.config().app.windows.clone() {
                WebviewWindowBuilder::from_config(app.handle(), &config)?.build()?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::list_sessions,
            ipc::search_sessions,
            ipc::session_children,
            ipc::index_status,
            ipc::get_transcript,
            ipc::pty_open_resume,
            ipc::pty_write,
            ipc::pty_resize,
            ipc::pty_list,
            ipc::pty_close,
            ipc::session_parent
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event
                && let Some(state) = app.try_state::<AppState>()
            {
                state.close_terminals();
            }
        });
}
