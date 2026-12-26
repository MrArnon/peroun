use std::path::{Path, PathBuf};

use peroun_git::DEFAULT_LIMITS;
use tauri::AppHandle;

use crate::changes::{FileDiff, with_git};
use crate::{check_known, git_error_message, known_folders};

pub fn git_file_diff_full_with(
    cwd: &str,
    path: &str,
    known: &[PathBuf],
    git: &Path,
) -> Result<FileDiff, String> {
    let folder = check_known(cwd, known)?;
    peroun_git::file_diff_full(&folder, git, path, DEFAULT_LIMITS)
        .map(FileDiff::from)
        .map_err(|e| git_error_message(&e))
}

#[tauri::command]
pub async fn git_file_diff_full(
    app: AppHandle,
    cwd: String,
    path: String,
) -> Result<FileDiff, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let known = known_folders(&app);
        check_known(&cwd, &known)?;
        with_git(|git| git_file_diff_full_with(&cwd, &path, &known, git))
    })
    .await
    .map_err(|_| "The diff could not be read".to_string())?
}
