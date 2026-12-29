//! A repository's branch, upstream, counts and any operation in progress.

use std::io::Read;
use std::path::Path;

use serde::Serialize;

use crate::branch::remote_names;
use crate::commit::COMMIT_MESSAGE_MAX;
use crate::run::{
    DEFAULT_LIMITS, GitError, Limits, Printed, run_git, run_git_allowing, run_git_prefix,
};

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

/// What a repository at `top` is on, read without changing anything.
pub fn read(git: &Path, top: &Path) -> Result<RepoState, GitError> {
    let inside = match run_git(
        git,
        top,
        &["rev-parse", "--is-inside-work-tree"],
        DEFAULT_LIMITS,
    ) {
        Ok(out) => first_line(&out).is_some_and(|l| l == "true"),
        Err(GitError::Failed(_)) => false,
        Err(e) => return Err(e),
    };
    if !inside {
        return Ok(RepoState::default());
    }
    let branch = quiet(git, top, &["symbolic-ref", "--short", "-q", "HEAD"])?;
    let head = quiet(
        git,
        top,
        &["rev-parse", "--verify", "-q", "--short", "HEAD"],
    )?;
    let upstream = match &branch {
        Some(_) => upstream(git, top)?,
        None => None,
    };
    let (behind, ahead) = match &upstream {
        Some(_) if head.is_some() => counts(git, top)?,
        _ => (0, 0),
    };
    let remotes = remote_names(git, top)?;
    let operation = operation(git, top)?;
    let last_message = match head {
        Some(_) => last_message(git, top)?,
        None => None,
    };
    let merge_message = match operation {
        Some(Operation::Merge) => git_file(git, top, "MERGE_MSG")?.and_then(|p| capped_file(&p)),
        _ => None,
    };
    Ok(RepoState {
        repo: true,
        unborn: head.is_none(),
        branch,
        head,
        upstream,
        ahead,
        behind,
        remotes,
        operation,
        last_message,
        merge_message,
    })
}

fn first_line(out: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(out);
    let line = text.lines().next()?.trim_end_matches('\r');
    (!line.is_empty()).then(|| line.to_string())
}

// A read that exits 1 with `-q` when there is nothing to name.
fn quiet(git: &Path, top: &Path, args: &[&str]) -> Result<Option<String>, GitError> {
    match run_git_allowing(git, top, args, DEFAULT_LIMITS, &[1]) {
        Ok(out) => Ok(first_line(&out)),
        Err(GitError::Failed(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

fn upstream(git: &Path, top: &Path) -> Result<Option<String>, GitError> {
    let args = [
        "rev-parse",
        "--abbrev-ref",
        "--symbolic-full-name",
        "@{upstream}",
    ];
    match run_git(git, top, &args, DEFAULT_LIMITS) {
        Ok(out) => Ok(first_line(&out)),
        Err(GitError::Failed(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

// Git prints the upstream's side first: behind, then ahead.
fn counts(git: &Path, top: &Path) -> Result<(u32, u32), GitError> {
    let args = ["rev-list", "--left-right", "--count", "@{upstream}...HEAD"];
    let out = match run_git(git, top, &args, DEFAULT_LIMITS) {
        Ok(out) => out,
        Err(GitError::Failed(_)) => return Ok((0, 0)),
        Err(e) => return Err(e),
    };
    let line = first_line(&out).unwrap_or_default();
    let mut parts = line.split_whitespace().map(|n| n.parse().unwrap_or(0));
    Ok((parts.next().unwrap_or(0), parts.next().unwrap_or(0)))
}

const OPERATIONS: [(&str, Operation); 6] = [
    ("rebase-merge", Operation::Rebase),
    ("rebase-apply", Operation::Rebase),
    ("MERGE_HEAD", Operation::Merge),
    ("CHERRY_PICK_HEAD", Operation::CherryPick),
    ("REVERT_HEAD", Operation::Revert),
    ("BISECT_LOG", Operation::Bisect),
];

fn operation(git: &Path, top: &Path) -> Result<Option<Operation>, GitError> {
    let mut args = vec!["rev-parse"];
    for (name, _) in OPERATIONS {
        args.extend(["--git-path", name]);
    }
    let out = run_git(git, top, &args, DEFAULT_LIMITS)?;
    let text = String::from_utf8_lossy(&out);
    let paths: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    Ok(OPERATIONS
        .iter()
        .zip(paths)
        .find(|(_, path)| !path.is_empty() && std::fs::symlink_metadata(top.join(path)).is_ok())
        .map(|((_, op), _)| *op))
}

fn git_file(git: &Path, top: &Path, name: &str) -> Result<Option<std::path::PathBuf>, GitError> {
    let out = run_git(git, top, &["rev-parse", "--git-path", name], DEFAULT_LIMITS)?;
    Ok(first_line(&out).map(|l| top.join(l)))
}

fn last_message(git: &Path, top: &Path) -> Result<Option<String>, GitError> {
    let limits = Limits {
        max_output: COMMIT_MESSAGE_MAX,
        ..DEFAULT_LIMITS
    };
    let out = match run_git_prefix(git, top, &["log", "-1", "--format=%B"], limits)? {
        Printed::All(out) | Printed::Prefix(out) => out,
    };
    Ok(message(&out))
}

fn capped_file(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    let mut out = Vec::new();
    file.take(COMMIT_MESSAGE_MAX as u64)
        .read_to_end(&mut out)
        .ok()?;
    message(&out)
}

// At most COMMIT_MESSAGE_MAX bytes, cut on a character boundary, trailing line ends dropped.
fn message(raw: &[u8]) -> Option<String> {
    let mut end = raw.len().min(COMMIT_MESSAGE_MAX);
    while end > 0 && end < raw.len() && (raw[end] & 0xC0) == 0x80 {
        end -= 1;
    }
    let text = String::from_utf8_lossy(&raw[..end]);
    let text = text.trim_end_matches(['\n', '\r']);
    (!text.is_empty()).then(|| text.to_string())
}
