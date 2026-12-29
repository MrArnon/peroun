use std::path::{Path, PathBuf};

use peroun_git::hunks::Change;
use peroun_git::{DEFAULT_LIMITS, GitError};
use serde::Serialize;
use tauri::AppHandle;

use crate::files::git_program;
use crate::known_folder::{check_known, known_folders};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
    TypeChanged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedFile {
    pub path: String,
    pub old_path: Option<String>,
    pub status: ChangeStatus,
    pub additions: Option<u64>,
    pub deletions: Option<u64>,
    pub binary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeList {
    pub repo: bool,
    pub files: Vec<ChangedFile>,
    pub ignored: Vec<String>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum DiffOp {
    #[serde(rename = " ")]
    Context,
    #[serde(rename = "-")]
    Removed,
    #[serde(rename = "+")]
    Added,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub op: DiffOp,
    pub text: String,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hunk {
    pub id: String,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub header: String,
    pub lines: Vec<DiffLine>,
    /// The hunk's runs, each with its fingerprint.
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub path: String,
    pub status: ChangeStatus,
    pub binary: bool,
    pub too_large: bool,
    pub hunks: Vec<Hunk>,
}

impl From<peroun_git::ChangeStatus> for ChangeStatus {
    fn from(status: peroun_git::ChangeStatus) -> Self {
        match status {
            peroun_git::ChangeStatus::Added => Self::Added,
            peroun_git::ChangeStatus::Modified => Self::Modified,
            peroun_git::ChangeStatus::Deleted => Self::Deleted,
            peroun_git::ChangeStatus::Renamed => Self::Renamed,
            peroun_git::ChangeStatus::Untracked => Self::Untracked,
            peroun_git::ChangeStatus::TypeChanged => Self::TypeChanged,
        }
    }
}

impl From<peroun_git::ChangedFile> for ChangedFile {
    fn from(file: peroun_git::ChangedFile) -> Self {
        Self {
            path: file.path,
            old_path: file.old_path,
            status: file.status.into(),
            additions: file.additions.map(u64::from),
            deletions: file.deletions.map(u64::from),
            binary: file.binary,
        }
    }
}

impl From<peroun_git::ChangeList> for ChangeList {
    fn from(list: peroun_git::ChangeList) -> Self {
        Self {
            repo: list.repo,
            files: list.files.into_iter().map(ChangedFile::from).collect(),
            ignored: list.ignored,
            truncated: list.truncated,
        }
    }
}

impl From<peroun_git::DiffLine> for DiffLine {
    fn from(line: peroun_git::DiffLine) -> Self {
        let op = match line.op {
            '-' => DiffOp::Removed,
            '+' => DiffOp::Added,
            _ => DiffOp::Context,
        };
        Self {
            op,
            text: line.text,
            old_no: line.old_no,
            new_no: line.new_no,
        }
    }
}

impl From<peroun_git::Hunk> for Hunk {
    fn from(hunk: peroun_git::Hunk) -> Self {
        let changes = peroun_git::hunks::changes(&hunk);
        Self {
            changes,
            id: hunk.id,
            old_start: hunk.old_start,
            old_lines: hunk.old_lines,
            new_start: hunk.new_start,
            new_lines: hunk.new_lines,
            header: hunk.header,
            lines: hunk.lines.into_iter().map(DiffLine::from).collect(),
        }
    }
}

impl From<peroun_git::FileDiff> for FileDiff {
    fn from(diff: peroun_git::FileDiff) -> Self {
        Self {
            path: diff.path,
            status: diff.status.into(),
            binary: diff.binary,
            too_large: diff.too_large,
            hunks: diff.hunks.into_iter().map(Hunk::from).collect(),
        }
    }
}

/// The fixed phrase the UI shows for a git error; a failure keeps only its first line, without
/// control characters.
pub fn git_error_message(error: &GitError) -> String {
    match error {
        GitError::InvalidPath => "This path is outside the folder".to_string(),
        GitError::Ignored => "This file is ignored by git".to_string(),
        GitError::TimedOut => "Git took too long".to_string(),
        GitError::TooLarge => "Too large to show".to_string(),
        GitError::NotFound => "Git was not found".to_string(),
        GitError::Failed(reason) => {
            let first = reason.split('\n').next().unwrap_or_default();
            let clean: String = first.chars().filter(|c| !c.is_control()).collect();
            format!("Git failed: {}", clean.trim())
        }
    }
}

pub fn git_changes_with(
    cwd: &str,
    paths: Option<Vec<String>>,
    known: &[PathBuf],
    git: &Path,
) -> Result<ChangeList, String> {
    let folder = check_known(cwd, known)?;
    peroun_git::changes(&folder, git, paths.as_deref(), DEFAULT_LIMITS)
        .map(ChangeList::from)
        .map_err(|e| git_error_message(&e))
}

pub fn git_file_diff_with(
    cwd: &str,
    path: &str,
    known: &[PathBuf],
    git: &Path,
) -> Result<FileDiff, String> {
    let folder = check_known(cwd, known)?;
    peroun_git::file_diff(&folder, git, path, DEFAULT_LIMITS)
        .map(FileDiff::from)
        .map_err(|e| git_error_message(&e))
}

pub(crate) fn with_git<T>(run: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
    let git = git_program().ok_or_else(|| git_error_message(&GitError::NotFound))?;
    run(&git)
}

#[tauri::command]
pub async fn git_changes(
    app: AppHandle,
    cwd: String,
    paths: Option<Vec<String>>,
) -> Result<ChangeList, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let known = known_folders(&app);
        check_known(&cwd, &known)?;
        with_git(|git| git_changes_with(&cwd, paths, &known, git))
    })
    .await
    .map_err(|_| "The changes could not be read".to_string())?
}

#[tauri::command]
pub async fn git_file_diff(app: AppHandle, cwd: String, path: String) -> Result<FileDiff, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let known = known_folders(&app);
        check_known(&cwd, &known)?;
        with_git(|git| git_file_diff_with(&cwd, &path, &known, git))
    })
    .await
    .map_err(|_| "The diff could not be read".to_string())?
}
