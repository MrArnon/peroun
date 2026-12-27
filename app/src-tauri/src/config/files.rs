//! Config files as files: opening, creating, deleting and restoring them.

use std::path::{Path, PathBuf};

use peroun_config::{ItemKind, Roots};
use tauri::AppHandle;

use super::types::{Backup, ConfigDeps, ConfigTarget, Preview};
use crate::NOT_AVAILABLE;

/// The line that keeps a config path from opening as text, if any.
pub fn text_refused(_path: &Path, _roots: &Roots, _known: &[PathBuf]) -> Option<&'static str> {
    None
}

/// Grants the item's file to the viewer with the `Config` origin; answers its canonical path.
pub fn open_with(_deps: &ConfigDeps<'_>, _item_id: &str) -> Result<String, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn new_with(
    _deps: &ConfigDeps<'_>,
    _target: &ConfigTarget,
    _kind: ItemKind,
    _name: &str,
) -> Result<Preview, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn delete_with(_deps: &ConfigDeps<'_>, _item_id: &str) -> Result<Preview, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn backups_with(_deps: &ConfigDeps<'_>, _item_id: &str) -> Result<Vec<Backup>, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn restore_with(
    _deps: &ConfigDeps<'_>,
    _item_id: &str,
    _backup_id: &str,
) -> Result<Preview, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn forget_backups_with(_deps: &ConfigDeps<'_>, _item_id: &str) -> Result<(), String> {
    Err(NOT_AVAILABLE.to_string())
}

/// The core's folder dialog; the canonical path picked.
pub fn pick_folder(_app: &AppHandle) -> Option<String> {
    None
}
