use peroun_cli::command::Scope;
use peroun_cli::mcp::MASK;
use peroun_cli::text::clean_line;

use crate::config::confirm::confirm_text;
use crate::config::consent::plugin_on_change;
use crate::config::types::TEXT_CONFIRM_CODE_TITLE;

const HEALTH_SECRET: &str = "\nAn argument looks like a secret. It will be kept in clear in \
                             Peroun's settings and passed on the health command's command line.";

const PART_LIMIT: usize = 2000;
pub(crate) const CANCEL: &str = "Cancel";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsentRequest {
    InstallPlugin {
        id: String,
        scope: Scope,
    },
    AddProgramServer {
        name: String,
        command: String,
        args: Vec<String>,
    },
    HealthCommand {
        server: String,
        program: String,
        args: Vec<String>,
    },
    RemoveMarketplace {
        name: String,
        plugins: Vec<String>,
    },
    StoreInClear {
        name: String,
    },
    RewindFiles {
        files: Vec<String>,
        /// Every file that changes, at least `files.len()`.
        total: usize,
        insertions: u64,
        deletions: u64,
    },
    /// Turning a plugin on: the code confirmation of the config write rule.
    TurnOnPlugin {
        id: String,
        scope: Option<Scope>,
    },
}

pub(crate) fn scope_phrase(scope: Scope) -> &'static str {
    match scope {
        Scope::User => "you, everywhere",
        Scope::Project => "everyone in this folder",
        Scope::Local => "you, in this folder",
    }
}

fn part(text: &str) -> String {
    clean_line(text, PART_LIMIT)
}

/// An empty word, or one holding spaces, is quoted so every argument that runs is seen.
fn shown_word(word: &str) -> String {
    let shown = part(word);
    if shown.is_empty() || word.contains(char::is_whitespace) {
        format!("\"{shown}\"")
    } else {
        shown
    }
}

fn program_line(program: &str, args: &[String]) -> String {
    std::iter::once(program)
        .chain(args.iter().map(String::as_str))
        .map(shown_word)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The title, body and confirming button label of a consent dialog.
pub fn consent_text(request: &ConsentRequest) -> (String, String, String) {
    let (title, body, ok) = match request {
        ConsentRequest::InstallPlugin { id, scope } => (
            "Install plugin?",
            format!(
                "Install {} for {}? Plugins can run commands and programs on this computer.",
                part(id),
                scope_phrase(*scope)
            ),
            "Install",
        ),
        ConsentRequest::AddProgramServer {
            name,
            command,
            args,
        } => (
            "Add MCP server?",
            format!(
                "Add {}? Sessions will start this program:\n{}",
                part(name),
                program_line(command, args)
            ),
            "Add server",
        ),
        ConsentRequest::HealthCommand {
            server,
            program,
            args,
        } => {
            let mut body = format!(
                "Peroun will run this program to check {}:\n{}",
                part(server),
                program_line(program, args)
            );
            if args.iter().any(|a| a.contains(MASK)) {
                body.push_str(HEALTH_SECRET);
            }
            ("Use this health command?", body, "Use command")
        }
        ConsentRequest::StoreInClear { .. } => (
            "Store this value in clear?",
            "This looks like a secret. It will be stored in clear in the agent's configuration \
             and passed on the server's command line each time it starts."
                .to_string(),
            "Add anyway",
        ),
        ConsentRequest::RewindFiles {
            files,
            total,
            insertions,
            deletions,
        } => (
            "Rewind files?",
            crate::agent::rewind::rewind_body(files, *total, *insertions, *deletions),
            "Rewind",
        ),
        ConsentRequest::TurnOnPlugin { id, scope } => {
            return (
                TEXT_CONFIRM_CODE_TITLE.to_string(),
                confirm_text(&[plugin_on_change(id, *scope)]),
                "Turn on".to_string(),
            );
        }
        ConsentRequest::RemoveMarketplace { name, plugins } => {
            let list = if plugins.is_empty() {
                "No installed plugin comes from it.".to_string()
            } else {
                plugins
                    .iter()
                    .map(|p| part(p))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            (
                "Remove marketplace?",
                format!(
                    "Remove {}? The agent will also uninstall these plugins and delete their \
                     saved data:\n{list}",
                    part(name)
                ),
                "Remove",
            )
        }
    };
    (title.to_string(), body, ok.to_string())
}

/// [`consent_text`], followed by the names of the values Peroun saves in the keychain.
pub fn consent_text_saving(request: &ConsentRequest, saved: &[String]) -> (String, String, String) {
    let (title, mut body, ok) = consent_text(request);
    let names: Vec<String> = saved
        .iter()
        .map(|n| part(n))
        .filter(|n| !n.is_empty())
        .collect();
    if !names.is_empty() {
        body.push_str("\n\nPeroun will keep these values in the system keychain: ");
        body.push_str(&names.join(", "));
    }
    (title, body, ok)
}

/// Asks with the system's own dialog. "Cancel" is the first button, so it is the default on every
/// platform; Escape and closing answer "Cancel". Only the confirming button's own label grants.
pub struct DialogConsent {
    app: tauri::AppHandle,
}

impl DialogConsent {
    pub fn new(app: tauri::AppHandle) -> DialogConsent {
        DialogConsent { app }
    }

    // GTK's async path reports button responses, not labels, so a click on the confirming button
    // cannot be told from Escape there. The blocking call hands the dialog to the thread running
    // GTK and waits, so it must never run on that thread.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn ask(&self, (title, body, ok): (String, String, String)) -> bool {
        use tauri::Manager;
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

    // The dialog plugin maps a plain cancel to the second button's label, which would turn
    // Escape into the confirming answer here, so the dialog library is used directly.
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    fn ask(&self, (title, body, ok): (String, String, String)) -> bool {
        use tauri::Manager;
        let (tx, rx) = std::sync::mpsc::channel();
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

/// On every platform the confirming button answers with its own label; Enter on the default
/// "Cancel" answers "Cancel", and Escape or closing answer a plain `Cancel`.
fn granted(answer: Option<rfd::MessageDialogResult>, ok: &str) -> bool {
    matches!(answer, Some(rfd::MessageDialogResult::Custom(label)) if label == ok && label != CANCEL)
}

static MAIN_THREAD: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

/// Called once from the app's setup, which runs on the thread that owns the windows.
pub fn record_main_thread() {
    let _ = MAIN_THREAD.set(std::thread::current().id());
}

/// Waiting for a dialog on the thread that must draw it would never end, so that thread, and
/// any thread before the main one is known, is refused.
fn refused_on(main: Option<std::thread::ThreadId>, current: std::thread::ThreadId) -> bool {
    main.is_none_or(|main| main == current)
}

pub(crate) fn on_main_thread() -> bool {
    refused_on(MAIN_THREAD.get().copied(), std::thread::current().id())
}

impl super::core::Consent for DialogConsent {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        !on_main_thread() && self.ask(consent_text(request))
    }

    fn confirm_saving(&self, request: &ConsentRequest, saved: &[String]) -> bool {
        !on_main_thread() && self.ask(consent_text_saving(request, saved))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rfd::MessageDialogResult as R;

    #[test]
    fn every_argument_is_shown() {
        let (_, body, _) = consent_text(&ConsentRequest::AddProgramServer {
            name: "s".into(),
            command: "node".into(),
            args: ["", "\u{200b}", "a b", "--x"].map(String::from).to_vec(),
        });
        assert!(body.ends_with("\nnode \"\" \"\" \"a b\" --x"), "{body}");
    }

    #[test]
    fn only_the_confirming_label_grants() {
        assert!(granted(Some(R::Custom("Add anyway".into())), "Add anyway"));
        for answer in [
            None,
            Some(R::Cancel),
            Some(R::Ok),
            Some(R::Yes),
            Some(R::No),
            Some(R::Custom(CANCEL.into())),
            Some(R::Custom("Remove".into())),
        ] {
            assert!(!granted(answer.clone(), "Add anyway"), "{answer:?}");
        }
    }

    // What rfd 0.18 returns for each user action with `OkCancelCustom(CANCEL, ok)`: blocking GTK on
    // Linux, the async task dialog on Windows and the async alert on macOS.
    #[test]
    fn every_platform_grants_only_on_the_confirming_button() {
        let ok = "Install";
        let table = [
            (
                "linux",
                "click Cancel (response OK)",
                R::Custom(CANCEL.into()),
                false,
            ),
            (
                "linux",
                "Enter on the focused Cancel",
                R::Custom(CANCEL.into()),
                false,
            ),
            (
                "linux",
                "click Install (response CANCEL)",
                R::Custom(ok.into()),
                true,
            ),
            ("linux", "Escape or close (DELETE_EVENT)", R::Cancel, false),
            (
                "windows",
                "click Cancel or Enter (button 1000)",
                R::Custom(CANCEL.into()),
                false,
            ),
            (
                "windows",
                "click Install (button 1001)",
                R::Custom(ok.into()),
                true,
            ),
            ("windows", "Escape or close (IDCANCEL)", R::Cancel, false),
            (
                "macos",
                "click Cancel or Return (first button)",
                R::Custom(CANCEL.into()),
                false,
            ),
            (
                "macos",
                "click Install (second button)",
                R::Custom(ok.into()),
                true,
            ),
            ("macos", "any other return code", R::Cancel, false),
        ];
        for (os, action, answer, grants) in table {
            assert_eq!(granted(Some(answer), ok), grants, "{os}: {action}");
        }
        assert!(!granted(None, ok), "no answer");
    }

    #[test]
    fn dialogs_refused_on_the_main_thread_and_before_it_is_known() {
        let here = std::thread::current().id();
        let other = std::thread::spawn(|| std::thread::current().id())
            .join()
            .unwrap();
        assert!(refused_on(Some(here), here));
        assert!(!refused_on(Some(here), other));
        assert!(refused_on(None, other));
    }

    #[test]
    fn a_masked_health_argument_gets_its_own_sentence() {
        let request = |args: Vec<String>| ConsentRequest::HealthCommand {
            server: "s".into(),
            program: "/bin/check".into(),
            args,
        };
        let (_, plain, _) = consent_text(&request(vec!["--quick".into()]));
        assert!(!plain.contains("looks like a secret"), "{plain}");
        let (_, body, _) = consent_text(&request(vec!["--api-key".into(), MASK.into()]));
        assert!(body.ends_with(HEALTH_SECRET), "{body}");
        assert!(!body.contains("agent's configuration"), "{body}");
        assert!(!body.contains("server's command line"), "{body}");
    }

    #[test]
    fn saved_names_listed_without_values() {
        let request = ConsentRequest::AddProgramServer {
            name: "demo".into(),
            command: "node".into(),
            args: vec!["server.mjs".into()],
        };
        let (_, body, _) = consent_text_saving(&request, &["TOKEN".into(), "X-Key".into()]);
        assert!(body.starts_with("Add demo? Sessions will start this program:\nnode server.mjs"));
        assert!(body.ends_with("keychain: TOKEN, X-Key"), "{body}");
        let (_, plain, _) = consent_text_saving(&request, &[]);
        assert_eq!(plain, consent_text(&request).1);
    }

    #[test]
    fn every_text_names_no_brand_and_cancel_differs_from_ok() {
        let requests = [
            ConsentRequest::InstallPlugin {
                id: "a@m".into(),
                scope: Scope::User,
            },
            ConsentRequest::HealthCommand {
                server: "s".into(),
                program: "/bin/check".into(),
                args: vec!["--quick".into()],
            },
            ConsentRequest::StoreInClear { name: "s".into() },
            ConsentRequest::RemoveMarketplace {
                name: "m".into(),
                plugins: vec!["a@m: you, everywhere".into()],
            },
        ];
        for request in &requests {
            let (title, body, ok) = consent_text(request);
            assert_ne!(ok, CANCEL);
            for text in [title, body, ok] {
                let lower = text.to_lowercase();
                assert!(
                    !lower.contains("claude") && !lower.contains("anthropic"),
                    "{text}"
                );
            }
        }
        let (_, body, _) = consent_text(&requests[1]);
        assert_eq!(
            body,
            "Peroun will run this program to check s:\n/bin/check --quick"
        );
    }
}
