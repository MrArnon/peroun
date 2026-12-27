//! The native questions of the config write rule.

use peroun_cli::command::Scope;
use tauri::AppHandle;

use super::types::{CodeChange, Consent};

/// Asks in the system's own dialog.
pub struct NativeConsent(pub AppHandle);

impl Consent for NativeConsent {
    fn confirm_code(&self, _changes: &[CodeChange]) -> bool {
        false
    }

    fn confirm_secret(&self, _names: &[String]) -> bool {
        false
    }

    fn confirm_run(&self, _command: &str) -> bool {
        false
    }
}

/// The change Plan 3's plugin switch makes when it turns plugin `id` on.
pub fn plugin_on_change(_id: &str, _scope: Option<Scope>) -> CodeChange {
    CodeChange {
        place: String::new(),
        text: String::new(),
    }
}
