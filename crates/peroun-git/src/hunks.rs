//! A hunk's changes (its runs of removed and added lines), each with a fingerprint, and the
//! text with one change taken back.

use serde::{Deserialize, Serialize};
use sha2 as _;

use crate::Hunk;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevertError {
    Moved,
    NewFile,
    Binary,
}

/// One run of a hunk; the fingerprint is hex SHA-256.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub index: u32,
    pub old_start: u32,
    pub new_start: u32,
    pub removed: u32,
    pub added: u32,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRef {
    pub old_start: u32,
    pub new_start: u32,
    pub fingerprint: String,
}

pub fn changes(_hunk: &Hunk) -> Vec<Change> {
    Vec::new()
}

pub fn revert_text(_text: &str, _hunk: &Hunk, _change: &ChangeRef) -> Result<String, RevertError> {
    Err(RevertError::Moved)
}
