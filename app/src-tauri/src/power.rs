//! Keeps the computer awake while sessions work.

use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use serde::Serialize;

use crate::activity::ActivityReport;

pub const POWER_EVENT: &str = "power://state";

pub trait PowerBackend: Send + Sync {
    fn hold(&self, display: bool) -> Result<(), String>;
    fn release(&self);
    fn note(&self) -> Option<String>;
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerView {
    pub held: bool,
    pub working: u32,
    pub note: Option<String>,
}

type Now = Box<dyn Fn() -> Instant + Send + Sync>;
type Emit = Box<dyn Fn(&PowerView) + Send + Sync>;

pub struct PowerState {
    backend: Box<dyn PowerBackend>,
    #[expect(dead_code, reason = "the settle reads it")]
    now: Now,
    #[expect(dead_code, reason = "a changed view is emitted")]
    emit: Emit,
    view: Mutex<PowerView>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl PowerState {
    pub fn new(backend: Box<dyn PowerBackend>, now: Now, emit: Emit) -> PowerState {
        PowerState {
            backend,
            now,
            emit,
            view: Mutex::default(),
        }
    }

    pub fn chat_running(&self, _n: u32) {}

    pub fn activity(&self, _report: &ActivityReport) {}

    pub fn tick(&self) {}

    pub fn view(&self) -> PowerView {
        let mut view = lock(&self.view).clone();
        if !view.held {
            view.note = self.backend.note();
        }
        view
    }

    pub fn release_all(&self) {
        let mut view = lock(&self.view);
        if view.held {
            self.backend.release();
            view.held = false;
        }
    }
}

struct NoHold;

impl PowerBackend for NoHold {
    fn hold(&self, _display: bool) -> Result<(), String> {
        Ok(())
    }

    fn release(&self) {}

    fn note(&self) -> Option<String> {
        None
    }
}

pub fn system_backend() -> Box<dyn PowerBackend> {
    Box::new(NoHold)
}

#[doc(hidden)]
pub fn keep_awake_thread_alive() -> bool {
    false
}

#[tauri::command]
pub fn power_state(state: tauri::State<'_, PowerState>) -> PowerView {
    state.view()
}
