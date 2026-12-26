use std::path::{Path, PathBuf};

use peroun_git::{DEFAULT_LIMITS, Side};
use tauri::AppHandle;

use super::{DiffSide, StatusEntry, StatusList, StatusMark};
use crate::changes::{FileDiff, git_error_message, with_git};
use crate::known_folder::{check_known, known_folders};

impl From<peroun_git::StatusMark> for StatusMark {
    fn from(mark: peroun_git::StatusMark) -> Self {
        match mark {
            peroun_git::StatusMark::Added => Self::Added,
            peroun_git::StatusMark::Modified => Self::Modified,
            peroun_git::StatusMark::Deleted => Self::Deleted,
            peroun_git::StatusMark::Renamed => Self::Renamed,
            peroun_git::StatusMark::TypeChanged => Self::TypeChanged,
        }
    }
}

impl From<peroun_git::StatusEntry> for StatusEntry {
    fn from(entry: peroun_git::StatusEntry) -> Self {
        Self {
            path: entry.path,
            old_path: entry.old_path,
            staged: entry.staged.map(StatusMark::from),
            unstaged: entry.unstaged.map(StatusMark::from),
            untracked: entry.untracked,
            ignored: entry.ignored,
            conflicted: entry.conflicted,
        }
    }
}

impl From<peroun_git::Status> for StatusList {
    fn from(status: peroun_git::Status) -> Self {
        Self {
            repo: status.repo,
            branch: status.branch,
            entries: status.entries.into_iter().map(StatusEntry::from).collect(),
            truncated: status.truncated,
        }
    }
}

impl From<DiffSide> for Side {
    fn from(side: DiffSide) -> Self {
        match side {
            DiffSide::Staged => Self::Staged,
            DiffSide::Unstaged => Self::Unstaged,
        }
    }
}

pub fn git_status_with(cwd: &str, known: &[PathBuf], git: &Path) -> Result<StatusList, String> {
    let folder = check_known(cwd, known)?;
    peroun_git::status(&folder, git, DEFAULT_LIMITS)
        .map(StatusList::from)
        .map_err(|e| git_error_message(&e))
}

pub fn git_file_diff_side_with(
    cwd: &str,
    path: &str,
    side: DiffSide,
    known: &[PathBuf],
    git: &Path,
) -> Result<FileDiff, String> {
    let folder = check_known(cwd, known)?;
    peroun_git::file_diff_side(&folder, git, path, side.into(), DEFAULT_LIMITS)
        .map(FileDiff::from)
        .map_err(|e| git_error_message(&e))
}

#[tauri::command]
pub async fn git_status(app: AppHandle, cwd: String) -> Result<StatusList, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let known = known_folders(&app);
        check_known(&cwd, &known)?;
        with_git(|git| git_status_with(&cwd, &known, git))
    })
    .await
    .map_err(|_| "The status could not be read".to_string())?
}

#[tauri::command]
pub async fn git_file_diff_side(
    app: AppHandle,
    cwd: String,
    path: String,
    side: DiffSide,
) -> Result<FileDiff, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let known = known_folders(&app);
        check_known(&cwd, &known)?;
        with_git(|git| git_file_diff_side_with(&cwd, &path, side, &known, git))
    })
    .await
    .map_err(|_| "The diff could not be read".to_string())?
}
