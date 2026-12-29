//! Source control steps from the Changes view: the known-folder checks, the questions, the Trash
//! and the failure codes over `peroun-git`'s steps.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use peroun_config::mask::mask_words;
use peroun_edit::files::{FileError, SystemTrash, Trash};
use peroun_git::branch::{self, BranchList};
use peroun_git::commit::{self, COMMIT_MESSAGE_MAX};
use peroun_git::stage::{self, ApplyTo, HunkRefusal, MAX_STEP_PATHS, PathFacts};
use peroun_git::state::{self, Operation, RepoState};
use peroun_git::step::{
    HookStep, LONG_STEP_TIME, STEP_TIME, StepCancel, StepOutput, hooks_present, lock_path,
};
use peroun_git::{GitError, Side, sync};
use serde::Serialize;
use tauri::AppHandle;

use crate::changes::{git_error_message, with_git};
use crate::editor::consent::{EditConsent, NativeConsent};
use crate::known_folder::{check_known, known_folders};
use crate::viewer::read::plain_path;

pub const BUSY: &str = "Git is busy in this repository; try again";
const FOLDERS: &str = "Stage or discard folders file by file from the list";
const SMALLER: &str = "Stage these in smaller groups";
const SUBMODULE: &str = "Discard a submodule's changes inside it";
const CHANGED: &str = "This file changed since it was shown; look again";
const FILE_ACTIONS: &str = "Use the file's own actions";
const LINK_REFUSED: &str = "Peroun cannot move this link to the Trash here";
const NO_TRASH: &str = "This system has no Trash here; Peroun does not delete files outright";
const CONFLICT: &str = "A file with a conflict cannot be discarded; resolve it first";
const INSIDE_GIT: &str = "Git steps do not run inside .git";
const OUTSIDE: &str = "This path is outside the folder";
const NO_PATHS: &str = "No files were given";
const MAX_COPY_NUMBER: u32 = 100;
const NO_MESSAGE: &str = "Write a commit message";
const NO_AMEND: &str = "There is no commit to amend yet";
const SIGN_IN: &str = "Git needs to sign in to this remote; sign in once from a terminal so \
                       git's credential helper keeps it. Peroun never asks for passwords.";
const REJECTED: &str = "The remote has commits this branch does not; pull first. After amending \
                        a pushed commit, push from a terminal";
const DIVERGED: &str =
    "Your branch and its upstream have both moved; pull in a terminal to merge or rebase";
const SIGN_IN_LINES: [&str; 6] = [
    "could not read Username",
    "could not read Password",
    "terminal prompts disabled",
    "Permission denied (publickey)",
    "Host key verification failed",
    "/dev/tty",
];
// Git's own failures, which a hook that existed did not cause.
const NOT_HOOK_LINES: [&str; 6] = [
    "nothing to commit",
    "no changes added to commit",
    "Aborting commit due to empty commit message",
    "would be overwritten by",
    "[rejected]",
    "[remote rejected]",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GitStep {
    Done {
        summary: Option<String>,
        output: String,
    },
    Failed {
        code: FailCode,
        reason: String,
        hook: Option<String>,
        output: String,
    },
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FailCode {
    SignIn,
    Diverged,
    Rejected,
    Hook,
    Busy,
    Timeout,
    Changed,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HunkStep {
    Stage,
    Unstage,
    Discard,
}

pub struct StepDeps<'a> {
    pub known: &'a [PathBuf],
    pub git: &'a Path,
    pub consent: &'a dyn EditConsent,
    pub trash: &'a dyn Trash,
    pub cancel: &'a StepCancel,
}

static RUNNING: LazyLock<Mutex<HashSet<PathBuf>>> = LazyLock::new(Mutex::default);
static STEPS: LazyLock<Mutex<HashMap<String, StepCancel>>> = LazyLock::new(Mutex::default);

/// The one step running in a repository's top folder; dropping it lets the next one in.
pub struct Running(PathBuf);

impl Running {
    pub fn hold(top: &Path) -> Option<Running> {
        let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        running
            .insert(top.to_path_buf())
            .then(|| Running(top.to_path_buf()))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        running.remove(&self.0);
    }
}

/// A step `git_step_cancel` can stop by its id while it runs.
pub struct NamedStep {
    id: String,
    pub cancel: StepCancel,
}

impl NamedStep {
    pub fn new(id: &str) -> NamedStep {
        let cancel = StepCancel::default();
        let mut steps = STEPS.lock().unwrap_or_else(|e| e.into_inner());
        steps.insert(id.to_string(), cancel.clone());
        NamedStep {
            id: id.to_string(),
            cancel,
        }
    }
}

impl Drop for NamedStep {
    fn drop(&mut self) {
        let mut steps = STEPS.lock().unwrap_or_else(|e| e.into_inner());
        if steps.get(&self.id).is_some_and(|c| c.is_same(&self.cancel)) {
            steps.remove(&self.id);
        }
    }
}

fn failed(code: FailCode, reason: impl Into<String>, output: &str) -> GitStep {
    GitStep::Failed {
        code,
        reason: mask_words(&reason.into()),
        hook: None,
        output: mask_words(output),
    }
}

fn refused(reason: &str) -> Result<GitStep, String> {
    Ok(failed(FailCode::Other, reason, ""))
}

fn busy(output: &str) -> GitStep {
    failed(FailCode::Busy, BUSY, output)
}
/// The session's folder and its repository's top folder, both canonical.
struct Repo {
    folder: PathBuf,
    top: PathBuf,
    // The folder from the top, with `/`, ending in `/` unless empty.
    prefix: String,
}

impl Repo {
    fn open(deps: &StepDeps<'_>, cwd: &str) -> Result<Repo, String> {
        let folder = check_known(cwd, deps.known)?;
        if folder.components().any(|c| is_git_dir(c.as_os_str())) {
            return Err(INSIDE_GIT.to_string());
        }
        let top = stage::top_folder(deps.git, &plain_path(folder.clone()))
            .map_err(|e| git_error_message(&e))?;
        let top = std::fs::canonicalize(top).map_err(|_| INSIDE_GIT.to_string())?;
        let below = folder.strip_prefix(&top).map_err(|_| OUTSIDE.to_string())?;
        let mut prefix = String::new();
        for part in below.components() {
            prefix.push_str(&part.as_os_str().to_string_lossy());
            prefix.push('/');
        }
        Ok(Repo {
            folder,
            top,
            prefix,
        })
    }

    fn top(&self) -> PathBuf {
        plain_path(self.top.clone())
    }

    fn hold(&self) -> Option<Running> {
        Running::hold(&self.top)
    }
}

fn is_git_dir(part: &std::ffi::OsStr) -> bool {
    part.to_str().is_some_and(|p| is_git_name(p, cfg!(windows)))
}

// Windows also opens `.git.`, `.git ` and the short name `GIT~1` as `.git`.
fn is_git_name(part: &str, windows: bool) -> bool {
    if !windows {
        return part.eq_ignore_ascii_case(".git");
    }
    let part = part.trim_end_matches(['.', ' ']);
    let short = part
        .get(..4)
        .is_some_and(|p| p.eq_ignore_ascii_case("git~"))
        && part.len() > 4
        && part.bytes().skip(4).all(|b| b.is_ascii_digit());
    part.eq_ignore_ascii_case(".git") || short
}

/// One asked path: as the page sent it, from the top folder, and on disk.
struct Asked {
    given: String,
    rel: String,
    full: PathBuf,
    facts: PathFacts,
}

/// The path's parts once `.` and inner `..` are read, or None when it leaves the folder or names
/// `.git`.
fn lexical(path: &str) -> Option<Vec<String>> {
    let mut parts: Vec<String> = Vec::new();
    for component in Path::new(path).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::Normal(part) => {
                let part = part.to_str()?;
                if is_git_dir(part.as_ref()) || (cfg!(windows) && part.contains(':')) {
                    return None;
                }
                parts.push(part.to_string());
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!parts.is_empty()).then_some(parts)
}
/// The paths checked against the folder and the index, or the line that refuses them.
fn checked(deps: &StepDeps<'_>, repo: &Repo, paths: &[String]) -> Result<Vec<Asked>, String> {
    if paths.is_empty() {
        return Err(NO_PATHS.to_string());
    }
    if paths.len() > MAX_STEP_PATHS {
        return Err(SMALLER.to_string());
    }
    let shown_folder = plain_path(repo.folder.clone());
    let mut asked = Vec::with_capacity(paths.len());
    for given in paths {
        let parts = lexical(given).ok_or_else(|| OUTSIDE.to_string())?;
        if !parent_inside(&repo.folder, &parts) {
            return Err(OUTSIDE.to_string());
        }
        asked.push(Asked {
            given: given.clone(),
            rel: format!("{}{}", repo.prefix, parts.join("/")),
            full: parts
                .iter()
                .fold(shown_folder.clone(), |p, part| p.join(part)),
            facts: PathFacts::default(),
        });
    }
    let rels: Vec<String> = asked.iter().map(|a| a.rel.clone()).collect();
    let facts =
        stage::path_facts(deps.git, &repo.top(), &rels).map_err(|e| git_error_message(&e))?;
    for (a, facts) in asked.iter_mut().zip(facts) {
        a.facts = facts;
        let folder_on_disk = std::fs::symlink_metadata(&a.full).is_ok_and(|m| m.is_dir());
        if (folder_on_disk && !facts.submodule) || (facts.below && !facts.tracked) {
            return Err(FOLDERS.to_string());
        }
        if facts.ignored {
            return Err(git_error_message(&GitError::Ignored));
        }
    }
    Ok(asked)
}

// The nearest part of the parent that exists, links read, stays inside the folder and out of
// any `.git`.
fn parent_inside(folder: &Path, parts: &[String]) -> bool {
    let parents = &parts[..parts.len() - 1];
    for cut in (0..=parents.len()).rev() {
        let probe = parents[..cut]
            .iter()
            .fold(folder.to_path_buf(), |p, part| p.join(part));
        if std::fs::symlink_metadata(&probe).is_err() {
            continue;
        }
        return std::fs::canonicalize(&probe).is_ok_and(|real| {
            real.strip_prefix(folder)
                .is_ok_and(|below| !below.components().any(|c| is_git_dir(c.as_os_str())))
        });
    }
    false
}

fn rels(asked: &[&Asked]) -> Vec<String> {
    asked.iter().map(|a| a.rel.clone()).collect()
}

/// A finished step as the page reads it; git's own first line is the reason of a failure.
fn answer(out: StepOutput, time: std::time::Duration) -> GitStep {
    if out.cancelled {
        return GitStep::Cancelled;
    }
    if out.timed_out {
        let mut reason = format!("Git did not finish in {} s", time.as_secs());
        if let Some(lock) = &out.lock_left {
            reason.push_str(&format!(
                " and left {lock}; remove it once no git is running"
            ));
        }
        return failed(FailCode::Timeout, reason, &out.output);
    }
    if out.success {
        return GitStep::Done {
            summary: None,
            output: mask_words(&out.output),
        };
    }
    if out.output.contains("index.lock': File exists") {
        return busy(&out.output);
    }
    let first = out
        .output
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("Git could not finish the step")
        .to_string();
    failed(FailCode::Other, first, &out.output)
}

fn ran(result: Result<StepOutput, GitError>) -> GitStep {
    match result {
        Ok(out) => answer(out, STEP_TIME),
        Err(e) => failed(FailCode::Other, git_error_message(&e), ""),
    }
}
/// A step's repository, held for it, and its checked paths.
struct Ready {
    repo: Repo,
    _running: Running,
    asked: Vec<Asked>,
}

/// The step ready to run, or its answer when it cannot.
type Prepared = Result<Ready, GitStep>;

fn prepare(deps: &StepDeps<'_>, cwd: &str, paths: &[String]) -> Result<Prepared, String> {
    let repo = Repo::open(deps, cwd)?;
    let Some(running) = repo.hold() else {
        return Ok(Err(busy("")));
    };
    match checked(deps, &repo, paths) {
        Ok(asked) => Ok(Ok(Ready {
            repo,
            _running: running,
            asked,
        })),
        Err(line) => Ok(Err(failed(FailCode::Other, line, ""))),
    }
}

/// Stages the paths; a conflicted one is marked as resolved the same way.
pub fn git_stage_with(deps: &StepDeps<'_>, cwd: &str, paths: &[String]) -> Result<GitStep, String> {
    let Ready {
        repo,
        asked,
        _running: _held,
    } = match prepare(deps, cwd, paths)? {
        Ok(ready) => ready,
        Err(answer) => return Ok(answer),
    };
    let all: Vec<&Asked> = asked.iter().collect();
    Ok(ran(stage::add(
        deps.git,
        &repo.top(),
        &rels(&all),
        deps.cancel,
    )))
}

pub fn git_unstage_with(
    deps: &StepDeps<'_>,
    cwd: &str,
    paths: &[String],
) -> Result<GitStep, String> {
    let Ready {
        repo,
        asked,
        _running: _held,
    } = match prepare(deps, cwd, paths)? {
        Ok(ready) => ready,
        Err(answer) => return Ok(answer),
    };
    let all: Vec<&Asked> = asked.iter().collect();
    let top = repo.top();
    let result = match stage::has_head(deps.git, &top) {
        Ok(true) => stage::restore_staged(deps.git, &top, &rels(&all), deps.cancel),
        Ok(false) => stage::rm_cached(deps.git, &top, &rels(&all), deps.cancel),
        Err(e) => Err(e),
    };
    Ok(ran(result))
}
/// Sends each current file to the Trash, then restores the tracked ones from the index;
/// submodules are left out and named.
pub fn git_discard_with(
    deps: &StepDeps<'_>,
    cwd: &str,
    paths: &[String],
) -> Result<GitStep, String> {
    let Ready {
        repo,
        asked,
        _running: _held,
    } = match prepare(deps, cwd, paths)? {
        Ok(ready) => ready,
        Err(answer) => return Ok(answer),
    };
    if asked.iter().any(|a| a.facts.conflicted) {
        return refused(CONFLICT);
    }
    let (subs, files): (Vec<&Asked>, Vec<&Asked>) = asked.iter().partition(|a| a.facts.submodule);
    if files.is_empty() {
        return refused(SUBMODULE);
    }
    let top = repo.top();
    if let Some(lock) = lock_path(deps.git, &top).filter(|l| l.exists()) {
        return Ok(busy(&format!("{} exists", lock.display())));
    }
    let names: Vec<String> = files.iter().map(|a| a.given.clone()).collect();
    let kept: Vec<String> = subs.iter().map(|a| a.given.clone()).collect();
    if !deps.consent.confirm_discard(&names, &kept, false) {
        return Ok(GitStep::Cancelled);
    }
    let mut sent = false;
    for (i, a) in files.iter().enumerate() {
        let Ok(meta) = std::fs::symlink_metadata(&a.full) else {
            continue;
        };
        let Err(e) = deps.trash.delete(&a.full) else {
            sent = true;
            continue;
        };
        if !sent {
            return refused(&trash_refusal(e, meta.file_type().is_symlink(), &a.given));
        }
        let before: Vec<&Asked> = files[..i]
            .iter()
            .copied()
            .filter(|a| a.facts.tracked)
            .collect();
        let mut reason = midway(&a.given, i, files.len() - i - 1);
        if !before.is_empty() {
            let out = stage::restore_worktree(deps.git, &top, &rels(&before), deps.cancel);
            if !out.as_ref().is_ok_and(|o| o.success) {
                reason
                    .push_str("; Git could not restore them, and their versions are in the Trash");
            }
        }
        return refused(&reason);
    }
    let tracked: Vec<&Asked> = files.iter().copied().filter(|a| a.facts.tracked).collect();
    if tracked.is_empty() {
        return Ok(GitStep::Done {
            summary: None,
            output: String::new(),
        });
    }
    match ran(stage::restore_worktree(
        deps.git,
        &top,
        &rels(&tracked),
        deps.cancel,
    )) {
        GitStep::Failed { code, output, .. } => Ok(failed(
            if code == FailCode::Timeout {
                code
            } else {
                FailCode::Other
            },
            not_restored(&tracked[0].given, tracked.len() - 1),
            &output,
        )),
        GitStep::Cancelled => Ok(failed(
            FailCode::Other,
            not_restored(&tracked[0].given, tracked.len() - 1),
            "",
        )),
        other => Ok(other),
    }
}

fn trash_refusal(e: FileError, link: bool, name: &str) -> String {
    match e {
        FileError::NoTrash => NO_TRASH.to_string(),
        FileError::LinkResolved => LINK_REFUSED.to_string(),
        FileError::CrossDevice if link => LINK_REFUSED.to_string(),
        _ => format!("Peroun could not move {name} to the Trash; nothing changed"),
    }
}

fn midway(name: &str, before: usize, after: usize) -> String {
    let done = match before {
        1 => "1 file before it was discarded, and its version is in the Trash".to_string(),
        n => format!("{n} files before it were discarded, and their versions are in the Trash"),
    };
    let left = match after {
        0 => format!("{name} is unchanged"),
        n => format!("{name} and the {n} after it are unchanged"),
    };
    format!("Peroun could not move {name} to the Trash; {done}; {left}")
}

fn not_restored(first: &str, others: usize) -> String {
    match others {
        0 => format!("Git could not restore {first}; your version is in the Trash"),
        1 => format!("Git could not restore {first} and 1 other; your versions are in the Trash"),
        n => {
            format!("Git could not restore {first} and {n} others; your versions are in the Trash")
        }
    }
}
/// One hunk staged, unstaged or discarded by its index, while its id still matches the one shown.
pub fn git_hunk_with(
    deps: &StepDeps<'_>,
    cwd: &str,
    path: &str,
    index: usize,
    hunk_id: &str,
    step: HunkStep,
) -> Result<GitStep, String> {
    let Ready {
        repo,
        asked,
        _running: _held,
    } = match prepare(deps, cwd, &[path.to_string()])? {
        Ok(ready) => ready,
        Err(answer) => return Ok(answer),
    };
    let a = &asked[0];
    let link = std::fs::symlink_metadata(&a.full).is_ok_and(|m| m.file_type().is_symlink());
    if link || a.facts.link || a.facts.submodule || a.facts.conflicted {
        return refused(FILE_ACTIONS);
    }
    let side = match step {
        HunkStep::Unstage => Side::Staged,
        HunkStep::Stage | HunkStep::Discard => Side::Unstaged,
    };
    let top = repo.top();
    let patch = match stage::hunk_patch(deps.git, &top, &a.rel, side, index, hunk_id) {
        Ok(patch) => patch,
        Err(HunkRefusal::NotPlain) => return refused(FILE_ACTIONS),
        Err(HunkRefusal::Changed | HunkRefusal::NotFound) => {
            return Ok(failed(FailCode::Changed, CHANGED, ""));
        }
    };
    let to = match step {
        HunkStep::Stage => ApplyTo::Index,
        HunkStep::Unstage => ApplyTo::IndexReverse,
        HunkStep::Discard => {
            if !deps
                .consent
                .confirm_discard(std::slice::from_ref(&a.given), &[], true)
            {
                return Ok(GitStep::Cancelled);
            }
            let copy = match copy_beside(&a.full) {
                Ok(copy) => copy,
                Err(reason) => return refused(&reason),
            };
            if deps.trash.delete(&copy).is_err() {
                let _ = std::fs::remove_file(&copy);
                return refused(&format!(
                    "Peroun could not move a copy of {} to the Trash; nothing changed",
                    a.given
                ));
            }
            ApplyTo::WorktreeReverse
        }
    };
    let result = stage::apply(deps.git, &top, &patch, to, deps.cancel);
    Ok(match result {
        Ok(out) if !out.cancelled && !out.timed_out && not_applied(&out) => {
            failed(FailCode::Changed, CHANGED, &out.output)
        }
        other => ran(other),
    })
}

// From a subfolder git skips the path and still exits 0.
fn not_applied(out: &StepOutput) -> bool {
    out.output.contains("Skipped patch")
        || (!out.success
            && (out.output.contains("patch does not apply") || out.output.contains("patch failed")))
}

/// A create-new copy of `file` beside it, "<stem> (before discard)<.ext>", read without
/// following a link.
fn copy_beside(file: &Path) -> Result<PathBuf, String> {
    let could_not = || {
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned());
        format!(
            "Peroun could not copy {} before discarding; nothing changed",
            name.unwrap_or_default()
        )
    };
    let before = std::fs::symlink_metadata(file).map_err(|_| could_not())?;
    if !before.file_type().is_file() {
        return Err(FILE_ACTIONS.to_string());
    }
    let mut source = open_unfollowed(file).map_err(|_| could_not())?;
    let after = source.metadata().map_err(|_| could_not())?;
    if !same_file(&before, &after) {
        return Err(could_not());
    }
    let dir = file.parent().ok_or_else(could_not)?;
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned());
    let ext = file
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()));
    let (stem, ext) = (stem.unwrap_or_default(), ext.unwrap_or_default());
    for n in 1..=MAX_COPY_NUMBER {
        let number = if n == 1 {
            String::new()
        } else {
            format!(" {n}")
        };
        let copy = dir.join(format!("{stem} (before discard){number}{ext}"));
        let mut target = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&copy)
        {
            Ok(target) => target,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(could_not()),
        };
        if std::io::copy(&mut source, &mut target).is_err() || target.sync_all().is_err() {
            drop(target);
            let _ = std::fs::remove_file(&copy);
            return Err(could_not());
        }
        return Ok(copy);
    }
    Err(could_not())
}

#[cfg(unix)]
fn same_file(before: &std::fs::Metadata, after: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    before.dev() == after.dev() && before.ino() == after.ino()
}

#[cfg(not(unix))]
fn same_file(_before: &std::fs::Metadata, after: &std::fs::Metadata) -> bool {
    after.is_file()
}

#[cfg(not(windows))]
fn open_unfollowed(file: &Path) -> std::io::Result<std::fs::File> {
    std::fs::File::open(file)
}

// A link swapped in opens as the link itself, which `same_file` then refuses.
#[cfg(windows)]
fn open_unfollowed(file: &Path) -> std::io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(file)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LongStep {
    Commit,
    Switch,
    Push,
    Pull,
    Fetch,
}

impl LongStep {
    fn word(self) -> &'static str {
        match self {
            LongStep::Commit => "commit",
            LongStep::Switch => "switch",
            LongStep::Push => "push",
            LongStep::Pull => "pull",
            LongStep::Fetch => "fetch",
        }
    }

    fn network(self) -> bool {
        matches!(self, LongStep::Push | LongStep::Pull | LongStep::Fetch)
    }
}

/// A commit, switch or network step as the page reads it; `hooks` are the step's hooks that
/// were runnable before it ran.
fn long_answer(result: Result<StepOutput, GitError>, step: LongStep, hooks: &[String]) -> GitStep {
    let out = match result {
        Ok(out) => out,
        Err(GitError::Failed(reason)) => return failed(FailCode::Other, reason, ""),
        Err(e) => return failed(FailCode::Other, git_error_message(&e), ""),
    };
    if out.cancelled || out.timed_out || out.success {
        return answer(out, LONG_STEP_TIME);
    }
    let text = out.output.as_str();
    let holds = |lines: &[&str]| lines.iter().any(|l| text.contains(l));
    if text.contains("index.lock': File exists") {
        return busy(text);
    }
    if step.network() && holds(&SIGN_IN_LINES) {
        return failed(FailCode::SignIn, SIGN_IN, text);
    }
    if step == LongStep::Push
        && text.contains("[rejected]")
        && holds(&["(non-fast-forward)", "(fetch first)"])
    {
        return failed(FailCode::Rejected, REJECTED, text);
    }
    if step == LongStep::Pull && holds(&["Not possible to fast-forward", "Diverging branches"]) {
        return failed(FailCode::Diverged, DIVERGED, text);
    }
    let last = text.lines().map(str::trim).rfind(|l| !l.is_empty());
    let gits_own = last.is_some_and(|l| l.starts_with("fatal:") || l == "Aborting");
    let hook = hooks.iter().find(|h| h.as_str() != "post-commit");
    if let Some(hook) = hook
        && !gits_own
        && !holds(&NOT_HOOK_LINES)
    {
        return GitStep::Failed {
            code: FailCode::Hook,
            reason: format!("The {hook} hook stopped the {}", step.word()),
            hook: Some(hook.clone()),
            output: mask_words(text),
        };
    }
    answer(out, LONG_STEP_TIME)
}

/// The repository held for one step, or the busy answer.
fn hold_repo(deps: &StepDeps<'_>, cwd: &str) -> Result<Result<(Repo, Running), GitStep>, String> {
    let repo = Repo::open(deps, cwd)?;
    Ok(match repo.hold() {
        Some(running) => Ok((repo, running)),
        None => Err(busy("")),
    })
}

fn in_progress(operation: Operation) -> Option<&'static str> {
    match operation {
        Operation::Merge => None,
        Operation::Rebase => Some("A rebase is in progress; finish it in a terminal"),
        Operation::CherryPick => Some("A cherry-pick is in progress; finish it in a terminal"),
        Operation::Revert => Some("A revert is in progress; finish it in a terminal"),
        Operation::Bisect => Some("A bisect is in progress; finish it in a terminal"),
    }
}

// Names git would read as an option, or that name no branch.
fn plain_refusal(name: &str) -> Option<&'static str> {
    (name.is_empty() || name.starts_with('-') || name == "HEAD").then_some(branch::NOT_A_NAME)
}

/// What the session's folder is on; a folder outside any repository reads `repo: false`.
pub fn git_repo_state_with(deps: &StepDeps<'_>, cwd: &str) -> Result<RepoState, String> {
    let folder = check_known(cwd, deps.known)?;
    if folder.components().any(|c| is_git_dir(c.as_os_str())) {
        return Err(INSIDE_GIT.to_string());
    }
    state::read(deps.git, &plain_path(folder)).map_err(|e| git_error_message(&e))
}

pub fn git_branches_with(deps: &StepDeps<'_>, cwd: &str) -> Result<BranchList, String> {
    let repo = Repo::open(deps, cwd)?;
    branch::list(deps.git, &repo.top()).map_err(|e| git_error_message(&e))
}

/// Commits the index with `message` on git's standard input; Done names the new commit.
pub fn git_commit_with(
    deps: &StepDeps<'_>,
    cwd: &str,
    message: &str,
    amend: bool,
) -> Result<GitStep, String> {
    if message.trim().is_empty() {
        return refused(NO_MESSAGE);
    }
    if message.len() > COMMIT_MESSAGE_MAX {
        return refused(commit::TOO_LONG);
    }
    let (repo, _held) = match hold_repo(deps, cwd)? {
        Ok(held) => held,
        Err(answer) => return Ok(answer),
    };
    let top = repo.top();
    let st = state::read(deps.git, &top).map_err(|e| git_error_message(&e))?;
    if let Some(line) = st.operation.and_then(in_progress) {
        return refused(line);
    }
    if amend && st.unborn {
        return refused(NO_AMEND);
    }
    let hooks = hooks_present(deps.git, &top, HookStep::Commit);
    let result = commit::commit(deps.git, &top, message, amend, deps.cancel);
    Ok(match long_answer(result, LongStep::Commit, &hooks) {
        GitStep::Done { output, .. } => GitStep::Done {
            summary: commit::last_commit(deps.git, &top)
                .map(|(short, subject)| format!("Committed {short} {subject}")),
            output,
        },
        other => other,
    })
}

/// Switches to a branch the list holds, local or a remote's.
pub fn git_switch_with(deps: &StepDeps<'_>, cwd: &str, name: &str) -> Result<GitStep, String> {
    if let Some(line) = plain_refusal(name) {
        return refused(line);
    }
    let (repo, _held) = match hold_repo(deps, cwd)? {
        Ok(held) => held,
        Err(answer) => return Ok(answer),
    };
    let top = repo.top();
    let list = branch::list(deps.git, &top).map_err(|e| git_error_message(&e))?;
    let Some(listed) = list.branches.iter().find(|b| b.name == name) else {
        return refused(branch::NOT_LISTED);
    };
    let hooks = hooks_present(deps.git, &top, HookStep::Switch);
    let result = branch::switch(deps.git, &top, listed, deps.cancel);
    Ok(long_answer(result, LongStep::Switch, &hooks))
}

pub fn git_create_branch_with(
    deps: &StepDeps<'_>,
    cwd: &str,
    name: &str,
) -> Result<GitStep, String> {
    if let Some(line) = plain_refusal(name) {
        return refused(line);
    }
    let (repo, _held) = match hold_repo(deps, cwd)? {
        Ok(held) => held,
        Err(answer) => return Ok(answer),
    };
    let top = repo.top();
    let hooks = hooks_present(deps.git, &top, HookStep::Switch);
    let result = branch::create(deps.git, &top, name, deps.cancel);
    Ok(long_answer(result, LongStep::Switch, &hooks))
}

/// Pushes to the upstream, or publishes to `remote` (the only one when None).
pub fn git_push_with(
    deps: &StepDeps<'_>,
    cwd: &str,
    remote: Option<&str>,
) -> Result<GitStep, String> {
    let (repo, _held) = match hold_repo(deps, cwd)? {
        Ok(held) => held,
        Err(answer) => return Ok(answer),
    };
    let top = repo.top();
    let hooks = hooks_present(deps.git, &top, HookStep::Push);
    let result = sync::push(deps.git, &top, remote, deps.cancel);
    Ok(long_answer(result, LongStep::Push, &hooks))
}

pub fn git_pull_with(deps: &StepDeps<'_>, cwd: &str) -> Result<GitStep, String> {
    let (repo, _held) = match hold_repo(deps, cwd)? {
        Ok(held) => held,
        Err(answer) => return Ok(answer),
    };
    let result = sync::pull(deps.git, &repo.top(), deps.cancel);
    Ok(long_answer(result, LongStep::Pull, &[]))
}

pub fn git_fetch_with(deps: &StepDeps<'_>, cwd: &str) -> Result<GitStep, String> {
    let (repo, _held) = match hold_repo(deps, cwd)? {
        Ok(held) => held,
        Err(answer) => return Ok(answer),
    };
    let result = sync::fetch(deps.git, &repo.top(), deps.cancel);
    Ok(long_answer(result, LongStep::Fetch, &[]))
}

/// Runs a step off the main thread with the app's folders, git, the native question and the
/// system's Trash; a named step can be stopped by `git_step_cancel` while it runs.
async fn with_step<T: Send + 'static>(
    app: AppHandle,
    step_id: Option<String>,
    run: impl FnOnce(&StepDeps<'_>) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let known = known_folders(&app);
        let consent = NativeConsent(app.clone());
        let named = step_id.as_deref().map(NamedStep::new);
        let cancel = named
            .as_ref()
            .map_or_else(StepCancel::default, |n| n.cancel.clone());
        with_git(|git| {
            run(&StepDeps {
                known: &known,
                git,
                consent: &consent,
                trash: &SystemTrash,
                cancel: &cancel,
            })
        })
    })
    .await
    .map_err(|_| "The git step could not run".to_string())?
}

async fn with_deps<T: Send + 'static>(
    app: AppHandle,
    run: impl FnOnce(&StepDeps<'_>) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    with_step(app, None, run).await
}

#[tauri::command]
pub async fn git_stage(app: AppHandle, cwd: String, paths: Vec<String>) -> Result<GitStep, String> {
    with_deps(app, move |deps| git_stage_with(deps, &cwd, &paths)).await
}

#[tauri::command]
pub async fn git_unstage(
    app: AppHandle,
    cwd: String,
    paths: Vec<String>,
) -> Result<GitStep, String> {
    with_deps(app, move |deps| git_unstage_with(deps, &cwd, &paths)).await
}

#[tauri::command]
pub async fn git_discard(
    app: AppHandle,
    cwd: String,
    paths: Vec<String>,
) -> Result<GitStep, String> {
    with_deps(app, move |deps| git_discard_with(deps, &cwd, &paths)).await
}

#[tauri::command]
pub async fn git_stage_hunk(
    app: AppHandle,
    cwd: String,
    path: String,
    index: usize,
    hunk_id: String,
) -> Result<GitStep, String> {
    with_deps(app, move |deps| {
        git_hunk_with(deps, &cwd, &path, index, &hunk_id, HunkStep::Stage)
    })
    .await
}

#[tauri::command]
pub async fn git_unstage_hunk(
    app: AppHandle,
    cwd: String,
    path: String,
    index: usize,
    hunk_id: String,
) -> Result<GitStep, String> {
    with_deps(app, move |deps| {
        git_hunk_with(deps, &cwd, &path, index, &hunk_id, HunkStep::Unstage)
    })
    .await
}

#[tauri::command]
pub async fn git_discard_hunk(
    app: AppHandle,
    cwd: String,
    path: String,
    index: usize,
    hunk_id: String,
) -> Result<GitStep, String> {
    with_deps(app, move |deps| {
        git_hunk_with(deps, &cwd, &path, index, &hunk_id, HunkStep::Discard)
    })
    .await
}

#[tauri::command]
pub async fn git_repo_state(app: AppHandle, cwd: String) -> Result<RepoState, String> {
    with_deps(app, move |deps| git_repo_state_with(deps, &cwd)).await
}

#[tauri::command]
pub async fn git_commit(
    app: AppHandle,
    cwd: String,
    message: String,
    amend: bool,
    step_id: String,
) -> Result<GitStep, String> {
    with_step(app, Some(step_id), move |deps| {
        git_commit_with(deps, &cwd, &message, amend)
    })
    .await
}

#[tauri::command]
pub async fn git_branches(app: AppHandle, cwd: String) -> Result<BranchList, String> {
    with_deps(app, move |deps| git_branches_with(deps, &cwd)).await
}

#[tauri::command]
pub async fn git_switch(
    app: AppHandle,
    cwd: String,
    name: String,
    step_id: String,
) -> Result<GitStep, String> {
    with_step(app, Some(step_id), move |deps| {
        git_switch_with(deps, &cwd, &name)
    })
    .await
}

#[tauri::command]
pub async fn git_create_branch(
    app: AppHandle,
    cwd: String,
    name: String,
    step_id: String,
) -> Result<GitStep, String> {
    with_step(app, Some(step_id), move |deps| {
        git_create_branch_with(deps, &cwd, &name)
    })
    .await
}

#[tauri::command]
pub async fn git_push(
    app: AppHandle,
    cwd: String,
    remote: Option<String>,
    step_id: String,
) -> Result<GitStep, String> {
    with_step(app, Some(step_id), move |deps| {
        git_push_with(deps, &cwd, remote.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn git_pull(app: AppHandle, cwd: String, step_id: String) -> Result<GitStep, String> {
    with_step(app, Some(step_id), move |deps| git_pull_with(deps, &cwd)).await
}

#[tauri::command]
pub async fn git_fetch(app: AppHandle, cwd: String, step_id: String) -> Result<GitStep, String> {
    with_step(app, Some(step_id), move |deps| git_fetch_with(deps, &cwd)).await
}

#[tauri::command]
pub fn git_step_cancel(step_id: String) -> Result<(), String> {
    let steps = STEPS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(cancel) = steps.get(&step_id) {
        cancel.cancel();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_link_reads_the_link_line() {
        assert_eq!(
            trash_refusal(FileError::LinkResolved, true, "lnk"),
            LINK_REFUSED
        );
        assert_eq!(
            trash_refusal(FileError::LinkResolved, false, "f"),
            LINK_REFUSED
        );
        assert_eq!(
            trash_refusal(FileError::CrossDevice, true, "lnk"),
            LINK_REFUSED
        );
        assert_eq!(trash_refusal(FileError::NoTrash, true, "lnk"), NO_TRASH);
        assert_eq!(
            trash_refusal(FileError::CrossDevice, false, "a.txt"),
            "Peroun could not move a.txt to the Trash; nothing changed"
        );
    }

    #[test]
    fn windows_aliases_of_git_are_git() {
        for name in [
            ".git", ".GIT", ".git.", ".git ", ".git. .", "GIT~1", "git~12",
        ] {
            assert!(is_git_name(name, true), "{name}");
        }
        for name in ["git", ".gitignore", "git~", "git~1.txt", "a.git"] {
            assert!(!is_git_name(name, true), "{name}");
        }
        assert!(is_git_name(".Git", false));
        assert!(!is_git_name(".git.", false));
        assert!(!is_git_name("GIT~1", false));
    }

    #[cfg(unix)]
    #[test]
    fn a_parent_that_resolves_into_git_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = std::fs::canonicalize(tmp.path()).unwrap();
        std::fs::create_dir_all(folder.join(".git/hooks")).unwrap();
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::os::unix::fs::symlink(folder.join(".git"), folder.join("alias")).unwrap();
        let parts = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(!parent_inside(&folder, &parts(&["alias", "config"])));
        assert!(!parent_inside(
            &folder,
            &parts(&["alias", "hooks", "pre-commit"])
        ));
        assert!(parent_inside(&folder, &parts(&["src", "a.txt"])));
        assert!(parent_inside(&folder, &parts(&["alias"])));
    }

    #[test]
    fn a_reused_id_keeps_the_newer_step() {
        let id = "fake-step-reused";
        let first = NamedStep::new(id);
        let second = NamedStep::new(id);
        drop(first);
        git_step_cancel(id.to_string()).unwrap();
        assert!(second.cancel.is_cancelled());
        drop(second);
        assert!(!STEPS.lock().unwrap().contains_key(id));
    }

    fn code(text: &str, step: LongStep, hooks: &[&str]) -> (FailCode, Option<String>) {
        let out = StepOutput {
            output: text.to_string(),
            ..StepOutput::default()
        };
        let hooks: Vec<String> = hooks.iter().map(|h| h.to_string()).collect();
        match long_answer(Ok(out), step, &hooks) {
            GitStep::Failed { code, hook, .. } => (code, hook),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn git_s_own_failures_are_not_the_hook_s() {
        let over = "error: Your local changes to the following files would be overwritten by \
                    checkout:\n\to.txt\nPlease commit your changes or stash them.\nAborting\n";
        assert_eq!(
            code(over, LongStep::Switch, &["post-checkout"]),
            (FailCode::Other, None)
        );
        assert_eq!(
            code("hook says no\n", LongStep::Switch, &["post-checkout"]),
            (FailCode::Hook, Some("post-checkout".to_string()))
        );
        assert_eq!(
            code("odd\n", LongStep::Commit, &["post-commit"]),
            (FailCode::Other, None)
        );
        let remote = " ! [remote rejected] HEAD -> main (pre-receive hook declined)\n\
                      error: failed to push some refs to 'fake'\n";
        assert_eq!(
            code(remote, LongStep::Push, &["pre-push"]),
            (FailCode::Other, None)
        );
        assert_eq!(
            code("fatal: could not read Password\n", LongStep::Commit, &[]),
            (FailCode::Other, None),
            "a sign-in line only counts for a network step"
        );
    }
}
