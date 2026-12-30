//! Committing the index with a message given on standard input.

use std::path::Path;

use crate::run::{DEFAULT_LIMITS, GitError, run_git};
use crate::step::{LONG_STEP_TIME, StepCancel, StepOutput, run_step};

pub const COMMIT_MESSAGE_MAX: usize = 65_536;
pub const TOO_LONG: &str = "This message is longer than 65,536 bytes; shorten it";
const SUBJECT_SHOWN: usize = 120;

/// Runs `git commit -F -` (with `--amend` when asked), the message only on standard input; hooks
/// run as the repository sets them.
pub fn commit(
    git: &Path,
    top: &Path,
    message: &str,
    amend: bool,
    cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    if message.len() > COMMIT_MESSAGE_MAX {
        return Err(GitError::Failed(TOO_LONG.to_string()));
    }
    let mut args = vec!["commit", "-F", "-"];
    if amend {
        args.push("--amend");
    }
    run_step(
        git,
        top,
        &args,
        Some(message.as_bytes()),
        LONG_STEP_TIME,
        false,
        cancel,
    )
}

/// The last commit's short id and subject, the subject cut for a status line.
pub fn last_commit(git: &Path, top: &Path) -> Option<(String, String)> {
    let args = ["log", "-1", "--format=%h%x00%s"];
    let out = run_git(git, top, &args, DEFAULT_LIMITS).ok()?;
    let text = String::from_utf8_lossy(&out);
    let (short, subject) = text.trim_end().split_once('\0')?;
    let mut shown: String = subject.chars().take(SUBJECT_SHOWN).collect();
    if shown.len() < subject.len() {
        shown.push('…');
    }
    Some((short.to_string(), shown))
}
