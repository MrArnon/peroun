//! Other agents' configuration files, listed and shown read-only.

use std::path::Path;

use super::overview::OverviewDeps;
use super::types::{OtherAgents, OtherText};
use crate::NOT_AVAILABLE;

/// The `oth-<n>` ids issued for the app's run, each naming a path and its notation.
#[derive(Default)]
pub struct OtherIds {}

pub fn other_agents_with(
    _deps: &OverviewDeps<'_>,
    _ids: &OtherIds,
    _system: &Path,
    _installed: &dyn Fn(&str) -> bool,
    _folder: Option<&str>,
) -> Result<OtherAgents, String> {
    Ok(OtherAgents::default())
}

pub fn other_text_with(_ids: &OtherIds, _item_id: &str) -> Result<OtherText, String> {
    Err(NOT_AVAILABLE.to_string())
}
