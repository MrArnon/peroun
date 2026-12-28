//! Files Peroun deleted that still have backups, and their restore.

use super::types::{ConfigDeps, DeletedFile, Preview};
use crate::NOT_AVAILABLE;

pub fn deleted_with(_deps: &ConfigDeps<'_>) -> Result<Vec<DeletedFile>, String> {
    Ok(Vec::new())
}

pub fn restore_deleted_with(
    _deps: &ConfigDeps<'_>,
    _deleted_id: &str,
    _backup_id: &str,
) -> Result<Preview, String> {
    Err(NOT_AVAILABLE.to_string())
}
