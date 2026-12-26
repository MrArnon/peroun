use std::path::{Path, PathBuf};

use tauri::AppHandle;

use super::AgentConsent;

/// The native dialogs that ask before an agent program runs or is added.
pub struct NativeConsent {
    _app: AppHandle,
}

impl NativeConsent {
    pub fn new(app: AppHandle) -> Self {
        NativeConsent { _app: app }
    }
}

impl AgentConsent for NativeConsent {
    fn ask_start(&self, _command: &str, _program: &Path, _launch: &Path) -> bool {
        false
    }

    fn ask_add(&self, _command_line: &str, _editing: bool, _secret_warning: bool) -> bool {
        false
    }

    fn pick_program(&self) -> Option<PathBuf> {
        None
    }
}
