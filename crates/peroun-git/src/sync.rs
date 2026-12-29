//! Push, pull and fetch, which never wait on a terminal.

use std::path::Path;

use crate::run::GitError;
use crate::step::{StepCancel, StepOutput, not_available};

pub fn push(
    _git: &Path,
    _top: &Path,
    _remote: Option<&str>,
    _cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    not_available()
}

pub fn pull(_git: &Path, _top: &Path, _cancel: &StepCancel) -> Result<StepOutput, GitError> {
    not_available()
}

pub fn fetch(_git: &Path, _top: &Path, _cancel: &StepCancel) -> Result<StepOutput, GitError> {
    not_available()
}
