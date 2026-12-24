use peroun_cli::command::Scope;
use peroun_cli::text::clean_line;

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

fn program_line(program: &str, args: &[String]) -> String {
    std::iter::once(program)
        .chain(args.iter().map(String::as_str))
        .map(part)
        .filter(|word| !word.is_empty())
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
        } => (
            "Use this health command?",
            format!(
                "Peroun will run this program to check {}:\n{}",
                part(server),
                program_line(program, args)
            ),
            "Use command",
        ),
        ConsentRequest::StoreInClear { .. } => (
            "Store this value in clear?",
            "This looks like a secret. It will be stored in clear in the agent's configuration \
             and passed on the server's command line each time it starts."
                .to_string(),
            "Add anyway",
        ),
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

    // The dialog plugin maps a plain cancel to the second button's label, which would turn
    // Escape into the confirming answer here, so the dialog library is used directly.
    fn ask(&self, (title, body, ok): (String, String, String)) -> bool {
        use tauri::Manager;
        let (tx, rx) = std::sync::mpsc::channel();
        let parent = self.app.get_webview_window("main");
        let label = ok.clone();
        let queued = self.app.run_on_main_thread(move || {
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
            let shown = dialog.show();
            std::thread::spawn(move || {
                let _ = tx.send(tauri::async_runtime::block_on(shown));
            });
        });
        queued.is_ok() && granted(rx.recv().ok(), &ok)
    }
}

fn granted(answer: Option<rfd::MessageDialogResult>, ok: &str) -> bool {
    matches!(answer, Some(rfd::MessageDialogResult::Custom(label)) if label == ok && label != CANCEL)
}

impl super::core::Consent for DialogConsent {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        self.ask(consent_text(request))
    }

    fn confirm_saving(&self, request: &ConsentRequest, saved: &[String]) -> bool {
        self.ask(consent_text_saving(request, saved))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rfd::MessageDialogResult as R;

    #[test]
    fn only_the_confirming_label_grants() {
        assert!(granted(Some(R::Custom("Add anyway".into())), "Add anyway"));
        for answer in [
            None,
            Some(R::Cancel),
            Some(R::Ok),
            Some(R::Yes),
            Some(R::Custom(CANCEL.into())),
            Some(R::Custom("Remove".into())),
        ] {
            assert!(!granted(answer.clone(), "Add anyway"), "{answer:?}");
        }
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
