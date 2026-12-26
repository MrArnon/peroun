//! The close and quit guards for unsaved editors.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use tauri::{AppHandle, Emitter, Manager, Runtime, Window, WindowEvent};

use super::lsp_types::QUIT_EVENT;

const MAIN: &str = "main";

#[derive(Default)]
pub struct GuardState {
    dirty: AtomicU32,
    confirmed: AtomicBool,
}

impl GuardState {
    pub fn set_dirty(&self, count: u32) {
        self.dirty.store(count, Ordering::SeqCst);
    }

    pub fn confirm(&self) {
        self.confirmed.store(true, Ordering::SeqCst);
    }

    /// True when a quit or a close must wait for the webview: unsaved editors, no confirmation.
    pub fn should_hold(&self) -> bool {
        self.dirty.load(Ordering::SeqCst) > 0 && !self.confirmed.load(Ordering::SeqCst)
    }

    pub fn reset(&self) {
        self.dirty.store(0, Ordering::SeqCst);
        self.confirmed.store(false, Ordering::SeqCst);
    }
}

fn holds<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.try_state::<GuardState>()
        .is_some_and(|state| state.should_hold())
}

fn ask<R: Runtime>(app: &AppHandle<R>) {
    let _ = app.emit_to(MAIN, QUIT_EVENT, ());
}

#[tauri::command]
pub fn editor_dirty(app: AppHandle, count: u32) -> Result<(), String> {
    app.state::<GuardState>().set_dirty(count);
    Ok(())
}

#[tauri::command]
pub fn editor_exit(app: AppHandle) -> Result<(), String> {
    app.state::<GuardState>().confirm();
    app.exit(0);
    Ok(())
}

pub fn on_exit_requested<R: Runtime>(app: &AppHandle<R>, api: &tauri::ExitRequestApi) {
    if holds(app) {
        api.prevent_exit();
        ask(app);
    }
}

pub fn on_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let app = window.app_handle();
    if window.label() == MAIN && holds(app) {
        api.prevent_close();
        ask(app);
    }
}

// A reloaded webview holds no editors; it reports its count again when it mounts.
pub fn on_page_load<R: Runtime>(app: &AppHandle<R>) {
    if let Some(state) = app.try_state::<GuardState>() {
        state.reset();
    }
}
