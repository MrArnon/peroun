use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Component, Path};

use crate::ensure::plain;
use crate::run::{
    GitError, Limits, Printed, run_git, run_git_allowing, run_git_fed, run_git_outside,
    run_git_prefix,
};

pub const MAX_CHANGED_FILES: usize = 2_000;
pub const MAX_DIFF_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_DIFF_LINES: usize = 20_000;
const BINARY_PROBE: usize = 8_000;
const ARGS_BUDGET: usize = 8_000;
/// With `--src-prefix=a/ --dst-prefix=b/ --no-relative`, the header reads the same whatever the
/// repository's diff settings, so a hunk's id does too.
pub(crate) const PINNED_PREFIXES: [&str; 4] = [
    "-c",
    "diff.noprefix=false",
    "-c",
    "diff.mnemonicPrefix=false",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
    TypeChanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: String,
    pub old_path: Option<String>,
    pub status: ChangeStatus,
    pub additions: Option<u32>,
    pub deletions: Option<u32>,
    pub binary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChangeList {
    pub repo: bool,
    pub files: Vec<ChangedFile>,
    pub ignored: Vec<String>,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub op: char,
    pub text: String,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// The first 16 hex of SHA-256 over the file header without its `index` line and the hunk's
    /// raw lines, as git printed them.
    pub id: String,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub header: String,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    pub path: String,
    pub status: ChangeStatus,
    pub binary: bool,
    pub too_large: bool,
    pub hunks: Vec<Hunk>,
}

struct Repo {
    prefix: String,
    base: String,
    off: Vec<String>,
}

impl Repo {
    /// `args` after the `-c` pairs that switch off every filter driver the config names.
    fn args<'a>(&'a self, args: &[&'a str]) -> Vec<&'a str> {
        let mut all: Vec<&str> = self.off.iter().map(String::as_str).collect();
        all.extend_from_slice(args);
        all
    }
}

struct Entry {
    path: String,
    old_path: Option<String>,
    status: ChangeStatus,
}

pub(crate) enum Untracked {
    Text(Vec<u8>),
    Binary,
    TooLarge,
    Unreadable,
}

/// What changed under `dir` against the last commit, or only `paths` when given. Requested paths
/// git ignores are named in `ignored` and never handed to status, diff or a file read.
pub fn changes(
    dir: &Path,
    git: &Path,
    paths: Option<&[String]>,
    limits: Limits,
) -> Result<ChangeList, GitError> {
    let asked = paths
        .map(|paths| {
            paths
                .iter()
                .map(|p| inside(dir, p))
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?;
    let Some(repo) = open_repo(dir, git, limits)? else {
        return Ok(ChangeList::default());
    };
    let mut list = ChangeList {
        repo: true,
        ..ChangeList::default()
    };
    let specs = match asked {
        None => vec![literal(".")],
        Some(asked) => {
            let flags = ignored_flags(dir, git, &asked, limits)?;
            let mut specs = Vec::new();
            for (rel, ignored) in asked.into_iter().zip(flags) {
                if ignored {
                    if !list.ignored.contains(&rel) {
                        list.ignored.push(rel);
                    }
                } else {
                    specs.push(literal(&rel));
                }
            }
            specs
        }
    };
    if specs.is_empty() {
        return Ok(list);
    }
    let mut entries = status(dir, git, &repo, &specs, true, limits)?;
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    entries.dedup_by(|a, b| a.path == b.path);
    if entries.len() > MAX_CHANGED_FILES {
        entries.truncate(MAX_CHANGED_FILES);
        list.truncated = true;
    }
    let counts = numstat(dir, git, &repo, &specs, limits)?;
    list.files = entries
        .into_iter()
        .map(|e| {
            let (additions, deletions, binary) = if e.status == ChangeStatus::Untracked {
                untracked_counts(&dir.join(&e.path))
            } else {
                counts.get(&e.path).copied().unwrap_or((None, None, false))
            };
            ChangedFile {
                path: e.path,
                old_path: e.old_path,
                status: e.status,
                additions,
                deletions,
                binary,
            }
        })
        .collect();
    Ok(list)
}

fn untracked_counts(path: &Path) -> (Option<u32>, Option<u32>, bool) {
    match read_untracked(path) {
        Untracked::Text(buf) => (Some(line_count(&buf)), Some(0), false),
        Untracked::Binary => (None, None, true),
        Untracked::TooLarge | Untracked::Unreadable => (None, None, false),
    }
}

fn line_count(buf: &[u8]) -> u32 {
    let ends = buf.iter().filter(|&&b| b == b'\n').count();
    let open = usize::from(buf.last().is_some_and(|&b| b != b'\n'));
    u32::try_from(ends + open).unwrap_or(u32::MAX)
}

/// One file's change against the last commit as hunks; an untracked file is one hunk of added
/// lines. A path git ignores is refused before anything reads it.
pub fn file_diff(dir: &Path, git: &Path, path: &str, limits: Limits) -> Result<FileDiff, GitError> {
    file_diff_context(dir, git, path, limits, 3)
}

pub(crate) fn file_diff_context(
    dir: &Path,
    git: &Path,
    path: &str,
    limits: Limits,
    context: usize,
) -> Result<FileDiff, GitError> {
    let rel = inside(dir, path)?;
    let Some(repo) = open_repo(dir, git, limits)? else {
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
    let mut entry = status(dir, git, &repo, &[literal(&rel)], true, limits)?
        .into_iter()
        .find(|e| e.path == rel);
    if entry
        .as_ref()
        .is_some_and(|e| e.status == ChangeStatus::Added)
    {
        let renamed = status(dir, git, &repo, &[literal(".")], false, limits)?
            .into_iter()
            .find(|e| e.path == rel);
        entry = renamed.or(entry);
    }
    let (status, old_path) =
        entry.map_or((ChangeStatus::Modified, None), |e| (e.status, e.old_path));
    let mut diff = FileDiff {
        path: rel.clone(),
        status,
        binary: false,
        too_large: false,
        hunks: Vec::new(),
    };
    if status == ChangeStatus::Untracked {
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
    let mut specs = vec![literal(&rel)];
    specs.extend(old_path.as_deref().map(literal));
    let unified = format!("-U{context}");
    let mut args = repo.args(&PINNED_PREFIXES);
    args.extend_from_slice(&[
        "diff",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        "--no-relative",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--ignore-submodules=dirty",
        "--submodule=short",
        unified.as_str(),
        "-M",
        repo.base.as_str(),
        "--",
    ]);
    args.extend(specs.iter().map(String::as_str));
    let capped = Limits {
        max_output: limits.max_output.min(MAX_DIFF_BYTES),
        ..limits
    };
    fill(&mut diff, run_git_prefix(git, dir, &args, capped)?);
    Ok(diff)
}

pub(crate) fn fill(diff: &mut FileDiff, printed: Printed) {
    let Printed::All(out) = printed else {
        diff.too_large = true;
        return;
    };
    let patch = String::from_utf8_lossy(&out);
    if patch
        .lines()
        .any(|l| l.starts_with("Binary files ") && l.trim_end().ends_with(" differ"))
    {
        diff.binary = true;
    } else if patch.matches('\n').count() > MAX_DIFF_LINES {
        diff.too_large = true;
    } else {
        diff.hunks = parse_patch(&patch);
        set_ids(&mut diff.hunks, &out);
    }
}

/// One file's raw diff cut into its header and its hunks, each hunk with its raw lines.
#[derive(Default)]
pub(crate) struct RawSplit {
    pub(crate) header: Vec<u8>,
    pub(crate) header_without_index: Vec<u8>,
    pub(crate) hunks: Vec<Vec<u8>>,
    pub(crate) files: usize,
}

pub(crate) fn split_raw(raw: &[u8]) -> RawSplit {
    let mut split = RawSplit::default();
    for line in raw.split_inclusive(|b| *b == b'\n') {
        let text = String::from_utf8_lossy(line);
        let text = text.trim_end_matches('\n').trim_end_matches('\r');
        if text.starts_with("diff --git ") {
            split.files += 1;
        }
        if hunk_header(text).is_some() {
            split.hunks.push(line.to_vec());
        } else if let Some(last) = split.hunks.last_mut() {
            last.extend_from_slice(line);
        } else {
            split.header.extend_from_slice(line);
            if !line.starts_with(b"index ") {
                split.header_without_index.extend_from_slice(line);
            }
        }
    }
    split
}

/// Each hunk's id from git's raw bytes; hunks are matched to the headers in order.
pub(crate) fn set_ids(hunks: &mut [Hunk], raw: &[u8]) {
    let split = split_raw(raw);
    for (hunk, part) in hunks.iter_mut().zip(split.hunks) {
        let mut bytes = split.header_without_index.clone();
        bytes.extend_from_slice(&part);
        hunk.id = short_id(&bytes);
    }
}

pub(crate) fn short_id(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The hunks of `b` against `a`, compared outside any repository: git runs from `dir` and looks
/// for none above it, with the Changes view's flags. Equal files give no hunks.
pub fn diff_no_index(
    git: &Path,
    dir: &Path,
    a: &Path,
    b: &Path,
    limits: Limits,
) -> Result<FileDiff, GitError> {
    let a = plain(a.to_path_buf());
    let b = plain(b.to_path_buf());
    let (Some(a_arg), Some(b_arg)) = (a.to_str(), b.to_str()) else {
        return Err(GitError::InvalidPath);
    };
    // The user's line-end conversion would hide a change between CRLF and LF files.
    let args = [
        "-c",
        "core.autocrlf=false",
        "-c",
        "core.attributesFile=",
        "diff",
        "--no-index",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "-U3",
        "--",
        a_arg,
        b_arg,
    ];
    let capped = Limits {
        max_output: limits.max_output.min(MAX_DIFF_BYTES),
        ..limits
    };
    let mut diff = FileDiff {
        path: b_arg.to_string(),
        status: ChangeStatus::Modified,
        binary: false,
        too_large: false,
        hunks: Vec::new(),
    };
    fill(&mut diff, run_git_outside(git, dir, &args, capped, &[1])?);
    // Two files outside any repository: no hunk step applies, so their hunks carry no id.
    for hunk in &mut diff.hunks {
        hunk.id.clear();
    }
    Ok(diff)
}

/// The file's lines as one hunk of additions, no hunk for an empty file, or `None` past
/// [`MAX_DIFF_LINES`].
pub(crate) fn added_hunk(text: &str) -> Option<Vec<Hunk>> {
    let body = text.strip_suffix('\n').unwrap_or(text);
    if text.is_empty() {
        return Some(Vec::new());
    }
    let lines: Vec<&str> = body.split('\n').collect();
    if lines.len() > MAX_DIFF_LINES {
        return None;
    }
    let count = u32::try_from(lines.len()).unwrap_or(u32::MAX);
    let header = if count == 1 {
        "@@ -0,0 +1 @@".to_string()
    } else {
        format!("@@ -0,0 +1,{count} @@")
    };
    let lines = (1..).zip(lines).map(|(n, l)| DiffLine {
        op: '+',
        text: l.strip_suffix('\r').unwrap_or(l).to_string(),
        old_no: None,
        new_no: Some(n),
    });
    let mut raw = format!("{header}\n").into_bytes();
    for line in body.split('\n') {
        raw.push(b'+');
        raw.extend_from_slice(line.as_bytes());
        raw.push(b'\n');
    }
    Some(vec![Hunk {
        id: short_id(&raw),
        old_start: 0,
        old_lines: 0,
        new_start: 1,
        new_lines: count,
        header,
        lines: lines.collect(),
    }])
}

struct Open {
    hunk: Hunk,
    old_left: u32,
    new_left: u32,
    old_no: u32,
    new_no: u32,
}

/// The hunks of a unified diff. Line ends lose a trailing `\r`, and `\ No newline` markers are
/// dropped; everything before the first hunk header is skipped.
pub fn parse_patch(patch: &str) -> Vec<Hunk> {
    let mut hunks = Vec::new();
    let mut open: Option<Open> = None;
    for raw in patch.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some((old_start, old_lines, new_start, new_lines)) = hunk_header(line) {
            hunks.extend(open.take().map(|o| o.hunk));
            open = Some(Open {
                hunk: Hunk {
                    id: String::new(),
                    old_start,
                    old_lines,
                    new_start,
                    new_lines,
                    header: line.to_string(),
                    lines: Vec::new(),
                },
                old_left: old_lines,
                new_left: new_lines,
                old_no: old_start,
                new_no: new_start,
            });
            continue;
        }
        let Some(o) = open.as_mut() else { continue };
        if line.starts_with('\\') {
            continue;
        }
        let (op, text) = match line.chars().next() {
            Some(op @ (' ' | '-' | '+')) => (op, &line[1..]),
            None => (' ', ""),
            Some(_) => {
                hunks.extend(open.take().map(|o| o.hunk));
                continue;
            }
        };
        let fits = match op {
            '+' => o.new_left > 0,
            '-' => o.old_left > 0,
            _ => o.old_left > 0 && o.new_left > 0,
        };
        if !fits {
            hunks.extend(open.take().map(|o| o.hunk));
            continue;
        }
        let (old_no, new_no) = match op {
            '+' => (None, Some(o.new_no)),
            '-' => (Some(o.old_no), None),
            _ => (Some(o.old_no), Some(o.new_no)),
        };
        if old_no.is_some() {
            o.old_left -= 1;
            o.old_no = o.old_no.saturating_add(1);
        }
        if new_no.is_some() {
            o.new_left -= 1;
            o.new_no = o.new_no.saturating_add(1);
        }
        o.hunk.lines.push(DiffLine {
            op,
            text: text.to_string(),
            old_no,
            new_no,
        });
    }
    hunks.extend(open.map(|o| o.hunk));
    set_ids(&mut hunks, patch.as_bytes());
    hunks
}

pub(crate) fn hunk_header(line: &str) -> Option<(u32, u32, u32, u32)> {
    let rest = line.strip_prefix("@@ -")?;
    let (ranges, _) = rest.split_once(" @@")?;
    let (old, new) = ranges.split_once(" +")?;
    let (old_start, old_lines) = range(old)?;
    let (new_start, new_lines) = range(new)?;
    Some((old_start, old_lines, new_start, new_lines))
}

fn range(text: &str) -> Option<(u32, u32)> {
    match text.split_once(',') {
        Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
        None => Some((text.parse().ok()?, 1)),
    }
}

pub(crate) fn literal(rel: &str) -> String {
    format!(":(literal){rel}")
}

/// `path` relative to `dir` with `/`, refused when it is absolute, climbs out once normalised,
/// or reaches outside `dir` through a symlink that exists.
pub(crate) fn inside(dir: &Path, path: &str) -> Result<String, GitError> {
    let mut parts: Vec<&str> = Vec::new();
    for component in Path::new(path).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop().ok_or(GitError::InvalidPath)?;
            }
            Component::Normal(part) => {
                let part = part.to_str().ok_or(GitError::InvalidPath)?;
                if cfg!(windows) && part.contains(':') {
                    return Err(GitError::InvalidPath);
                }
                parts.push(part);
            }
            Component::RootDir | Component::Prefix(_) => return Err(GitError::InvalidPath),
        }
    }
    if parts.is_empty() {
        return Err(GitError::InvalidPath);
    }
    let root = fs::canonicalize(dir).map_err(|_| GitError::InvalidPath)?;
    for cut in (1..=parts.len()).rev() {
        let probe = parts[..cut]
            .iter()
            .fold(root.clone(), |p, part| p.join(part));
        if fs::symlink_metadata(&probe).is_err() {
            continue;
        }
        let real = fs::canonicalize(&probe).map_err(|_| GitError::InvalidPath)?;
        if !real.starts_with(&root) {
            return Err(GitError::InvalidPath);
        }
        break;
    }
    Ok(parts.join("/"))
}

fn open_repo(dir: &Path, git: &Path, limits: Limits) -> Result<Option<Repo>, GitError> {
    let args = ["rev-parse", "--is-inside-work-tree", "--show-prefix"];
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
    let head = ["rev-parse", "--verify", "--quiet", "HEAD^{commit}"];
    let base = match run_git(git, dir, &head, limits) {
        Ok(out) => out,
        Err(GitError::Failed(_)) => {
            run_git(git, dir, &["hash-object", "-t", "tree", "--stdin"], limits)?
        }
        Err(e) => return Err(e),
    };
    let base = String::from_utf8_lossy(&base).trim().to_string();
    if base.is_empty() {
        return Err(GitError::Failed(
            "git named no base to compare with".to_string(),
        ));
    }
    let off = filters_off(dir, git, limits)?;
    Ok(Some(Repo { prefix, base, off }))
}

/// `-c` pairs that switch off every filter driver the repository's own config names, so status
/// and diff never run its clean or process programs. Drivers from the user's global or system
/// config (such as large-file storage) still apply. A driver whose name `-c` cannot carry is
/// refused.
pub(crate) fn filters_off(dir: &Path, git: &Path, limits: Limits) -> Result<Vec<String>, GitError> {
    let args = [
        "config",
        "-z",
        "--show-scope",
        "--name-only",
        "--get-regexp",
        r"^filter\..*\.(clean|smudge|process|required)$",
    ];
    let out = run_git_allowing(git, dir, &args, limits, &[1])?;
    let text = String::from_utf8_lossy(&out);
    let mut fields = text.split('\0');
    let mut drivers: Vec<&str> = Vec::new();
    while let (Some(scope), Some(key)) = (fields.next(), fields.next()) {
        if matches!(scope, "system" | "global" | "command") {
            continue;
        }
        let Some(name) = key
            .strip_prefix("filter.")
            .and_then(|rest| rest.rsplit_once('.'))
            .map(|(name, _)| name)
        else {
            continue;
        };
        if name.contains(['=', '\n', '\r']) {
            return Err(GitError::Failed(
                "a filter in the git config cannot be switched off".to_string(),
            ));
        }
        if !drivers.contains(&name) {
            drivers.push(name);
        }
    }
    let mut off = Vec::new();
    for name in drivers {
        for (var, value) in [
            ("clean", ""),
            ("smudge", ""),
            ("process", ""),
            ("required", "false"),
        ] {
            off.push("-c".to_string());
            off.push(format!("filter.{name}.{var}={value}"));
        }
    }
    Ok(off)
}

/// Groups `items` so each git call stays well inside the command-line limits of every system.
pub(crate) fn batches(items: &[String]) -> Vec<&[String]> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut size = 0;
    for (i, item) in items.iter().enumerate() {
        if i > start && size + item.len() > ARGS_BUDGET {
            out.push(&items[start..i]);
            start = i;
            size = 0;
        }
        size += item.len() + 1;
    }
    if start < items.len() {
        out.push(&items[start..]);
    }
    out
}

/// For each of `rels`, whether git ignores it. Paths go in on standard input and records come
/// back NUL-separated, so no name or ignore-file path can be misread; a leading `./` keeps a
/// name that starts with `:` from being read as pathspec magic.
pub(crate) fn ignored_flags(
    dir: &Path,
    git: &Path,
    rels: &[String],
    limits: Limits,
) -> Result<Vec<bool>, GitError> {
    let mut input = Vec::new();
    for rel in rels {
        input.extend_from_slice(b"./");
        input.extend_from_slice(rel.as_bytes());
        input.push(0);
    }
    let args = [
        "check-ignore",
        "--stdin",
        "-z",
        "--verbose",
        "--non-matching",
    ];
    let out = run_git_fed(git, dir, &args, input, limits, &[1])?;
    ignored_records(&out, rels.len())
}

// A missing record would read as "not ignored", so any count but one per path is a failure.
fn ignored_records(out: &[u8], count: usize) -> Result<Vec<bool>, GitError> {
    let text = String::from_utf8_lossy(out);
    let fields: Vec<&str> = text.split('\0').collect();
    let flags: Vec<bool> = fields
        .as_chunks::<4>()
        .0
        .iter()
        .map(|[_, _, pattern, _]| ignoring_pattern(pattern))
        .collect();
    if flags.len() != count {
        return Err(GitError::Failed(
            "git did not say which files it ignores".to_string(),
        ));
    }
    Ok(flags)
}

/// Whether the pattern `check-ignore --verbose` names ignores its path: empty for no match, and
/// a `!` pattern re-includes it.
fn ignoring_pattern(pattern: &str) -> bool {
    !pattern.is_empty() && !pattern.starts_with('!')
}

fn status(
    dir: &Path,
    git: &Path,
    repo: &Repo,
    specs: &[String],
    untracked: bool,
    limits: Limits,
) -> Result<Vec<Entry>, GitError> {
    let mode = if untracked {
        "--untracked-files=all"
    } else {
        "--untracked-files=no"
    };
    let mut entries = Vec::new();
    for batch in batches(specs) {
        let mut args = repo.args(&[
            "status",
            "--porcelain=v2",
            "-z",
            mode,
            // A dirty submodule would be examined by a child git that reads the submodule's config.
            "--ignore-submodules=dirty",
            "--",
        ]);
        args.extend(batch.iter().map(String::as_str));
        let out = run_git(git, dir, &args, limits)?;
        entries.extend(parse_status(&String::from_utf8_lossy(&out), &repo.prefix));
    }
    Ok(entries)
}

fn parse_status(text: &str, prefix: &str) -> Vec<Entry> {
    let relative = |p: &str| {
        p.strip_prefix(prefix)
            .map(|p| p.trim_end_matches('/').to_string())
    };
    let mut entries = Vec::new();
    let mut records = text.split('\0');
    while let Some(record) = records.next() {
        let (xy, path, old) = match record.as_bytes().first() {
            Some(b'1') => {
                field(record, 9).map_or((None, None, None), |p| (xy(record), Some(p), None))
            }
            Some(b'2') => {
                let old = records.next();
                field(record, 10).map_or((None, None, None), |p| (xy(record), Some(p), old))
            }
            Some(b'u') => {
                field(record, 11).map_or((None, None, None), |p| (Some("MM"), Some(p), None))
            }
            Some(b'?') => (Some("??"), record.get(2..), None),
            _ => continue,
        };
        let (Some(xy), Some(path)) = (xy, path.and_then(relative)) else {
            continue;
        };
        if path.is_empty() {
            continue;
        }
        let old_path = old.and_then(relative);
        if xy.starts_with('R') && xy.ends_with('D') && old.is_some() {
            if let Some(path) = old_path.filter(|p| !p.is_empty()) {
                entries.push(Entry {
                    path,
                    old_path: None,
                    status: ChangeStatus::Deleted,
                });
            }
            continue;
        }
        let Some(status) = status_of(xy, old_path.is_some()) else {
            continue;
        };
        entries.push(Entry {
            path,
            old_path: old_path.filter(|_| status == ChangeStatus::Renamed),
            status,
        });
    }
    entries
}

/// The last of `count` space-separated fields, which is the path and may hold spaces.
fn field(record: &str, count: usize) -> Option<&str> {
    record.splitn(count, ' ').nth(count - 1)
}

fn xy(record: &str) -> Option<&str> {
    record.split(' ').nth(1).filter(|xy| xy.len() == 2)
}

fn status_of(xy: &str, has_old: bool) -> Option<ChangeStatus> {
    let mut chars = xy.chars();
    let (x, y) = (chars.next()?, chars.next()?);
    Some(match (x, y) {
        ('?', _) => ChangeStatus::Untracked,
        ('A', 'D') => return None,
        ('D', _) | (_, 'D') => ChangeStatus::Deleted,
        ('R', _) if has_old => ChangeStatus::Renamed,
        ('A' | 'C' | 'R', _) => ChangeStatus::Added,
        ('T', _) | (_, 'T') => ChangeStatus::TypeChanged,
        _ => ChangeStatus::Modified,
    })
}

type Counts = (Option<u32>, Option<u32>, bool);

fn numstat(
    dir: &Path,
    git: &Path,
    repo: &Repo,
    specs: &[String],
    limits: Limits,
) -> Result<HashMap<String, Counts>, GitError> {
    let mut counts = HashMap::new();
    for batch in batches(specs) {
        let mut args = repo.args(&[
            "diff",
            "--numstat",
            "-z",
            "-M",
            "--relative",
            "--no-ext-diff",
            "--no-textconv",
            "--ignore-submodules=dirty",
            "--submodule=short",
            repo.base.as_str(),
            "--",
        ]);
        args.extend(batch.iter().map(String::as_str));
        let out = run_git(git, dir, &args, limits)?;
        let text = String::from_utf8_lossy(&out);
        let mut records = text.split('\0');
        while let Some(record) = records.next() {
            let mut fields = record.splitn(3, '\t');
            let (Some(added), Some(deleted), Some(path)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let path = if path.is_empty() {
                records.next();
                records.next().unwrap_or_default()
            } else {
                path
            };
            let binary = added == "-" || deleted == "-";
            counts.insert(
                path.to_string(),
                (added.parse().ok(), deleted.parse().ok(), binary),
            );
        }
    }
    Ok(counts)
}

/// An untracked file's bytes when it is a regular text file of at most [`MAX_DIFF_BYTES`], or a
/// symlink's target as git records it. The type is checked first, without following a link, so a
/// pipe, a device or a link's target is never opened.
pub(crate) fn read_untracked(path: &Path) -> Untracked {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Untracked::Unreadable;
    };
    if meta.file_type().is_symlink() {
        return match fs::read_link(path) {
            Ok(target) => Untracked::Text(link_text(&target)),
            Err(_) => Untracked::Unreadable,
        };
    }
    if !meta.is_file() {
        return Untracked::Unreadable;
    }
    let Ok(file) = open_checked(path, &meta) else {
        return Untracked::Unreadable;
    };
    let big = usize::try_from(meta.len()).map_or(true, |len| len > MAX_DIFF_BYTES);
    let cap = if big {
        BINARY_PROBE
    } else {
        MAX_DIFF_BYTES + 1
    };
    let mut buf = Vec::new();
    if file.take(cap as u64).read_to_end(&mut buf).is_err() {
        return Untracked::Unreadable;
    }
    if buf[..buf.len().min(BINARY_PROBE)].contains(&0) {
        Untracked::Binary
    } else if big || buf.len() > MAX_DIFF_BYTES {
        Untracked::TooLarge
    } else {
        Untracked::Text(buf)
    }
}

/// Opens `path` and refuses it unless it is still the regular file `before` described, in case it
/// was swapped for a link after its type was checked.
fn open_checked(path: &Path, before: &fs::Metadata) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path)?;
    let after = file.metadata()?;
    if after.is_file() && same_file(before, &after) {
        Ok(file)
    } else {
        Err(std::io::Error::other(
            "the file changed while it was opened",
        ))
    }
}

#[cfg(unix)]
fn same_file(before: &fs::Metadata, after: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    before.dev() == after.dev() && before.ino() == after.ino()
}

#[cfg(not(unix))]
fn same_file(_before: &fs::Metadata, _after: &fs::Metadata) -> bool {
    true
}

fn link_text(target: &Path) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        target.as_os_str().as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        target.to_string_lossy().replace('\\', "/").into_bytes()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn open_refuses_a_file_swapped_for_a_link() {
        let tmp = tempfile::TempDir::new().unwrap();
        let target = tmp.path().join("target.txt");
        fs::write(&target, "FAKE_SECRET=not-a-real-value\n").unwrap();
        let checked = tmp.path().join("checked.txt");
        fs::write(&checked, "plain\n").unwrap();
        let before = fs::symlink_metadata(&checked).unwrap();
        fs::remove_file(&checked).unwrap();
        std::os::unix::fs::symlink(&target, &checked).unwrap();
        assert!(open_checked(&checked, &before).is_err());
        let target_meta = fs::symlink_metadata(&target).unwrap();
        assert!(open_checked(&target, &target_meta).is_ok());
    }
}

#[cfg(test)]
mod ignore_tests {
    use super::*;

    #[test]
    fn missing_ignore_records_fail_closed() {
        let two = b".gitignore\x002\x00secret.txt\x00./secret.txt\x00\x00\x00\x00./plain.txt\x00";
        assert_eq!(ignored_records(two, 2).unwrap(), [true, false]);
        assert!(matches!(ignored_records(two, 3), Err(GitError::Failed(_))));
        assert!(matches!(ignored_records(b"", 1), Err(GitError::Failed(_))));
        let one = b".gitignore\x002\x00secret.txt\x00./secret.txt\x00";
        assert!(matches!(ignored_records(one, 2), Err(GitError::Failed(_))));
        assert_eq!(ignored_records(b"", 0).unwrap(), Vec::<bool>::new());
    }
}
