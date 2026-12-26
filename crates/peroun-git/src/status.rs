use std::path::Path;

use crate::{FileDiff, GitError, Limits};

pub const MAX_STATUS_ENTRIES: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusMark {
    Added,
    Modified,
    Deleted,
    Renamed,
    TypeChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Staged,
    Unstaged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusEntry {
    pub path: String,
    pub old_path: Option<String>,
    pub staged: Option<StatusMark>,
    pub unstaged: Option<StatusMark>,
    pub untracked: bool,
    pub ignored: bool,
    pub conflicted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    pub repo: bool,
    pub branch: Option<String>,
    pub entries: Vec<StatusEntry>,
    pub truncated: bool,
}

pub fn status(_dir: &Path, _git: &Path, _limits: Limits) -> Result<Status, GitError> {
    Err(GitError::Failed("not available yet".into()))
}

pub fn file_diff_side(
    _dir: &Path,
    _git: &Path,
    _path: &str,
    _side: Side,
    _limits: Limits,
) -> Result<FileDiff, GitError> {
    Err(GitError::Failed("not available yet".into()))
}
