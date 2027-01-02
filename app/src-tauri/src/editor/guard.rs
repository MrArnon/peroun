//! The close and quit guards for unsaved editors.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, Window, WindowEvent};

use super::lsp_types::QUIT_EVENT;
use crate::activity::{ActivityReport, ActivityState, SessionRef};

const MAIN: &str = "main";

#[derive(Default)]
pub struct GuardState {
    dirty: AtomicU32,
    confirmed: AtomicBool,
    user_quit: AtomicBool,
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

    /// Marks the next exit as one from Peroun's own quit paths.
    pub fn user_quit(&self) {
        self.user_quit.store(true, Ordering::SeqCst);
    }

    /// Whether a quit path asked for this exit; each quit is taken once.
    pub fn take_user_quit(&self) -> bool {
        self.user_quit.swap(false, Ordering::SeqCst)
    }

    /// Whether this exit waits for the window's answer.
    pub fn decide(&self, user_quit: bool, report: &ActivityReport) -> bool {
        !self.confirmed.load(Ordering::SeqCst)
            && (self.dirty.load(Ordering::SeqCst) > 0
                || (user_quit && report.quit_guard && !report.sessions.is_empty()))
    }

    pub fn reset(&self) {
        self.dirty.store(0, Ordering::SeqCst);
        self.confirmed.store(false, Ordering::SeqCst);
    }
}

#[derive(Clone, Serialize)]
struct QuitAsked<'a> {
    dirty: u32,
    sessions: &'a [SessionRef],
}

// Sessions ride along only when they are what may hold this quit.
fn held<R: Runtime>(app: &AppHandle<R>) -> bool {
    let Some(state) = app.try_state::<GuardState>() else {
        return false;
    };
    let report = app
        .try_state::<ActivityState>()
        .map_or_else(|| ActivityState::default().union(), |a| a.union());
    let user_quit = state.take_user_quit();
    if !state.decide(user_quit, &report) {
        return false;
    }
    let asked = user_quit && report.quit_guard;
    let payload = QuitAsked {
        dirty: state.dirty.load(Ordering::SeqCst),
        sessions: if asked { &report.sessions } else { &[] },
    };
    let _ = app.emit_to(MAIN, QUIT_EVENT, payload);
    true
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
    if held(app) {
        api.prevent_exit();
    }
}

pub fn on_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let app = window.app_handle();
    if window.label() != MAIN {
        return;
    }
    if let Some(state) = app.try_state::<GuardState>() {
        state.user_quit();
    }
    if held(app) {
        api.prevent_close();
    }
}

// A reloaded webview holds no editors; it reports its count again when it mounts.
pub fn on_page_load<R: Runtime>(app: &AppHandle<R>) {
    if let Some(state) = app.try_state::<GuardState>() {
        state.reset();
    }
}
