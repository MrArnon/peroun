//! The files an instruction file imports with `@path` lines, followed hop by hop.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub spec: String,
    pub path: PathBuf,
    pub from: PathBuf,
    pub depth: usize,
    pub found: bool,
    pub repeat: bool,
    pub skipped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportRead {
    Text(String),
    Missing,
    /// Not read, not even checked.
    Skipped,
}

pub fn import_specs(_text: &str) -> Vec<String> {
    Vec::new()
}

pub fn follow(_file: &Path, _home: &Path, _read: &dyn Fn(&Path) -> ImportRead) -> Vec<Import> {
    Vec::new()
}
