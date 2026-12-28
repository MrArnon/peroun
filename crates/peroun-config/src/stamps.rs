//! The sizes and times of the files a poll compares, for the levels and folders it watches.

use std::path::PathBuf;

use crate::{ItemKind, Level, Roots};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStamp {
    pub path: PathBuf,
    pub level: Level,
    pub kind: ItemKind,
    pub bytes: u64,
    pub modified_ms: u64,
}

pub fn stamps(_roots: &Roots, _folders: &[PathBuf]) -> Vec<FileStamp> {
    Vec::new()
}
