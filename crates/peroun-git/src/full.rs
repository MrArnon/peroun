use std::path::Path;

use crate::{FileDiff, GitError, Limits};

/// The diff of one file with the whole file as context.
pub fn file_diff_full(
    _dir: &Path,
    _git: &Path,
    _path: &str,
    _limits: Limits,
) -> Result<FileDiff, GitError> {
    Err(GitError::Failed("not available yet".into()))
}
