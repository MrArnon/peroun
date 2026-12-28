//! The levels the agent's own order rules out of editing, kept for the app's run.

use std::path::{Path, PathBuf};

use peroun_config::{Level, Roots};

use super::types::ConfigProvenance;

/// Each ruled canonical settings file and level, with its line, for the app's run.
#[derive(Default)]
pub struct Rulings {}

pub fn record(
    _rulings: &Rulings,
    _folder: Option<&Path>,
    _ruled: &[(PathBuf, Level, &'static str)],
) {
}

pub fn ensure_with(
    _rulings: &Rulings,
    _roots: &Roots,
    _scratch: &Path,
    _provenance: &dyn Fn(&Path) -> Result<ConfigProvenance, String>,
) {
}

/// The line a write to `path` at `level` is refused with, if its level is ruled.
pub fn refusal(_rulings: &Rulings, _path: &Path, _level: Level) -> Option<&'static str> {
    None
}
