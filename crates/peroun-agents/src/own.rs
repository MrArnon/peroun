//! The agent's own sign-in: rows that sign in in the owner's own setup.

use peroun_paths::Os;

use crate::table::{AgentRow, account_on};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnSignIn {
    /// A companion that signs in; None: the row's own program.
    pub program: Option<&'static str>,
    /// Replaces the row's own arguments.
    pub sign_in: &'static [&'static str],
    pub step: Option<&'static str>,
    /// How the agent signs out, shown as text.
    pub sign_out: Option<&'static str>,
    pub why: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowConnection {
    Folder,
    Own,
}

pub const FOLDER_WHY: &str =
    "It keeps its sign-in in a folder Peroun gives it, so it can have more than one account.";

const SCREEN_WHY: &str = "It has no sign-in status command and signs in only in its own screen.";
const OFF_SYSTEM_WHY: &str =
    "Its folder of its own was not checked on this system, so it signs in in your own setup.";

const ROWS: [(&str, OwnSignIn); 7] = [
    (
        "codex-acp",
        OwnSignIn {
            program: Some("codex"),
            sign_in: &["login", "--device-auth"],
            step: Some("Open the address and enter the code it shows."),
            sign_out: Some("Run `codex logout`."),
            why: OFF_SYSTEM_WHY,
        },
    ),
    (
        "gemini",
        OwnSignIn {
            program: None,
            sign_in: &[],
            step: Some(
                "Choose the sign-in with your account. If it starts without asking, type /auth.",
            ),
            sign_out: None,
            why: SCREEN_WHY,
        },
    ),
    (
        "copilot",
        OwnSignIn {
            program: None,
            sign_in: &["login"],
            step: None,
            sign_out: Some("Run `copilot`, then type /logout."),
            why: "It keeps its sign-in outside any folder Peroun can give it and has no sign-in \
                  status command.",
        },
    ),
    (
        "opencode",
        OwnSignIn {
            program: None,
            sign_in: &["auth", "login"],
            step: Some("Choose the provider, then follow what it shows."),
            sign_out: Some("Run `opencode auth logout`."),
            why: "It keeps its sign-in in one fixed place, not in a folder Peroun can give it.",
        },
    ),
    (
        "qwen",
        OwnSignIn {
            program: None,
            sign_in: &[],
            step: Some(
                "Choose the account with a subscription. If it starts without asking, type /auth.",
            ),
            sign_out: None,
            why: SCREEN_WHY,
        },
    ),
    (
        "vibe-acp",
        OwnSignIn {
            program: Some("vibe"),
            sign_in: &["--setup"],
            step: Some("Choose the sign-in with your account."),
            sign_out: None,
            why: SCREEN_WHY,
        },
    ),
    (
        "kimi",
        OwnSignIn {
            program: None,
            sign_in: &["login"],
            step: None,
            sign_out: None,
            why: OFF_SYSTEM_WHY,
        },
    ),
];

pub fn own_sign_in(row_id: &str) -> Option<&'static OwnSignIn> {
    ROWS.iter()
        .find(|(id, _)| *id == row_id)
        .map(|(_, own)| own)
}

pub fn connection_on_with(
    row: &AgentRow,
    os: Os,
    own: Option<&OwnSignIn>,
) -> Option<RowConnection> {
    if account_on(row, os).is_some() {
        Some(RowConnection::Folder)
    } else {
        own.map(|_| RowConnection::Own)
    }
}

pub fn connection_on(row: &AgentRow, os: Os) -> Option<RowConnection> {
    connection_on_with(row, os, own_sign_in(row.id))
}
