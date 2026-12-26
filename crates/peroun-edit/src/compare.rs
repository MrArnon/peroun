use std::io::Write;
use std::path::Path;

use peroun_git::{ChangeStatus, FileDiff, GitError, Limits, diff_no_index};

use crate::text::{EditError, TEXT_LIMIT};

/// The hunks of `bytes` against the file at `path`, computed by git outside any repository on a
/// copy written to `temp_dir` and removed after.
pub fn compare(
    path: &Path,
    bytes: &[u8],
    git: &Path,
    temp_dir: &Path,
    limits: Limits,
) -> Result<FileDiff, EditError> {
    if bytes.len() as u64 > TEXT_LIMIT {
        return Err(EditError::TooLarge);
    }
    let mut file = tempfile::Builder::new()
        .prefix(".peroun-compare-")
        .suffix(".tmp")
        .tempfile_in(temp_dir)
        .map_err(|_| EditError::Failed)?;
    file.write_all(bytes).map_err(|_| EditError::Failed)?;
    // Closed before git runs, so Windows lets git open it.
    let copy = file.into_temp_path();
    let result = diff_no_index(git, temp_dir, path, &copy, limits);
    let shown = copy.to_string_lossy().into_owned();
    let _ = copy.close();
    match result {
        Ok(diff) => Ok(diff),
        Err(GitError::TooLarge) => Ok(FileDiff {
            path: shown,
            status: ChangeStatus::Modified,
            binary: false,
            too_large: true,
            hunks: Vec::new(),
        }),
        Err(_) => Err(EditError::Failed),
    }
}
