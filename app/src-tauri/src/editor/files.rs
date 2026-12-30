//! Creating, renaming, moving and deleting files and folders from the tree.

use std::fs;
use std::path::{Path, PathBuf};

use peroun_config::Roots;
use peroun_edit::files::{
    FileError, MAX_COUNTED, NameError, SystemTrash, Trash, check_name, count_items, create_folder,
    rename_no_replace,
};
use peroun_edit::text::EditError;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::consent::{EditConsent, NativeConsent, delete_text};
use super::save::{IN_GIT, in_git};
use crate::config::write::config_route;
use crate::known_folder::{check_known, known_folders};
use crate::links::{is_inside, plain_form};

pub const EXISTS: &str = "A file or folder with that name is already there";
pub const CONFIG: &str = "Change agent configuration files in the configuration view";
pub const NO_TRASH: &str = "This system has no Trash here; Peroun does not delete files outright";
pub const LINK_HERE: &str = "Peroun cannot move this link to the Trash here";
pub const CROSS_DEVICE: &str = "Peroun cannot move this across disks";
pub const UNSUPPORTED: &str = "Peroun cannot rename this here without risking another file";
pub const NOT_HERE: &str = "Peroun cannot change this path here";
pub const KEPT: &str = "Peroun does not move or delete a known folder, an open session's folder or one that holds them";
pub const NESTED: &str = "This folder holds a repository; Peroun does not move or delete it";
pub const INTO_ITSELF: &str = "A folder cannot move into itself";
pub const NOT_SHOWN: &str = "Peroun cannot show this name in a question";
pub const FORMAT: &str = "A name cannot hold invisible formatting characters";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FileOpOutcome {
    Done { from: Option<String>, to: String },
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NewKind {
    File,
    Folder,
}

/// What a file operation checks against and acts through.
pub struct FileDeps<'a> {
    pub known: &'a [PathBuf],
    pub roots: &'a Roots,
    pub sessions: &'a [PathBuf],
    pub consent: &'a dyn EditConsent,
    pub trash: &'a dyn Trash,
}

/// Makes an empty file or folder named `name` in `rel`, a folder inside the known `cwd`.
pub fn files_create_with(
    deps: &FileDeps<'_>,
    cwd: &str,
    rel: &str,
    name: &str,
    kind: NewKind,
) -> Result<FileOpOutcome, String> {
    let root = root_of(deps, cwd)?;
    let up = if rel.is_empty() {
        Vec::new()
    } else {
        parts(rel)?
    };
    let parent = folder_in(&root, &up)?;
    new_name(name)?;
    let given = given_path(cwd, &up).join(name);
    let target = parent.join(name);
    routed(deps, &[&given, &target])?;
    if fs::symlink_metadata(&target).is_ok() {
        return Err(EXISTS.into());
    }
    match kind {
        NewKind::File => peroun_edit::save::create(&target, &[], false)
            .map(drop)
            .map_err(|e| match e {
                EditError::Exists => EXISTS.to_string(),
                _ => file_error(FileError::Io, name),
            })?,
        NewKind::Folder => create_folder(&target).map_err(|e| file_error(e, name))?,
    }
    Ok(FileOpOutcome::Done {
        from: None,
        to: answer(&target),
    })
}

/// Renames or moves `from` to `to`, both relative to the known `cwd`, never replacing anything.
pub fn files_rename_with(
    deps: &FileDeps<'_>,
    cwd: &str,
    from: &str,
    to: &str,
) -> Result<FileOpOutcome, String> {
    let root = root_of(deps, cwd)?;
    let source = source(deps, &root, cwd, from)?;
    let dest = place(&root, cwd, to)?;
    new_name(&dest.name)?;
    let target = dest.parent.join(&dest.name);
    routed(deps, &[&dest.given, &target])?;
    if source.folder.is_some() && is_inside(&dest.parent, &source.path) {
        return Err(INTO_ITSELF.into());
    }
    let moved = if case_only(&source, &dest) {
        through_temp(&source.path, &target)
    } else if fs::symlink_metadata(&target).is_ok() {
        Err(FileError::Exists)
    } else {
        rename_no_replace(&source.path, &target)
    };
    moved.map_err(|e| file_error(e, &source.name))?;
    Ok(FileOpOutcome::Done {
        from: Some(answer(&source.path)),
        to: answer(&target),
    })
}

/// Sends `rel` inside the known `cwd` to the Trash once the owner agrees.
pub fn files_delete_with(
    deps: &FileDeps<'_>,
    cwd: &str,
    rel: &str,
) -> Result<FileOpOutcome, String> {
    let root = root_of(deps, cwd)?;
    let source = source(deps, &root, cwd, rel)?;
    let items = source.folder.map(|c| (c.items, c.capped));
    if delete_text(&source.name, items).is_none() {
        return Err(NOT_SHOWN.into());
    }
    if !deps.consent.confirm_delete(&source.name, items) {
        return Ok(FileOpOutcome::Cancelled);
    }
    deps.trash
        .delete(&source.path)
        .map_err(|e| file_error(e, &source.name))?;
    let gone = answer(&source.path);
    Ok(FileOpOutcome::Done {
        from: Some(gone.clone()),
        to: gone,
    })
}

// A path inside the known folder: its canonical parent and its final name, never resolved.
struct Place {
    given: PathBuf,
    parent: PathBuf,
    name: String,
}

struct Source {
    path: PathBuf,
    name: String,
    folder: Option<peroun_edit::files::Counted>,
}

fn root_of(deps: &FileDeps<'_>, cwd: &str) -> Result<PathBuf, String> {
    let root = check_known(cwd, deps.known)?;
    if in_git(&root) {
        return Err(IN_GIT.into());
    }
    Ok(root)
}

// The segments of `rel`, refused as `files_list` refuses them.
fn parts(rel: &str) -> Result<Vec<&str>, String> {
    let drive = matches!(rel.as_bytes(), [d, b':', ..] if d.is_ascii_alphabetic());
    if drive || rel.contains(['\0', '\\']) || (cfg!(windows) && rel.contains(':')) {
        return Err(NOT_HERE.into());
    }
    let parts: Vec<&str> = rel.split('/').collect();
    if parts.iter().any(|p| p.eq_ignore_ascii_case(".git")) {
        return Err(IN_GIT.into());
    }
    if parts.iter().any(|p| matches!(*p, "" | "." | "..")) {
        return Err(NOT_HERE.into());
    }
    Ok(parts)
}

fn given_path(cwd: &str, parts: &[&str]) -> PathBuf {
    parts
        .iter()
        .fold(PathBuf::from(cwd), |p, part| p.join(part))
}

// The canonical folder `parts` names inside `root`, after links, and still inside it.
fn folder_in(root: &Path, parts: &[&str]) -> Result<PathBuf, String> {
    if parts.is_empty() {
        return Ok(root.to_path_buf());
    }
    let joined = parts
        .iter()
        .fold(root.to_path_buf(), |p, part| p.join(part));
    let real = fs::canonicalize(joined).map_err(|_| NOT_HERE.to_string())?;
    if !real.is_dir() || !is_inside(&real, root) {
        return Err(NOT_HERE.into());
    }
    if in_git_below(&real, root) {
        return Err(IN_GIT.into());
    }
    Ok(real)
}

fn in_git_below(real: &Path, root: &Path) -> bool {
    real.strip_prefix(root).map_or(true, in_git)
}

fn place(root: &Path, cwd: &str, rel: &str) -> Result<Place, String> {
    let parts = parts(rel)?;
    let (name, up) = parts.split_last().ok_or(NOT_HERE)?;
    Ok(Place {
        given: given_path(cwd, &parts),
        parent: folder_in(root, up)?,
        name: (*name).to_string(),
    })
}

// An existing entry to move or delete, as the act will name it: a link by its own name, anything
// else by its canonical path; refused as the spec's source rules say.
fn source(deps: &FileDeps<'_>, root: &Path, cwd: &str, rel: &str) -> Result<Source, String> {
    let place = place(root, cwd, rel)?;
    if cfg!(windows) && check_name(&place.name, true).is_err() {
        return Err(NOT_HERE.into());
    }
    let named = place.parent.join(&place.name);
    let gone = || file_error(FileError::NotFound, &place.name);
    let meta = fs::symlink_metadata(&named).map_err(|_| gone())?;
    let (path, name) = if meta.file_type().is_symlink() {
        (named, place.name.clone())
    } else {
        let real = fs::canonicalize(&named).map_err(|_| gone())?;
        let name = real
            .file_name()
            .map_or_else(|| place.name.clone(), |n| n.to_string_lossy().into_owned());
        (real, name)
    };
    if path.parent() != Some(place.parent.as_path()) {
        return Err(NOT_HERE.into());
    }
    if in_git_below(&path, root) {
        return Err(IN_GIT.into());
    }
    routed(deps, &[&place.given, &path])?;
    let folder = if meta.is_dir() {
        kept(deps, root, &path)?;
        let counted = count_items(&path, MAX_COUNTED);
        if counted.nested_git || fs::symlink_metadata(path.join(".git")).is_ok() {
            return Err(NESTED.into());
        }
        Some(counted)
    } else {
        None
    };
    Ok(Source { path, name, folder })
}

// A known folder, an open session's folder or an ancestor of either stays where it is.
fn kept(deps: &FileDeps<'_>, root: &Path, folder: &Path) -> Result<(), String> {
    let held = deps
        .known
        .iter()
        .chain(deps.sessions)
        .filter_map(|k| fs::canonicalize(k).ok())
        .chain(std::iter::once(root.to_path_buf()))
        .any(|k| is_inside(&k, folder));
    if held { Err(KEPT.into()) } else { Ok(()) }
}

pub(super) fn new_name(name: &str) -> Result<(), String> {
    if name.chars().any(is_format) {
        return Err(FORMAT.into());
    }
    check_name(name, cfg!(windows)).map_err(|e| name_error(e).to_string())
}

fn routed(deps: &FileDeps<'_>, paths: &[&Path]) -> Result<(), String> {
    let route = |p: &&Path| config_route(p, deps.roots, deps.known).is_some();
    if paths.iter().any(route) {
        Err(CONFIG.into())
    } else {
        Ok(())
    }
}

// A rename to the same name in another case, where the folder holds no entry of that exact name.
fn case_only(source: &Source, dest: &Place) -> bool {
    source.path.parent() == Some(dest.parent.as_path())
        && source.name != dest.name
        && source.name.to_lowercase() == dest.name.to_lowercase()
        && fs::read_dir(&dest.parent).is_ok_and(|entries| {
            !entries
                .filter_map(Result::ok)
                .any(|e| e.file_name() == dest.name.as_str())
        })
}

// Where case folds the target is the source itself, so the rename goes by a temporary name.
fn through_temp(from: &Path, to: &Path) -> Result<(), FileError> {
    let folder = from.parent().ok_or(FileError::Io)?;
    let temp = folder.join(format!(".peroun-{}.tmp", random_hex()));
    rename_no_replace(from, &temp)?;
    rename_no_replace(&temp, to).inspect_err(|_| {
        let _ = rename_no_replace(&temp, from);
    })
}

fn random_hex() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    format!("{:016x}", h.finish())
}

fn file_error(error: FileError, name: &str) -> String {
    let name = crate::config::confirm::shown(name, true);
    match error {
        FileError::Exists => EXISTS.into(),
        FileError::CrossDevice => CROSS_DEVICE.into(),
        FileError::NotFound => format!("{name} is no longer there"),
        FileError::NoTrash => NO_TRASH.into(),
        FileError::Unsupported => UNSUPPORTED.into(),
        FileError::InUse => format!("{name} is in use by another program; close it and try again"),
        FileError::LinkResolved => LINK_HERE.into(),
        FileError::Io => format!("{name} could not be changed"),
    }
}

fn name_error(error: NameError) -> &'static str {
    match error {
        NameError::Empty => "A name cannot be empty",
        NameError::Dots => "A name cannot be . or ..",
        NameError::Separator => "A name cannot hold / or \\",
        NameError::Control => "A name cannot hold control characters",
        NameError::Git => "A name cannot be .git",
        NameError::TooLong => "A name can be at most 255 bytes",
        NameError::Reserved => "Windows keeps this name for a device",
        NameError::BadChar => "A name cannot hold < > : \" | ? or *",
        NameError::TrailingDot => "A name cannot end with a dot or a space",
    }
}

fn answer(path: &Path) -> String {
    plain_form(path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

// Unicode's format characters (Cf), which can hide or reorder a name.
fn is_format(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{600}'..='\u{605}'
            | '\u{61c}'
            | '\u{6dd}'
            | '\u{70f}'
            | '\u{890}'..='\u{891}'
            | '\u{8e2}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{110bd}'
            | '\u{110cd}'
            | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0001}'
            | '\u{e0020}'..='\u{e007f}'
    )
}

// The folders of the agent sessions still open.
fn session_folders(app: &AppHandle) -> Vec<PathBuf> {
    app.try_state::<crate::agent::AgentState>()
        .map(|agents| {
            agents
                .list()
                .into_iter()
                .filter(|s| s.state != "closed")
                .map(|s| PathBuf::from(s.cwd))
                .collect()
        })
        .unwrap_or_default()
}

async fn with_deps<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&FileDeps<'_>) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let roots = peroun_config::locations::roots(&crate::config::agent_env(&app)?, None);
        let known = known_folders(&app);
        let sessions = session_folders(&app);
        let consent = NativeConsent(app.clone());
        let deps = FileDeps {
            known: &known,
            roots: &roots,
            sessions: &sessions,
            consent: &consent,
            trash: &SystemTrash,
        };
        f(&deps)
    })
    .await
    .map_err(|_| NOT_HERE.to_string())?
}

#[tauri::command]
pub async fn files_create(
    app: AppHandle,
    cwd: String,
    rel: String,
    name: String,
    kind: NewKind,
) -> Result<FileOpOutcome, String> {
    with_deps(app, move |deps| {
        files_create_with(deps, &cwd, &rel, &name, kind)
    })
    .await
}

#[tauri::command]
pub async fn files_rename(
    app: AppHandle,
    cwd: String,
    from: String,
    to: String,
) -> Result<FileOpOutcome, String> {
    with_deps(app, move |deps| files_rename_with(deps, &cwd, &from, &to)).await
}

#[tauri::command]
pub async fn files_delete(
    app: AppHandle,
    cwd: String,
    rel: String,
) -> Result<FileOpOutcome, String> {
    with_deps(app, move |deps| files_delete_with(deps, &cwd, &rel)).await
}
