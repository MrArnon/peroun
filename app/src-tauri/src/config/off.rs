//! Peroun's record of the hooks it turned off.

use std::path::{Path, PathBuf};

use peroun_config::Level;

#[derive(Debug, Clone, PartialEq)]
pub struct OffRecord {
    pub key: String,
    pub level: Level,
    pub folder: Option<PathBuf>,
    pub event: String,
    pub matcher: Option<String>,
    pub json: serde_json::Value,
    pub off_ms: u64,
}

pub struct OffRecords {}

impl OffRecords {
    pub fn open(_path: PathBuf) -> OffRecords {
        OffRecords {}
    }

    pub fn rows(&self, _level: Level, _folder: Option<&Path>) -> Vec<OffRecord> {
        Vec::new()
    }

    pub fn add(&self, _r: OffRecord) -> Result<(), String> {
        Err(crate::NOT_AVAILABLE.to_string())
    }

    pub fn drop(&self, _key: &str) -> Result<(), String> {
        Err(crate::NOT_AVAILABLE.to_string())
    }

    /// The line saying the records could not be read, once.
    pub fn status(&self) -> Option<String> {
        None
    }
}
