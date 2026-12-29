//! Committing the index with a message given on standard input.

use std::path::Path;

use crate::run::GitError;
use crate::step::{StepCancel, StepOutput, not_available};

pub const COMMIT_MESSAGE_MAX: usize = 65_536;

pub fn commit(
    _git: &Path,
    _top: &Path,
    _message: &str,
    _amend: bool,
    _cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    not_available()
}
