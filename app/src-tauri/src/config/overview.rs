//! The configuration view's overview and its stamp.

use std::path::Path;

use peroun_paths::Env;
use std::path::PathBuf;

use super::ids::ConfigIds;
use super::off::OffRecords;
use super::types::{ConfigOverview, ConfigProvenance};
use crate::LiveSession;
use crate::NOT_AVAILABLE;

pub struct OverviewDeps<'a> {
    pub env: &'a Env,
    pub known: &'a [PathBuf],
    pub ids: &'a ConfigIds,
    pub off: &'a OffRecords,
    pub live: &'a [LiveSession],
    /// (profile id, name)
    pub profiles: &'a [(String, String)],
    /// The empty folder that stands for "everywhere".
    pub scratch: &'a Path,
    pub provenance: &'a dyn Fn(&Path) -> Result<ConfigProvenance, String>,
}

pub fn overview_with(
    _deps: &OverviewDeps<'_>,
    _folder: Option<&str>,
) -> Result<ConfigOverview, String> {
    Err(NOT_AVAILABLE.to_string())
}

/// A fingerprint of what the overview reads, to poll for changes.
pub fn stamps_with(_deps: &OverviewDeps<'_>, _folder: Option<&str>) -> Result<String, String> {
    Err(NOT_AVAILABLE.to_string())
}
