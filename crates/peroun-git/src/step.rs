//! Running one git step that changes the repository: by argument list, timed, stoppable.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use process_wrap as _;

use crate::run::GitError;

pub const STEP_TIME: Duration = Duration::from_secs(120);
pub const LONG_STEP_TIME: Duration = Duration::from_secs(600);
pub const STEP_OUTPUT_MAX: usize = 131_072;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StepOutput {
    pub success: bool,
    pub output: String,
    pub timed_out: bool,
    pub cancelled: bool,
    pub lock_left: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct StepCancel(Arc<AtomicBool>);

impl StepCancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

pub(crate) fn not_available<T>() -> Result<T, GitError> {
    Err(GitError::Failed("not available".to_string()))
}

pub fn run_step(
    _git: &Path,
    _top: &Path,
    _args: &[&str],
    _input: Option<&[u8]>,
    _time: Duration,
    _network: bool,
    _cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    not_available()
}
