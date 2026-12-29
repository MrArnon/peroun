//! Push, pull and fetch, which never wait on a terminal.

use std::path::Path;

use crate::branch::remote_names;
use crate::run::{DEFAULT_LIMITS, GitError, run_git, run_git_allowing};
use crate::step::{LONG_STEP_TIME, StepCancel, StepOutput, run_step};

pub const NOT_ON_BRANCH: &str = "Commit on a branch to push";
pub const PICK_REMOTE: &str = "Pick a remote to publish this branch to";
pub const NO_REMOTE: &str = "This repository has no remote";
pub const UNKNOWN_REMOTE: &str = "This repository has no remote of that name";

/// The current branch's upstream as git's config names it: its remote and the remote's ref.
struct Upstream {
    remote: String,
    merge: String,
}

fn current_branch(git: &Path, top: &Path) -> Result<Option<String>, GitError> {
    let args = ["symbolic-ref", "-q", "HEAD"];
    match run_git_allowing(git, top, &args, DEFAULT_LIMITS, &[1]) {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out);
            let line = text
                .lines()
                .next()
                .unwrap_or_default()
                .trim_end_matches('\r');
            Ok(line.strip_prefix("refs/heads/").map(str::to_string))
        }
        Err(GitError::Failed(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

fn upstream_of(git: &Path, top: &Path, branch: &str) -> Result<Option<Upstream>, GitError> {
    let refname = format!("refs/heads/{branch}");
    let format = "--format=%(refname)%00%(upstream:remotename)%00%(upstream:remoteref)";
    let out = run_git(
        git,
        top,
        &["for-each-ref", format, &refname],
        DEFAULT_LIMITS,
    )?;
    for line in String::from_utf8_lossy(&out).lines() {
        let fields: Vec<&str> = line.trim_end_matches('\r').split('\0').collect();
        if let [name, remote, merge] = fields[..]
            && name == refname
            && !remote.is_empty()
            && merge.starts_with("refs/heads/")
        {
            return Ok(Some(Upstream {
                remote: remote.to_string(),
                merge: merge.to_string(),
            }));
        }
    }
    Ok(None)
}

fn has_commit(git: &Path, top: &Path) -> Result<bool, GitError> {
    let args = ["rev-parse", "--verify", "-q", "HEAD^{commit}"];
    match run_git_allowing(git, top, &args, DEFAULT_LIMITS, &[1]) {
        Ok(out) => Ok(!out.trim_ascii().is_empty()),
        Err(GitError::Failed(_)) => Ok(false),
        Err(e) => Err(e),
    }
}

fn refused(line: &str) -> GitError {
    GitError::Failed(line.to_string())
}

/// Pushes the current branch to its upstream by an explicit refspec, so no configured force,
/// mirror or matching push applies; without an upstream it publishes to `remote` (or the only
/// remote) and sets the upstream.
pub fn push(
    git: &Path,
    top: &Path,
    remote: Option<&str>,
    cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    let Some(branch) = current_branch(git, top)? else {
        return Err(refused(NOT_ON_BRANCH));
    };
    if !has_commit(git, top)? {
        return Err(refused(NOT_ON_BRANCH));
    }
    let common = ["--no-follow-tags", "--recurse-submodules=no"];
    if let Some(up) = upstream_of(git, top, &branch)? {
        let refspec = format!("HEAD:{}", up.merge);
        let mut args = vec!["push"];
        args.extend(common);
        args.extend(["--end-of-options", &up.remote, &refspec]);
        return run_step(git, top, &args, None, LONG_STEP_TIME, true, cancel);
    }
    let remotes = remote_names(git, top)?;
    let target = match (remote, remotes.as_slice()) {
        (Some(r), _) if remotes.iter().any(|n| n == r) => r.to_string(),
        (Some(_), _) => return Err(refused(UNKNOWN_REMOTE)),
        (None, [only]) => only.clone(),
        (None, []) => return Err(refused(NO_REMOTE)),
        (None, _) => return Err(refused(PICK_REMOTE)),
    };
    let refspec = format!("HEAD:refs/heads/{branch}");
    let mut args = vec!["push", "--set-upstream"];
    args.extend(common);
    args.extend(["--end-of-options", &target, &refspec]);
    run_step(git, top, &args, None, LONG_STEP_TIME, true, cancel)
}

/// Fast-forwards the current branch to its upstream, whatever `pull.rebase` and `pull.ff` say.
pub fn pull(git: &Path, top: &Path, cancel: &StepCancel) -> Result<StepOutput, GitError> {
    let args = ["pull", "--no-rebase", "--ff-only"];
    run_step(git, top, &args, None, LONG_STEP_TIME, true, cancel)
}

/// Fetches the upstream's remote, or every remote without an upstream, writing no `FETCH_HEAD`.
pub fn fetch(git: &Path, top: &Path, cancel: &StepCancel) -> Result<StepOutput, GitError> {
    let upstream = match current_branch(git, top)? {
        Some(branch) => upstream_of(git, top, &branch)?,
        None => None,
    };
    match upstream {
        Some(up) => {
            let args = [
                "fetch",
                "--no-write-fetch-head",
                "--end-of-options",
                &up.remote,
            ];
            run_step(git, top, &args, None, LONG_STEP_TIME, true, cancel)
        }
        None => {
            let args = ["fetch", "--all", "--no-write-fetch-head"];
            run_step(git, top, &args, None, LONG_STEP_TIME, true, cancel)
        }
    }
}
