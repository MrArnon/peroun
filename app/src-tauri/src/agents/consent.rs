//! The texts of the native dialogs that ask before an agent program runs or is added, and the
//! dialogs themselves.

use std::path::{Path, PathBuf};
use std::sync::{OnceLock, mpsc};
use std::thread::ThreadId;
use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime, Wry};

use super::AgentConsent;

pub const SECRET_WARNING: &str = "An argument looks like a secret. It will be kept in clear in \
    Peroun's agent settings and passed on the agent's command line; the agent's own \
    configuration is a safer place for it.";

const CANCEL: &str = "Cancel";

/// The program's path and the arguments, each word exactly as it runs.
pub fn command_line(program: &Path, args: &[String]) -> String {
    peroun_agents::custom::command_line(program, args)
}

/// `(title, body, confirm)`; `program` is the canonical path consent records.
pub fn start_text(command: &str, program: &Path, launch: &Path) -> (String, String, String) {
    let mut body = format!(
        "Start {command} as an agent? It runs as you, with your environment, can read and \
         change files in the folders it works in, and talks to its own service.\n\n\
         Program: {}",
        program.display()
    );
    if launch != program {
        body.push_str(&format!("\nStarted as: {}", launch.display()));
    }
    ("Start agent?".to_string(), body, "Start".to_string())
}

pub fn add_text(command_line: &str, editing: bool, secret: bool) -> (String, String, String) {
    let (title, question, ok) = if editing {
        ("Save agent?", "Save this agent?", "Save")
    } else {
        ("Add agent?", "Add this agent?", "Add")
    };
    let mut body = format!("{question} Peroun will start this program:\n{command_line}");
    if secret {
        body.push_str("\n\n");
        body.push_str(SECRET_WARNING);
    }
    (title.to_string(), body, ok.to_string())
}

/// The native dialogs that ask before an agent program runs or is added. "Cancel" is the first
/// button, so it is the default; only the confirming button's own label grants.
pub struct NativeConsent<R: Runtime = Wry> {
    app: AppHandle<R>,
}

impl<R: Runtime> NativeConsent<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        NativeConsent { app }
    }

    // As the extensions' consent: GTK's async path cannot tell the confirming button from
    // Escape, so the blocking call is used there, never on the thread running GTK.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn ask(&self, (title, body, ok): (String, String, String)) -> bool {
        if !off_main_thread(&self.app) {
            return false;
        }
        let mut shown = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title(title)
            .set_description(body)
            .set_buttons(rfd::MessageButtons::OkCancelCustom(
                CANCEL.to_string(),
                ok.clone(),
            ));
        if let Some(window) = self.app.get_webview_window("main") {
            shown = shown.set_parent(&window);
        }
        granted(Some(shown.show()), &ok)
    }

    #[cfg(not(all(unix, not(target_os = "macos"))))]
    fn ask(&self, (title, body, ok): (String, String, String)) -> bool {
        if !off_main_thread(&self.app) {
            return false;
        }
        let (tx, rx) = mpsc::channel();
        let parent = self.app.get_webview_window("main");
        let label = ok.clone();
        let queued = self.app.run_on_main_thread(move || {
            let mut shown = rfd::AsyncMessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title(title)
                .set_description(body)
                .set_buttons(rfd::MessageButtons::OkCancelCustom(
                    CANCEL.to_string(),
                    label,
                ));
            if let Some(window) = &parent {
                shown = shown.set_parent(window);
            }
            let answer = shown.show();
            std::thread::spawn(move || {
                let _ = tx.send(tauri::async_runtime::block_on(answer));
            });
        });
        queued.is_ok() && granted(rx.recv().ok(), &ok)
    }
}

fn granted(answer: Option<rfd::MessageDialogResult>, ok: &str) -> bool {
    matches!(answer, Some(rfd::MessageDialogResult::Custom(label)) if label == ok && label != CANCEL)
}

static MAIN_THREAD: OnceLock<ThreadId> = OnceLock::new();

/// Waiting for a dialog on the thread that must draw it would never end. The main thread is
/// learnt by asking it once; a thread that cannot get an answer is taken to be it.
fn off_main_thread<R: Runtime>(app: &AppHandle<R>) -> bool {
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
        Some(main) => *MAIN_THREAD.get_or_init(|| main) != current,
        None => false,
    }
}

impl<R: Runtime> AgentConsent for NativeConsent<R> {
    fn ask_start(&self, command: &str, program: &Path, launch: &Path) -> bool {
        self.ask(start_text(command, program, launch))
    }

    fn ask_add(&self, command_line: &str, editing: bool, secret_warning: bool) -> bool {
        self.ask(add_text(command_line, editing, secret_warning))
    }

    /// The system's file dialog, opened by the core so the webview never names the program.
    fn pick_program(&self) -> Option<PathBuf> {
        use tauri_plugin_dialog::DialogExt;
        if !off_main_thread(&self.app) {
            return None;
        }
        let mut dialog = self
            .app
            .dialog()
            .file()
            .set_title("Choose an agent program");
        if let Some(window) = self.app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        dialog.blocking_pick_file()?.into_path().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rfd::MessageDialogResult as R;

    #[test]
    fn only_the_confirming_label_grants() {
        assert!(granted(Some(R::Custom("Start".into())), "Start"));
        for answer in [
            None,
            Some(R::Cancel),
            Some(R::Ok),
            Some(R::Yes),
            Some(R::No),
            Some(R::Custom(CANCEL.into())),
            Some(R::Custom("Add".into())),
        ] {
            assert!(!granted(answer.clone(), "Start"), "{answer:?}");
        }
        assert!(!granted(Some(R::Custom(CANCEL.into())), CANCEL));
    }
}
