use std::path::Path;

use crate::changes::{
    ChangeStatus, MAX_DIFF_BYTES, PINNED_PREFIXES, Untracked, added_hunk, fill, filters_off,
    ignored_flags, inside, literal, read_untracked,
};
use crate::run::{DEFAULT_LIMITS, Printed, run_git, run_git_prefix};
use crate::{FileDiff, GitError, Limits};

pub const MAX_STATUS_ENTRIES: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusMark {
    Added,
    Modified,
    Deleted,
    Renamed,
    TypeChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Staged,
    Unstaged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusEntry {
    pub path: String,
    pub old_path: Option<String>,
    pub staged: Option<StatusMark>,
    pub unstaged: Option<StatusMark>,
    pub untracked: bool,
    pub ignored: bool,
    pub conflicted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    pub repo: bool,
    pub branch: Option<String>,
    pub entries: Vec<StatusEntry>,
    pub truncated: bool,
}

struct Repo {
    prefix: String,
    // `dir` to the top folder, as git spells it ("../../", or empty at the top).
    cdup: String,
    off: Vec<String>,
}

/// Each changed, untracked and ignored path under `dir` with its staged and not-staged marks.
/// Git lists tracked changes and conflicts before untracked and ignored paths, so a cut past
/// [`MAX_STATUS_ENTRIES`] only drops the latter.
pub fn status(dir: &Path, git: &Path, limits: Limits) -> Result<Status, GitError> {
    let Some(repo) = open(dir, git, limits)? else {
        return Ok(Status::default());
    };
    read(
        dir,
        git,
        &repo,
        &["--untracked-files=all", "--ignored=matching"],
        ":(literal).",
        limits,
    )
}

fn open(dir: &Path, git: &Path, limits: Limits) -> Result<Option<Repo>, GitError> {
    let args = [
        "rev-parse",
        "--is-inside-work-tree",
        "--show-prefix",
        "--show-cdup",
    ];
    let out = match run_git(git, dir, &args, limits) {
        Ok(out) => out,
        Err(GitError::Failed(_)) => return Ok(None),
        Err(e) => return Err(e),
    };
    let text = String::from_utf8_lossy(&out);
    let mut lines = text.split('\n').map(|l| l.trim_end_matches('\r'));
    if lines.next() != Some("true") {
        return Ok(None);
    }
    let prefix = lines.next().unwrap_or_default().to_string();
    let cdup = lines.next().unwrap_or_default().to_string();
    let off = filters_off(dir, git, limits)?;
    Ok(Some(Repo { prefix, cdup, off }))
}

fn read(
    dir: &Path,
    git: &Path,
    repo: &Repo,
    modes: &[&str],
    spec: &str,
    limits: Limits,
) -> Result<Status, GitError> {
    let mut args: Vec<&str> = repo.off.iter().map(String::as_str).collect();
    args.extend_from_slice(&[
        "status",
        "--porcelain=v2",
        "-z",
        "--branch",
        "--find-renames",
    ]);
    args.extend_from_slice(modes);
    // A dirty submodule would be examined by a child git that reads the submodule's config.
    args.extend_from_slice(&["--ignore-submodules=dirty", "--", spec]);
    let (out, cut) = match run_git_prefix(git, dir, &args, limits)? {
        Printed::All(out) => (out, false),
        Printed::Prefix(out) => (out, true),
    };
    let mut got = parse(&String::from_utf8_lossy(&out), &repo.prefix);
    got.truncated |= cut;
    Ok(got)
}

fn parse(text: &str, prefix: &str) -> Status {
    let mut got = Status {
        repo: true,
        ..Status::default()
    };
    let mut oid = "";
    let mut records = text.split('\0').collect::<Vec<_>>();
    // The last field is empty after a whole answer and unfinished after a cut one.
    records.pop();
    let mut records = records.into_iter();
    while let Some(record) = records.next() {
        if let Some(header) = record.strip_prefix("# ") {
            if let Some(o) = header.strip_prefix("branch.oid ") {
                oid = o;
            } else if let Some(head) = header.strip_prefix("branch.head ") {
                got.branch = Some(if head == "(detached)" {
                    format!("detached at {}", oid.get(..7).unwrap_or(oid))
                } else {
                    head.to_string()
                });
            }
            continue;
        }
        let old = if record.starts_with("2 ") {
            match records.next() {
                Some(old) => Some(old),
                None => {
                    got.truncated = true;
                    break;
                }
            }
        } else {
            None
        };
        let Some(entry) = entry(record, old, prefix) else {
            continue;
        };
        if got.entries.len() == MAX_STATUS_ENTRIES {
            got.truncated = true;
            break;
        }
        got.entries.push(entry);
    }
    got
}

/// One porcelain v2 record as an entry relative to the folder, or `None` for a record of a
/// path outside it. A rename out of the folder leaves its old path as a staged deletion.
fn entry<'a>(record: &'a str, old: Option<&'a str>, prefix: &str) -> Option<StatusEntry> {
    let relative = |p: &'a str| p.strip_prefix(prefix).filter(|p| !p.is_empty());
    let mut e = StatusEntry {
        path: String::new(),
        old_path: None,
        staged: None,
        unstaged: None,
        untracked: false,
        ignored: false,
        conflicted: false,
    };
    let path = match record.as_bytes().first()? {
        b'1' => field(record, 9)?,
        b'2' => field(record, 10)?,
        b'u' => field(record, 11)?,
        b'?' => record.get(2..)?,
        b'!' => record.get(2..)?,
        _ => return None,
    };
    match record.as_bytes()[0] {
        b'1' | b'2' => {
            let xy = record.split(' ').nth(1).filter(|xy| xy.len() == 2)?;
            let mut chars = xy.chars();
            e.staged = chars.next().and_then(mark);
            e.unstaged = chars.next().and_then(mark);
        }
        b'u' => {
            e.conflicted = true;
            e.staged = Some(StatusMark::Modified);
            e.unstaged = Some(StatusMark::Modified);
        }
        b'?' => e.untracked = true,
        _ => e.ignored = true,
    }
    let old = old.and_then(relative);
    let Some(path) = relative(path) else {
        let old = old.filter(|_| e.staged == Some(StatusMark::Renamed))?;
        e.path = old.to_string();
        e.staged = Some(StatusMark::Deleted);
        e.unstaged = None;
        return Some(e);
    };
    e.path = path.to_string();
    if [e.staged, e.unstaged].contains(&Some(StatusMark::Renamed)) {
        match old {
            Some(old) => e.old_path = Some(old.to_string()),
            // Renamed from outside the folder: here it is a new file.
            None => {
                for m in [&mut e.staged, &mut e.unstaged] {
                    if *m == Some(StatusMark::Renamed) {
                        *m = Some(StatusMark::Added);
                    }
                }
            }
        }
    }
    Some(e)
}

/// The last of `count` space-separated fields, which is the path and may hold spaces.
fn field(record: &str, count: usize) -> Option<&str> {
    record.splitn(count, ' ').nth(count - 1)
}

fn mark(c: char) -> Option<StatusMark> {
    match c {
        'A' | 'C' => Some(StatusMark::Added),
        'M' => Some(StatusMark::Modified),
        'D' => Some(StatusMark::Deleted),
        'R' => Some(StatusMark::Renamed),
        'T' => Some(StatusMark::TypeChanged),
        _ => None,
    }
}

/// One file's staged change (the index against the last commit) or its change not staged (the
/// work tree against the index, an untracked file as all added). A path git ignores is refused
/// before anything reads it.
pub fn file_diff_side(
    dir: &Path,
    git: &Path,
    path: &str,
    side: Side,
    limits: Limits,
) -> Result<FileDiff, GitError> {
    let rel = inside(dir, path)?;
    let Some(repo) = open(dir, git, limits)? else {
        return Err(GitError::Failed(
            "the folder is not a git repository".to_string(),
        ));
    };
    if ignored_flags(dir, git, std::slice::from_ref(&rel), limits)?
        .first()
        .copied()
        .unwrap_or(false)
    {
        return Err(GitError::Ignored);
    }
    let entry = lookup(dir, git, &repo, &rel, limits)?;
    let mark = entry.as_ref().and_then(|e| match side {
        Side::Staged => e.staged,
        Side::Unstaged => e.unstaged,
    });
    let mut diff = FileDiff {
        path: rel.clone(),
        status: change_status(mark),
        binary: false,
        too_large: false,
        hunks: Vec::new(),
    };
    if side == Side::Unstaged && entry.as_ref().is_some_and(|e| e.untracked) {
        diff.status = ChangeStatus::Untracked;
        match read_untracked(&dir.join(&rel)) {
            Untracked::Text(buf) => match added_hunk(&String::from_utf8_lossy(&buf)) {
                Some(hunks) => diff.hunks = hunks,
                None => diff.too_large = true,
            },
            Untracked::Binary => diff.binary = true,
            Untracked::TooLarge => diff.too_large = true,
            Untracked::Unreadable => {
                return Err(GitError::Failed("the file could not be read".to_string()));
            }
        }
        return Ok(diff);
    }
    let top_rel = |p: &str| literal(&format!("{}{p}", repo.prefix));
    let mut specs = vec![top_rel(&rel)];
    if mark == Some(StatusMark::Renamed) {
        specs.extend(entry.and_then(|e| e.old_path).as_deref().map(top_rel));
    }
    let top = dir.join(&repo.cdup);
    fill(
        &mut diff,
        side_diff_printed(git, &top, &repo.off, &specs, side, diff_limits(limits))?,
    );
    Ok(diff)
}

/// One side's diff of `path` (relative to `top`, the repository's top folder) as git printed it,
/// with its prefixes pinned: the bytes a hunk's id is computed from and a hunk step applies.
pub fn side_diff_raw(git: &Path, top: &Path, path: &str, side: Side) -> Result<Vec<u8>, GitError> {
    let off = filters_off(top, git, DEFAULT_LIMITS)?;
    let specs = [literal(path)];
    match side_diff_printed(git, top, &off, &specs, side, diff_limits(DEFAULT_LIMITS))? {
        Printed::All(out) => Ok(out),
        Printed::Prefix(_) => Err(GitError::TooLarge),
    }
}

fn diff_limits(limits: Limits) -> Limits {
    Limits {
        max_output: limits.max_output.min(MAX_DIFF_BYTES),
        ..limits
    }
}

fn side_diff_printed(
    git: &Path,
    top: &Path,
    off: &[String],
    specs: &[String],
    side: Side,
    limits: Limits,
) -> Result<Printed, GitError> {
    let mut args: Vec<&str> = off.iter().map(String::as_str).collect();
    args.extend_from_slice(&PINNED_PREFIXES);
    args.push("diff");
    if side == Side::Staged {
        args.push("--cached");
    }
    args.extend_from_slice(&[
        "--src-prefix=a/",
        "--dst-prefix=b/",
        "--no-relative",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--ignore-submodules=dirty",
        "--submodule=short",
        "-U3",
        "-M",
        "--",
    ]);
    args.extend(specs.iter().map(String::as_str));
    run_git_prefix(git, top, &args, limits)
}

/// The path's own entry; a path added in the index is looked up again among every tracked change,
/// where git can pair it with the path it was renamed from.
fn lookup(
    dir: &Path,
    git: &Path,
    repo: &Repo,
    rel: &str,
    limits: Limits,
) -> Result<Option<StatusEntry>, GitError> {
    let own = ["--untracked-files=all", "--ignored=no"];
    let found = |got: Status| got.entries.into_iter().find(|e| e.path == rel);
    let entry = found(read(dir, git, repo, &own, &literal(rel), limits)?);
    if entry
        .as_ref()
        .is_some_and(|e| e.staged == Some(StatusMark::Added))
    {
        let tracked = ["--untracked-files=no", "--ignored=no"];
        let renamed = found(read(dir, git, repo, &tracked, ":(literal).", limits)?);
        return Ok(renamed.or(entry));
    }
    Ok(entry)
}

/// The status entry of `rel` (relative to `top`), a rename paired with its old path.
pub(crate) fn entry_at(top: &Path, git: &Path, rel: &str) -> Result<Option<StatusEntry>, GitError> {
    match open(top, git, DEFAULT_LIMITS)? {
        Some(repo) => lookup(top, git, &repo, rel, DEFAULT_LIMITS),
        None => Ok(None),
    }
}

fn change_status(mark: Option<StatusMark>) -> ChangeStatus {
    match mark {
        Some(StatusMark::Added) => ChangeStatus::Added,
        Some(StatusMark::Deleted) => ChangeStatus::Deleted,
        Some(StatusMark::Renamed) => ChangeStatus::Renamed,
        Some(StatusMark::TypeChanged) => ChangeStatus::TypeChanged,
        Some(StatusMark::Modified) | None => ChangeStatus::Modified,
    }
}
