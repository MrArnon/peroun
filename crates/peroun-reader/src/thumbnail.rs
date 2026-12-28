//! The system's still image of a file, where the system has one.

use std::path::Path;

pub const PREVIEW_NONE: &str = "The system has no preview for this file";

pub fn answer(
    _path: &Path,
    _root: &Path,
    _side: u32,
    _max_bytes: usize,
) -> Result<Vec<u8>, String> {
    Err(PREVIEW_NONE.to_string())
}
