//! Listing, switching and creating branches.

use std::path::Path;

use serde::Serialize;

use crate::run::GitError;
use crate::step::{StepCancel, StepOutput, not_available};

pub const MAX_BRANCHES_SHOWN: usize = 200;
pub const MAX_BRANCH_BYTES: usize = 255;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    pub name: String,
    pub current: bool,
    pub upstream: Option<String>,
    pub remote: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchList {
    pub branches: Vec<Branch>,
    pub truncated: bool,
}

pub fn list(_git: &Path, _top: &Path) -> Result<BranchList, GitError> {
    not_available()
}

pub fn switch(
    _git: &Path,
    _top: &Path,
    _branch: &Branch,
    _cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    not_available()
}

pub fn create(
    _git: &Path,
    _top: &Path,
    _name: &str,
    _cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    not_available()
}
