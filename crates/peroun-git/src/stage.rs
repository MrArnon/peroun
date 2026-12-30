//! Staging, unstaging and restoring paths, and one hunk's patch.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::changes::{RawSplit, batches, ignored_flags, literal, short_id, split_raw};
use crate::run::{DEFAULT_LIMITS, GitError, run_git};
use crate::status::{Side, StatusMark, entry_at, side_diff_raw};
use crate::step::{STEP_TIME, StepCancel, StepOutput, run_step};
use crate::{MAX_DIFF_LINES, StatusEntry};

pub const MAX_STEP_PATHS: usize = 2_000;

const PATH_STEP: [&str; 3] = ["--literal-pathspecs", "-c", "submodule.recurse=false"];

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

/// What the index says of a path a step is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PathFacts {
    /// The index has an entry for the path itself.
    pub tracked: bool,
    /// The index has entries below the path, as below a folder.
    pub below: bool,
    pub submodule: bool,
    pub link: bool,
    pub conflicted: bool,
    pub ignored: bool,
}

fn path_step(
    git: &Path,
    top: &Path,
    command: &[&str],
    paths: &[String],
    cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    // An empty list from standard input would mean every path, and a NUL would split one.
    if paths.is_empty() || paths.iter().any(|p| p.contains('\0')) {
        return Err(GitError::Failed("no usable paths were given".to_string()));
    }
    let mut args: Vec<&str> = PATH_STEP.to_vec();
    args.extend_from_slice(command);
    // On standard input, since a Windows command line holds at most 32,767 characters.
    args.extend(["--pathspec-from-file=-", "--pathspec-file-nul"]);
    let mut input = Vec::with_capacity(paths.iter().map(|p| p.len() + 1).sum());
    for path in paths {
        input.extend_from_slice(path.as_bytes());
        input.push(0);
    }
    run_step(git, top, &args, Some(&input), STEP_TIME, false, cancel)
}

pub fn add(
    git: &Path,
    top: &Path,
    paths: &[String],
    cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    path_step(git, top, &["add", "-A"], paths, cancel)
}

pub fn restore_staged(
    git: &Path,
    top: &Path,
    paths: &[String],
    cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    path_step(git, top, &["restore", "--staged"], paths, cancel)
}

pub fn rm_cached(
    git: &Path,
    top: &Path,
    paths: &[String],
    cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    path_step(git, top, &["rm", "--cached", "-q"], paths, cancel)
}

pub fn restore_worktree(
    git: &Path,
    top: &Path,
    paths: &[String],
    cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    path_step(git, top, &["restore", "--worktree"], paths, cancel)
}
/// Applies `patch` from standard input in the top folder: to the index, back out of it, or back
/// out of the work tree.
pub fn apply(
    git: &Path,
    top: &Path,
    patch: &[u8],
    to: ApplyTo,
    cancel: &StepCancel,
) -> Result<StepOutput, GitError> {
    let mut args = vec!["apply"];
    match to {
        ApplyTo::Index => args.push("--cached"),
        ApplyTo::IndexReverse => args.extend(["--cached", "-R"]),
        ApplyTo::WorktreeReverse => args.push("-R"),
    }
    args.extend(["--whitespace=nowarn", "-"]);
    run_step(git, top, &args, Some(patch), STEP_TIME, false, cancel)
}

/// The repository's top folder as git names it.
pub fn top_folder(git: &Path, dir: &Path) -> Result<PathBuf, GitError> {
    let out = run_git(git, dir, &["rev-parse", "--show-toplevel"], DEFAULT_LIMITS)?;
    let text = String::from_utf8_lossy(&out);
    let line = text
        .lines()
        .next()
        .unwrap_or_default()
        .trim_end_matches('\r');
    if line.is_empty() {
        return Err(GitError::Failed(
            "the folder is not a git repository".to_string(),
        ));
    }
    Ok(PathBuf::from(line))
}

/// Whether the repository has a commit yet.
pub fn has_head(git: &Path, top: &Path) -> Result<bool, GitError> {
    let args = ["rev-parse", "--verify", "--quiet", "HEAD^{commit}"];
    match run_git(git, top, &args, DEFAULT_LIMITS) {
        Ok(_) => Ok(true),
        Err(GitError::Failed(_)) => Ok(false),
        Err(e) => Err(e),
    }
}

/// The index's facts for each of `paths` (relative to `top`, with `/`).
pub fn path_facts(git: &Path, top: &Path, paths: &[String]) -> Result<Vec<PathFacts>, GitError> {
    let mut facts = vec![PathFacts::default(); paths.len()];
    let mut at: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, path) in paths.iter().enumerate() {
        at.entry(path.as_str()).or_default().push(i);
    }
    for batch in batches(paths) {
        let mut args = vec!["ls-files".to_string(), "--stage".into(), "-z".into()];
        args.push("--".into());
        args.extend(batch.iter().map(|p| literal(p)));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = run_git(git, top, &args, DEFAULT_LIMITS)?;
        for record in String::from_utf8_lossy(&out).split('\0') {
            let Some((meta, name)) = record.split_once('\t') else {
                continue;
            };
            let mut meta = meta.split(' ');
            let mode = meta.next().unwrap_or_default();
            let stage = meta.nth(1).unwrap_or("0");
            for &i in at.get(name).into_iter().flatten() {
                let fact = &mut facts[i];
                fact.tracked = true;
                fact.submodule |= mode == "160000";
                fact.link |= mode == "120000";
                fact.conflicted |= stage != "0";
            }
            for (cut, _) in name.match_indices('/') {
                for &i in at.get(&name[..cut]).into_iter().flatten() {
                    facts[i].below = true;
                }
            }
        }
    }
    let ignored = ignored_flags(top, git, paths, DEFAULT_LIMITS)?;
    for (fact, ignored) in facts.iter_mut().zip(ignored) {
        fact.ignored = ignored;
    }
    Ok(facts)
}
/// Hunk `index` of `path`'s diff on `side` as git prints it now, with its file header: the bytes
/// a hunk step applies, given only while their id is still `hunk_id`.
pub fn hunk_patch(
    git: &Path,
    top: &Path,
    path: &str,
    side: Side,
    index: usize,
    hunk_id: &str,
) -> Result<Vec<u8>, HunkRefusal> {
    let entry = entry_at(top, git, path).map_err(|_| HunkRefusal::NotFound)?;
    if entry.as_ref().is_some_and(|e| not_plain_entry(e, side)) {
        return Err(HunkRefusal::NotPlain);
    }
    let raw = match side_diff_raw(git, top, path, side) {
        Ok(raw) => raw,
        Err(GitError::TooLarge) => return Err(HunkRefusal::NotPlain),
        Err(_) => return Err(HunkRefusal::NotFound),
    };
    let patch = split_raw(&raw);
    if not_plain_patch(&patch) || raw.split(|b| *b == b'\n').count() > MAX_DIFF_LINES {
        return Err(HunkRefusal::NotPlain);
    }
    let part = patch.hunks.get(index).ok_or(HunkRefusal::NotFound)?;
    let mut checked = patch.header_without_index.clone();
    checked.extend_from_slice(part);
    if short_id(&checked) != hunk_id {
        return Err(HunkRefusal::Changed);
    }
    let mut bytes = patch.header;
    bytes.extend_from_slice(part);
    Ok(bytes)
}

fn not_plain_entry(entry: &StatusEntry, side: Side) -> bool {
    let mark = match side {
        Side::Staged => entry.staged,
        Side::Unstaged => entry.unstaged,
    };
    entry.untracked
        || entry.ignored
        || entry.conflicted
        || matches!(mark, Some(StatusMark::Renamed | StatusMark::TypeChanged))
}

fn not_plain_patch(split: &RawSplit) -> bool {
    split.files > 1
        || String::from_utf8_lossy(&split.header)
            .lines()
            .any(|l| not_plain_header(l.trim_end_matches('\r')))
}

fn not_plain_header(line: &str) -> bool {
    const REFUSED: [&str; 9] = [
        "old mode ",
        "new mode ",
        "rename from ",
        "rename to ",
        "copy from ",
        "copy to ",
        "similarity index ",
        "Binary files ",
        "GIT binary patch",
    ];
    let special = |mode: &str| matches!(mode.trim(), "120000" | "160000");
    REFUSED.iter().any(|p| line.starts_with(p))
        || line
            .strip_prefix("new file mode ")
            .or_else(|| line.strip_prefix("deleted file mode "))
            .is_some_and(special)
        || line
            .strip_prefix("index ")
            .and_then(|rest| rest.split(' ').nth(1))
            .is_some_and(special)
}
