//! What each window reports working, and their union for keep-awake and the quit guard.

use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::{Manager, Runtime, Window, WindowEvent};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRef {
    /// The agent's session id when known, else the live key.
    pub key: String,
    pub name: String,
    /// "chat" or "terminal".
    pub kind: String,
    /// "working", "waiting" or "continue".
    pub state: String,
    /// A continue's send time in ms.
    pub at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityReport {
    pub sessions: Vec<SessionRef>,
    pub keep_awake: bool,
    pub display_sleep: bool,
    pub quit_guard: bool,
}

type Listener = Arc<dyn Fn(&ActivityReport) + Send + Sync>;

struct Kept {
    reports: Vec<(String, Vec<SessionRef>)>,
    // The switches last sent by any window, kept after its report is reset.
    switches: (bool, bool, bool),
}

pub struct ActivityState {
    kept: Mutex<Kept>,
    listeners: Mutex<Vec<Listener>>,
}

impl Default for ActivityState {
    fn default() -> Self {
        ActivityState {
            kept: Mutex::new(Kept {
                reports: Vec::new(),
                switches: (true, true, true),
            }),
            listeners: Mutex::default(),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl ActivityState {
    pub fn set(&self, label: &str, report: ActivityReport) {
        {
            let mut kept = lock(&self.kept);
            kept.switches = (report.keep_awake, report.display_sleep, report.quit_guard);
            kept.reports.retain(|(l, _)| l != label);
            kept.reports.push((label.to_string(), report.sessions));
        }
        self.told();
    }

    pub fn reset(&self, label: &str) {
        let removed = {
            let mut kept = lock(&self.kept);
            let before = kept.reports.len();
            kept.reports.retain(|(l, _)| l != label);
            kept.reports.len() != before
        };
        if removed {
            self.told();
        }
    }

    pub fn union(&self) -> ActivityReport {
        let kept = lock(&self.kept);
        let (keep_awake, display_sleep, quit_guard) = kept.switches;
        ActivityReport {
            sessions: kept
                .reports
                .iter()
                .flat_map(|(_, s)| s.iter().cloned())
                .collect(),
            keep_awake,
            display_sleep,
            quit_guard,
        }
    }

    /// Called with the union after each change, outside the state's lock.
    pub fn listen(&self, listener: Box<dyn Fn(&ActivityReport) + Send + Sync>) {
        lock(&self.listeners).push(Arc::from(listener));
    }

    fn told(&self) {
        let listeners = lock(&self.listeners).clone();
        if listeners.is_empty() {
            return;
        }
        let union = self.union();
        for listener in &listeners {
            listener(&union);
        }
    }
}

#[tauri::command]
pub fn activity_report(
    webview: tauri::Webview,
    state: tauri::State<'_, ActivityState>,
    report: ActivityReport,
) {
    state.set(webview.label(), report);
}

pub fn on_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    if matches!(event, WindowEvent::Destroyed)
        && let Some(state) = window.app_handle().try_state::<ActivityState>()
    {
        state.reset(window.label());
    }
}
