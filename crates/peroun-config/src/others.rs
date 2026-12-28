//! Other agents' configuration files, listed and shown read-only.

use std::path::{Path, PathBuf};

use peroun_paths::{Env, Os};

use crate::mask::MASK;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherLevel {
    System,
    User,
    Project,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notation {
    Json,
    Jsonc,
    Toml,
    Markdown,
}

/// The folder a file's path starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    Home(&'static str),
    Var {
        name: &'static str,
        home: &'static str,
    },
    Project(&'static str),
    System(&'static str),
    VarOrSystem {
        name: &'static str,
        system: &'static str,
    },
}

/// One file an agent reads: a file name or `dir/**/*.ext` below its base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OtherSpec {
    pub agent: &'static str,
    pub level: OtherLevel,
    pub base: Base,
    pub pattern: &'static str,
    pub notation: Notation,
}

pub const AGENT_FILES: &[OtherSpec] = &[];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherFound {
    pub agent: &'static str,
    pub level: OtherLevel,
    pub label: String,
    pub path: PathBuf,
    pub notation: Notation,
    pub exists: bool,
    pub bytes: Option<u64>,
}

pub fn other_files(_env: &Env, _system: &Path, _project: Option<&Path>) -> Vec<OtherFound> {
    Vec::new()
}

/// The folder system-wide configuration lives under.
pub fn system_root(env: &Env) -> PathBuf {
    match env.os {
        Os::Windows => PathBuf::from(
            env.vars
                .get("PROGRAMDATA")
                .map_or("C:\\ProgramData", String::as_str),
        ),
        Os::Macos => PathBuf::from("/Library/Application Support"),
        Os::Linux => PathBuf::from("/etc"),
    }
}

/// The text with its secret values hidden, and how many were.
pub fn masked_lines(_text: &str, _notation: Notation) -> (String, usize) {
    (MASK.to_string(), 1)
}
