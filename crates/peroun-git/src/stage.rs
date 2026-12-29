//! Staging, unstaging and restoring paths, and one hunk's patch.

use std::path::Path;

use crate::run::GitError;
use crate::status::Side;
use crate::step::{StepCancel, StepOutput, not_available};

pub const MAX_STEP_PATHS: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HunkRefusal {
    Changed,
    NotPlain,
    NotFound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyTo {
    Index,
    IndexReverse,
    WorktreeReverse,
}

pub fn add(
    _git: &Path,
    _top: &Path,
    _paths: &[String],
    _cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    not_available()
}

pub fn restore_staged(
    _git: &Path,
    _top: &Path,
    _paths: &[String],
    _cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    not_available()
}

pub fn rm_cached(
    _git: &Path,
    _top: &Path,
    _paths: &[String],
    _cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    not_available()
}

pub fn restore_worktree(
    _git: &Path,
    _top: &Path,
    _paths: &[String],
    _cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    not_available()
}

pub fn hunk_patch(
    _git: &Path,
    _top: &Path,
    _path: &str,
    _side: Side,
    _index: usize,
    _hunk_id: &str,
) -> Result<Vec<u8>, HunkRefusal> {
    Err(HunkRefusal::NotFound)
}

pub fn apply(
    _git: &Path,
    _top: &Path,
    _patch: &[u8],
    _to: ApplyTo,
    _cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    not_available()
}
