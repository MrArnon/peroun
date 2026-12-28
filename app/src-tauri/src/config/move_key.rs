//! Moving a key from a settings file into a connection profile.

use super::previews::Held;
use super::types::{ConfigDeps, Preview};
use crate::NOT_AVAILABLE;

pub fn move_key_with(
    _deps: &ConfigDeps<'_>,
    _item_id: &str,
    _name: &str,
    _profile_name: &str,
) -> Result<Preview, String> {
    Err(NOT_AVAILABLE.to_string())
}

/// Stores the key before the file is written; `old` is the bytes the hash check read.
pub fn before_write(
    _deps: &ConfigDeps<'_>,
    _held: &Held,
    _old: Option<&[u8]>,
) -> Result<(), String> {
    Ok(())
}

/// The answer for a failure after [`before_write`] succeeded.
pub fn after_write_failed(_deps: &ConfigDeps<'_>, _held: &Held, err: String) -> String {
    err
}

/// Cleans the backups once the file is written; a warning, if any.
pub fn after_write(_deps: &ConfigDeps<'_>, _held: &Held) -> Option<String> {
    None
}
