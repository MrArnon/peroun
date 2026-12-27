//! The config write rule: where a config write may land, previews and their saves, and editor
//! saves of config paths.

use std::path::{Path, PathBuf};

use peroun_config::{Edit, Roots};

use super::previews::Then;
use super::types::{
    ConfigDeps, ConfigEntry, ConfigSaved, ConfigTarget, Preview, SettingsEdit, TEXT_OUTSIDE,
};
use crate::NOT_AVAILABLE;
use crate::editor::{SaveOutcome, WriteEnds};

/// The root a write lands in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteRoot {
    Config,
    ProjectConfig(PathBuf),
    ProjectInstructions(PathBuf),
}

pub fn check_target(
    _path: &Path,
    _roots: &Roots,
    _known: &[PathBuf],
) -> Result<WriteRoot, &'static str> {
    Err(TEXT_OUTSIDE)
}

/// `None` when the path is not a config path; `Err` with the read-only line when it is one that
/// cannot be written.
pub fn config_route(
    _path: &Path,
    _roots: &Roots,
    _known: &[PathBuf],
) -> Option<Result<ConfigEntry, &'static str>> {
    None
}

pub fn preview_with(
    _deps: &ConfigDeps<'_>,
    _target: &ConfigTarget,
    _edits: &[SettingsEdit],
    _base_hash: Option<&str>,
) -> Result<Preview, String> {
    Err(NOT_AVAILABLE.to_string())
}

/// A preview of edits the core made itself, with what to do after the write.
pub fn preview_then_with(
    _deps: &ConfigDeps<'_>,
    _target: &ConfigTarget,
    _edits: &[Edit],
    _base_hash: Option<&str>,
    _then: Option<Then>,
) -> Result<Preview, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn save_with(_deps: &ConfigDeps<'_>, _preview_id: &str) -> Result<ConfigSaved, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn check_with(
    _deps: &ConfigDeps<'_>,
    _viewer_id: &str,
    _text: &str,
    _ends: WriteEnds,
) -> Result<Preview, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn editor_save_config_with(
    _deps: &ConfigDeps<'_>,
    _viewer_id: &str,
    _text: &str,
    _base_hash: &str,
    _ends: WriteEnds,
) -> Result<SaveOutcome, String> {
    Err(NOT_AVAILABLE.to_string())
}
