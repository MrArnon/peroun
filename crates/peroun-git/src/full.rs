use std::path::Path;

use crate::changes::file_diff_context;
use crate::{FileDiff, GitError, Limits, MAX_DIFF_LINES};

/// The diff of one file with the whole file as context. A side longer than the context makes
/// the patch too large anyway, so within the limit the context always reaches both ends.
pub fn file_diff_full(
    dir: &Path,
    git: &Path,
    path: &str,
    limits: Limits,
) -> Result<FileDiff, GitError> {
    file_diff_context(dir, git, path, limits, MAX_DIFF_LINES + 1)
}
