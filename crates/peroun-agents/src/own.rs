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

pub fn own_sign_in(_row_id: &str) -> Option<&'static OwnSignIn> {
    None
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
