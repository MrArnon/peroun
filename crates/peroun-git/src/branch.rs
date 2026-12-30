//! Listing, switching and creating branches.

use std::collections::HashSet;
use std::path::Path;

use serde::Serialize;

use crate::run::{DEFAULT_LIMITS, GitError, run_git, run_git_allowing};
use crate::step::{LONG_STEP_TIME, StepCancel, StepOutput, run_step};

pub const MAX_BRANCHES_SHOWN: usize = 200;
pub const MAX_BRANCH_BYTES: usize = 255;
pub const NOT_A_NAME: &str = "This is not a valid branch name";
pub const NAME_TAKEN: &str = "A branch with this name already exists";
pub const NOT_LISTED: &str = "This branch is not in the list; look again";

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

/// Local branches, then the remotes' branches with no local branch of their name.
pub fn list(git: &Path, top: &Path) -> Result<BranchList, GitError> {
    let format = "--format=%(refname)%00%(upstream:short)%00%(HEAD)";
    let out = run_git(
        git,
        top,
        &["for-each-ref", format, "refs/heads"],
        DEFAULT_LIMITS,
    )?;
    let mut branches = Vec::new();
    let mut local = HashSet::new();
    for line in String::from_utf8_lossy(&out).lines() {
        let mut fields = line.trim_end_matches('\r').split('\0');
        let (Some(refname), upstream, head) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        let Some(name) = refname.strip_prefix("refs/heads/") else {
            continue;
        };
        local.insert(name.to_string());
        if name.len() > MAX_BRANCH_BYTES {
            continue;
        }
        branches.push(Branch {
            name: name.to_string(),
            current: head == Some("*"),
            upstream: upstream.filter(|u| !u.is_empty()).map(str::to_string),
            remote: false,
        });
    }
    let remotes = remote_names(git, top)?;
    let format = "--format=%(refname)%00%(symref)";
    let out = run_git(
        git,
        top,
        &["for-each-ref", format, "refs/remotes"],
        DEFAULT_LIMITS,
    )?;
    for line in String::from_utf8_lossy(&out).lines() {
        let mut fields = line.trim_end_matches('\r').split('\0');
        let (Some(refname), symref) = (fields.next(), fields.next()) else {
            continue;
        };
        let Some(full) = refname.strip_prefix("refs/remotes/") else {
            continue;
        };
        let Some((_, name)) = split_remote(&remotes, full) else {
            continue;
        };
        let skipped = symref.is_some_and(|s| !s.is_empty())
            || name == "HEAD"
            || name.len() > MAX_BRANCH_BYTES
            || local.contains(name);
        if !skipped {
            branches.push(Branch {
                name: full.to_string(),
                current: false,
                upstream: None,
                remote: true,
            });
        }
    }
    let truncated = branches.len() > MAX_BRANCHES_SHOWN;
    branches.truncate(MAX_BRANCHES_SHOWN);
    Ok(BranchList {
        branches,
        truncated,
    })
}

/// Switches to a listed branch; a remote one gets a local branch tracking it.
pub fn switch(
    git: &Path,
    top: &Path,
    branch: &Branch,
    cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    if !branch.remote {
        check_name(git, top, &branch.name)?;
        if !exists(git, top, &format!("refs/heads/{}", branch.name))? {
            return Err(refused(NOT_LISTED));
        }
        let args = ["switch", "--no-guess", "--end-of-options", &branch.name];
        return run_step(git, top, &args, None, LONG_STEP_TIME, false, cancel);
    }
    let remotes = remote_names(git, top)?;
    let (_, name) = split_remote(&remotes, &branch.name).ok_or_else(|| refused(NOT_LISTED))?;
    check_name(git, top, name)?;
    if !exists(git, top, &format!("refs/remotes/{}", branch.name))? {
        return Err(refused(NOT_LISTED));
    }
    if exists(git, top, &format!("refs/heads/{name}"))? {
        return Err(refused(NAME_TAKEN));
    }
    let args = [
        "switch",
        "--no-guess",
        "--track",
        "--end-of-options",
        &branch.name,
    ];
    run_step(git, top, &args, None, LONG_STEP_TIME, false, cancel)
}

/// Creates a branch at the current commit and switches to it.
pub fn create(
    git: &Path,
    top: &Path,
    name: &str,
    cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    check_name(git, top, name)?;
    if exists(git, top, &format!("refs/heads/{name}"))? {
        return Err(refused(NAME_TAKEN));
    }
    let args = ["switch", "--no-guess", "-c", name];
    run_step(git, top, &args, None, LONG_STEP_TIME, false, cancel)
}

/// Refuses a name git would read as an option, `HEAD`, or one `git check-ref-format --branch`
/// rejects or rewrites (`@{-1}`, `@{upstream}`).
pub fn check_name(git: &Path, top: &Path, name: &str) -> Result<(), GitError> {
    if name.is_empty() || name.starts_with('-') || name == "HEAD" || name.len() > MAX_BRANCH_BYTES {
        return Err(refused(NOT_A_NAME));
    }
    let args = ["check-ref-format", "--branch", name];
    match run_git(git, top, &args, DEFAULT_LIMITS) {
        Ok(out) if String::from_utf8_lossy(&out).trim_end_matches(['\n', '\r']) == name => Ok(()),
        Ok(_) | Err(GitError::Failed(_)) => Err(refused(NOT_A_NAME)),
        Err(e) => Err(e),
    }
}

fn refused(line: &str) -> GitError {
    GitError::Failed(line.to_string())
}

fn exists(git: &Path, top: &Path, full: &str) -> Result<bool, GitError> {
    let target = format!("{full}^{{commit}}");
    let args = ["rev-parse", "--verify", "-q", &target];
    match run_git_allowing(git, top, &args, DEFAULT_LIMITS, &[1]) {
        Ok(out) => Ok(!out.trim_ascii().is_empty()),
        Err(GitError::Failed(_)) => Ok(false),
        Err(e) => Err(e),
    }
}

pub(crate) fn remote_names(git: &Path, top: &Path) -> Result<Vec<String>, GitError> {
    let out = run_git(git, top, &["remote"], DEFAULT_LIMITS)?;
    Ok(String::from_utf8_lossy(&out)
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .filter(|l| !l.is_empty())
        .collect())
}

// The longest remote whose name with `/` starts `full`, and what follows it.
fn split_remote<'a>(remotes: &[String], full: &'a str) -> Option<(&'a str, &'a str)> {
    remotes
        .iter()
        .filter_map(|r| {
            let rest = full.strip_prefix(r.as_str())?.strip_prefix('/')?;
            (!rest.is_empty()).then(|| (&full[..r.len()], rest))
        })
        .max_by_key(|(r, _)| r.len())
}
