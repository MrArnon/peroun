//! A repository's branch, upstream, counts and any operation in progress.

use std::path::Path;

use serde::Serialize;

use crate::run::GitError;
use crate::step::not_available;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Operation {
    Merge,
    Rebase,
    CherryPick,
    Revert,
    Bisect,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoState {
    pub repo: bool,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub unborn: bool,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub remotes: Vec<String>,
    pub operation: Option<Operation>,
    pub last_message: Option<String>,
    pub merge_message: Option<String>,
}

pub fn read(_git: &Path, _top: &Path) -> Result<RepoState, GitError> {
    not_available()
}
