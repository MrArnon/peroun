//! The agent's configuration as files: where each level lives, the limits Peroun holds it to, and
//! the reading, checking and editing of settings and Markdown items.

use std::fmt;

use serde::{Deserialize, Serialize};

pub mod applies;
pub mod check;
pub mod document;
pub mod front;
pub mod hooks;
pub mod imports;
pub mod limits;
pub mod locations;
pub mod mask;
pub mod others;
pub mod plugins;
pub mod scan;
pub mod stamps;

pub use applies::{Applies, Category};
pub use check::CodeKey;
pub use document::{Doc, Edit, ParseError};
pub use front::FrontMatter;
pub use hooks::{Hook, HookChange, HookShell};
pub use imports::{Import, ImportRead};
pub use locations::Roots;
pub use others::{Base, Notation, OtherFound, OtherLevel, OtherSpec};
pub use plugins::{PluginRoot, PluginScan};
pub use scan::{Found, Scan, SkillFile};
pub use stamps::FileStamp;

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
    SkillFile,
    Keybindings,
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
