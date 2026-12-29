//! Staging, unstaging and restoring paths, and one hunk's patch.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::changes::{batches, hunk_header, ignored_flags, literal, short_id};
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
    let mut args: Vec<&str> = PATH_STEP.to_vec();
    args.extend_from_slice(command);
    args.push("--");
    args.extend(paths.iter().map(String::as_str));
    run_step(git, top, &args, None, STEP_TIME, false, cancel)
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
    let patch = Split::of(&raw);
    if patch.not_plain || raw.split(|b| *b == b'\n').count() > MAX_DIFF_LINES {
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

/// One file's raw diff cut into its header and its hunks, each hunk with its raw lines.
struct Split {
    header: Vec<u8>,
    header_without_index: Vec<u8>,
    hunks: Vec<Vec<u8>>,
    not_plain: bool,
}

impl Split {
    fn of(raw: &[u8]) -> Split {
        let mut split = Split {
            header: Vec::new(),
            header_without_index: Vec::new(),
            hunks: Vec::new(),
            not_plain: false,
        };
        let mut files = 0;
        for line in raw.split_inclusive(|b| *b == b'\n') {
            let text = String::from_utf8_lossy(line);
            let text = text.trim_end_matches('\n').trim_end_matches('\r');
            if hunk_header(text).is_some() {
                split.hunks.push(line.to_vec());
            } else if text.starts_with("diff --git ") {
                files += 1;
                split.not_plain |= files > 1;
                split.header.extend_from_slice(line);
                split.header_without_index.extend_from_slice(line);
            } else if let Some(last) = split.hunks.last_mut() {
                last.extend_from_slice(line);
            } else {
                split.not_plain |= not_plain_header(text);
                split.header.extend_from_slice(line);
                if !line.starts_with(b"index ") {
                    split.header_without_index.extend_from_slice(line);
                }
            }
        }
        split
    }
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
