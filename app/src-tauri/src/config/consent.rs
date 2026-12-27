//! The native questions of the config write rule.

use std::sync::{OnceLock, mpsc};
use std::thread::ThreadId;
use std::time::Duration;

use peroun_cli::command::Scope;
use tauri::{AppHandle, Manager};

use super::confirm::confirm_text;
use super::types::{
    CodeChange, Consent, TEXT_CONFIRM_CODE_BUTTON, TEXT_CONFIRM_CODE_TITLE, TEXT_CONFIRM_RUN,
    TEXT_CONFIRM_RUN_BUTTON, TEXT_CONFIRM_RUN_TITLE, TEXT_CONFIRM_SECRET,
    TEXT_CONFIRM_SECRET_BUTTON, TEXT_CONFIRM_SECRET_TITLE,
};

const CANCEL: &str = "Cancel";

/// Asks in the system's own dialog: "Cancel" first and the default, the action second. Only the
/// action button's own label grants; nothing shown is logged or sent to the webview.
pub struct NativeConsent(pub AppHandle);

impl Consent for NativeConsent {
    fn confirm_code(&self, changes: &[CodeChange]) -> bool {
        ask(
            &self.0,
            TEXT_CONFIRM_CODE_TITLE,
            confirm_text(changes),
            TEXT_CONFIRM_CODE_BUTTON,
        )
    }

    fn confirm_secret(&self, names: &[String]) -> bool {
        let names: Vec<String> = names.iter().map(|n| shown(n)).collect();
        let body = format!("{TEXT_CONFIRM_SECRET}\n\n{}", names.join(", "));
        ask(
            &self.0,
            TEXT_CONFIRM_SECRET_TITLE,
            body,
            TEXT_CONFIRM_SECRET_BUTTON,
        )
    }

    fn confirm_run(&self, command: &str) -> bool {
        let lines: Vec<String> = command.split('\n').map(shown).collect();
        let body = format!("{TEXT_CONFIRM_RUN}\n\n{}", lines.join("\n"));
        ask(
            &self.0,
            TEXT_CONFIRM_RUN_TITLE,
            body,
            TEXT_CONFIRM_RUN_BUTTON,
        )
    }
}

// Hidden and control characters as their codes, so what is shown is what is meant.
fn shown(s: &str) -> String {
    s.chars()
        .map(|c| {
            let hidden = c.is_control()
                || peroun_cli::text::is_invisible_format(c)
                || ('\u{e0000}'..='\u{e007f}').contains(&c);
            match hidden {
                true => format!("<U+{:04X}>", u32::from(c)),
                false => c.to_string(),
            }
        })
        .collect()
}

// GTK's async path reports button responses, not labels, so the blocking call is used there; it
// hands the dialog to the thread running GTK and waits.
#[cfg(all(unix, not(target_os = "macos")))]
fn ask(app: &AppHandle, title: &str, body: String, ok: &str) -> bool {
    if !off_main_thread(app) {
        return false;
    }
    let mut dialog = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title(title)
        .set_description(body)
        .set_buttons(rfd::MessageButtons::OkCancelCustom(
            CANCEL.to_string(),
            ok.to_string(),
        ));
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    granted(Some(dialog.show()), ok)
}

#[cfg(not(all(unix, not(target_os = "macos"))))]
fn ask(app: &AppHandle, title: &str, body: String, ok: &str) -> bool {
    if !off_main_thread(app) {
        return false;
    }
    let (tx, rx) = mpsc::channel();
    let parent = app.get_webview_window("main");
    let (title, label) = (title.to_string(), ok.to_string());
    let queued = app.run_on_main_thread(move || {
        let mut dialog = rfd::AsyncMessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title(title)
            .set_description(body)
            .set_buttons(rfd::MessageButtons::OkCancelCustom(
                CANCEL.to_string(),
                label,
            ));
        if let Some(window) = &parent {
            dialog = dialog.set_parent(window);
        }
        let answer = dialog.show();
        std::thread::spawn(move || {
            let _ = tx.send(tauri::async_runtime::block_on(answer));
        });
    });
    queued.is_ok() && granted(rx.recv().ok(), ok)
}

fn granted(answer: Option<rfd::MessageDialogResult>, ok: &str) -> bool {
    matches!(answer, Some(rfd::MessageDialogResult::Custom(label)) if label == ok && label != CANCEL)
}

static MAIN_THREAD: OnceLock<ThreadId> = OnceLock::new();

/// Waiting for a dialog on the thread that must draw it would never end.
pub(crate) fn off_main_thread(app: &AppHandle) -> bool {
    let current = std::thread::current().id();
    if let Some(main) = MAIN_THREAD.get() {
        return *main != current;
    }
    let (tx, rx) = mpsc::channel();
    let asked = app.run_on_main_thread(move || {
        let _ = tx.send(std::thread::current().id());
    });
    match asked
        .ok()
        .and_then(|()| rx.recv_timeout(Duration::from_secs(5)).ok())
    {
        Some(main) => {
            let _ = MAIN_THREAD.set(main);
            main != current
        }
        None => false,
    }
}

/// The change the plugin switch makes when it turns plugin `id` on.
pub fn plugin_on_change(id: &str, scope: Option<Scope>) -> CodeChange {
    let place = match scope {
        Some(Scope::User) => "A plugin turned on at User level",
        Some(Scope::Project) => "A plugin turned on at Project level",
        Some(Scope::Local) => "A plugin turned on at Local level",
        None => "A plugin turned on where it is installed",
    };
    CodeChange {
        place: place.to_string(),
        text: format!(
            "\"enabledPlugins\": {{ {}: true }}",
            serde_json::Value::from(id)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rfd::MessageDialogResult as R;

    #[test]
    fn only_the_action_label_grants() {
        assert!(granted(Some(R::Custom("Save".into())), "Save"));
        for answer in [
            None,
            Some(R::Cancel),
            Some(R::Ok),
            Some(R::Custom(CANCEL.into())),
        ] {
            assert!(!granted(answer, "Save"));
        }
    }

    #[test]
    fn hidden_characters_show_as_codes() {
        assert_eq!(shown("a\u{200b}b\u{7}"), "a<U+200B>b<U+0007>");
    }
}
