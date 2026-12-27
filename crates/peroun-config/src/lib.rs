//! The agent's configuration as files: where each level lives, the limits Peroun holds it to, and
//! the reading, checking and editing of settings and Markdown items.

use std::fmt;

use serde::{Deserialize, Serialize};

// Linked now so the lanes that fill the stubs need no manifest change.
use peroun_edit as _;
use sha2 as _;

pub mod applies;
pub mod check;
pub mod document;
pub mod front;
pub mod hooks;
pub mod limits;
pub mod locations;
pub mod mask;
pub mod scan;

pub use applies::{Applies, Category};
pub use check::CodeKey;
pub use document::{Doc, Edit, ParseError};
pub use front::FrontMatter;
pub use hooks::{Hook, HookChange};
pub use locations::Roots;
pub use scan::{Found, Scan};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    Managed,
    CommandLine,
    Local,
    Project,
    User,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemKind {
    Settings,
    Instructions,
    Memory,
    Agent,
    Command,
    Skill,
    OutputStyle,
}

/// A check's finding: the key path it is about (empty for the whole file) and its line.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub path: String,
    pub message: String,
}

impl fmt::Debug for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Problem")
            .field("path", &self.path)
            .field("message_bytes", &self.message.len())
            .finish()
    }
}
