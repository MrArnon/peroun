use std::path::{Component, Path, PathBuf};

use peroun_edit::compare::compare;
use peroun_edit::save::{Saved, read_only, save};
use peroun_edit::text::{EditError, Encoding, Loaded, Stamp, TEXT_LIMIT, encode, load};
use peroun_git::{DEFAULT_LIMITS, GitError};
use tauri::{AppHandle, Manager};

use peroun_config::Roots;
use peroun_config::locations::roots;

use super::{EditBase, EditorText, LineEnds, SaveOutcome, WriteEnds};
use crate::changes::{FileDiff, git_error_message, with_git};
use crate::config::files::text_refused;
use crate::config::types::{ConfigDeps, ConfigState};
use crate::config::write::{config_route, editor_save_config_with};
use crate::config::{plugin_items, rulings};
use crate::viewer::access::{GONE, Granted, Origin, ViewerState, watch_page_loads};
use crate::viewer::read::{CHANGED, TOO_LARGE, UNREADABLE, file_facts};
use crate::viewer::{TextEncoding, ViewKind};
use crate::{check_known, known_folders};

pub const CANNOT_SAVE: &str = "This file cannot be saved here";
pub const LOSSY: &str =
    "Some characters could not be read; editing is off so the file is not damaged";
pub const OUTSIDE: &str = "This file is outside the folders Peroun knows; it opens read-only";
pub const IN_GIT: &str = "Files inside .git are not edited here";
pub const LINKED: &str = "This file has other names on disk; it is not saved here";
pub const SAVE_TOO_LARGE: &str = "Too large to save here";
pub const READ_ONLY: &str = "The file is read-only";
pub const IN_USE: &str = "The file is in use by another program";
pub const NOT_SAVED: &str = "The file could not be saved";
const NO_DIFF: &str = "The diff could not be read";

/// The id's file as the editor opens it, with the fixed line that says why it is read-only.
pub fn editor_open_with(
    state: &ViewerState,
    id: &str,
    known: &[PathBuf],
) -> Result<EditorText, String> {
    open_under(
        state,
        id,
        &|granted| writable(state, id, granted, known),
        None,
    )
}

/// Opens the id's file by its canonical path: a config path by the config write rule, with its
/// route's read-only line, any other by [`editor_open_with`]. A `refused` line, asked with the
/// canonical path, is the read-only reason in place of the route's rule.
pub fn editor_open_routed(
    viewer: &ViewerState,
    id: &str,
    known: &[PathBuf],
    roots: &Roots,
    refused: &dyn Fn(&Path) -> Option<String>,
) -> Result<EditorText, String> {
    let Some((path, origin)) = viewer.path_of(id) else {
        return editor_open_with(viewer, id, known);
    };
    match config_route(&path, roots, known) {
        None if origin == Origin::Config => {
            let line = refused(&path);
            let rule = |granted: &Granted| writable(viewer, id, granted, known);
            open_under(viewer, id, &rule, line)
        }
        None => editor_open_with(viewer, id, known),
        Some(route) => {
            if let Some(line) = text_refused(&path, roots, known) {
                return Err(line.to_string());
            }
            let line = refused(&path);
            let rule = |granted: &Granted| match &route {
                Ok(_) if in_git(&granted.path) => Err(IN_GIT),
                Ok(_) => Ok(()),
                Err(line) => Err(*line),
            };
            open_under(viewer, id, &rule, line)
        }
    }
}

/// Saves the id's file: a config path through the config write rule, any other by
/// [`editor_save_with`].
pub fn editor_save_routed(
    deps: &ConfigDeps<'_>,
    id: &str,
    text: &str,
    base_hash: &str,
    ends: WriteEnds,
) -> Result<SaveOutcome, String> {
    let plain = || editor_save_with(deps.viewer, id, text, base_hash, ends, deps.known);
    let Some((path, _)) = deps.viewer.path_of(id) else {
        return plain();
    };
    match config_route(&path, &deps.roots(), deps.known) {
        None => plain(),
        Some(Err(line)) => Err(line.to_string()),
        Some(Ok(_)) => editor_save_config_with(deps, id, text, base_hash, ends),
    }
}

// The open, with `rule` naming why the file may not be written, if it may not; a `refused`
// line goes before the rule.
fn open_under(
    state: &ViewerState,
    id: &str,
    rule: &dyn Fn(&Granted) -> Result<(), &'static str>,
    refused: Option<String>,
) -> Result<EditorText, String> {
    let (granted, still_text) = opened_as_text(state, id)?;
    let loaded = load(&granted.path, TEXT_LIMIT).map_err(|e| match e {
        EditError::TooLarge => TOO_LARGE,
        _ => UNREADABLE,
    })?;
    let read_only = if loaded.lossy {
        Some(LOSSY.to_string())
    } else if !still_text {
        Some(CANNOT_SAVE.to_string())
    } else if refused.is_some() {
        refused
    } else {
        rule(&granted)
            .err()
            .or_else(|| linked(&granted.path).then_some(LINKED))
            .or_else(|| read_only(&granted.path).then_some(READ_ONLY))
            .map(str::to_string)
    };
    Ok(EditorText {
        encoding: text_encoding(&loaded),
        line_ends: line_ends(&loaded),
        text: loaded.text,
        base: edit_base(loaded.stamp),
        writable: read_only.is_none(),
        read_only,
    })
}

/// Writes `text` over the id's file when the write rule allows it and the file still has
/// `base_hash`.
pub fn editor_save_with(
    state: &ViewerState,
    id: &str,
    text: &str,
    base_hash: &str,
    ends: WriteEnds,
    known: &[PathBuf],
) -> Result<SaveOutcome, String> {
    let (granted, still_text) = match opened_as_text(state, id) {
        // A recorded id whose file is gone: nothing is written, and the editor offers its copy.
        Err(e) if e == GONE && state.origin(id).is_some() => {
            return Ok(SaveOutcome::Conflict { disk: None });
        }
        found => found?,
    };
    if !still_text {
        return Err(CANNOT_SAVE.into());
    }
    writable(state, id, &granted, known).map_err(|_| CANNOT_SAVE)?;
    let loaded = match load(&granted.path, TEXT_LIMIT) {
        Ok(loaded) => loaded,
        Err(EditError::TooLarge) => return Ok(SaveOutcome::Conflict { disk: None }),
        Err(_) if std::fs::symlink_metadata(&granted.path).is_err() => {
            return Ok(SaveOutcome::Conflict { disk: None });
        }
        Err(_) => return Err(NOT_SAVED.into()),
    };
    if loaded.stamp.hash != base_hash {
        return Ok(SaveOutcome::Conflict {
            disk: Some(edit_base(loaded.stamp)),
        });
    }
    if loaded.lossy {
        return Err(CANNOT_SAVE.into());
    }
    let bytes = encode(text, loaded.encoding, write_ends(ends));
    match save(&granted.path, &bytes, base_hash, TEXT_LIMIT) {
        Ok(Saved::Written(stamp)) => Ok(SaveOutcome::Saved {
            base: edit_base(stamp),
        }),
        Ok(Saved::Conflict { disk }) => Ok(SaveOutcome::Conflict {
            disk: disk.map(edit_base),
        }),
        Err(e) => Err(save_error(&e).into()),
    }
}

/// The file on disk against the unsaved `text`, as the Changes view shows a file's diff.
pub fn editor_compare_with(
    state: &ViewerState,
    id: &str,
    text: &str,
    ends: WriteEnds,
    git: &Path,
    temp_dir: &Path,
) -> Result<FileDiff, String> {
    let too_large = || git_error_message(&GitError::TooLarge);
    let granted = state.granted_in(id)?;
    let loaded = load(&granted.path, TEXT_LIMIT).map_err(|e| match e {
        EditError::TooLarge => too_large(),
        _ => UNREADABLE.to_string(),
    })?;
    let bytes = encode(text, loaded.encoding, write_ends(ends));
    let diff =
        compare(&granted.path, &bytes, git, temp_dir, DEFAULT_LIMITS).map_err(|e| match e {
            EditError::TooLarge => too_large(),
            _ => NO_DIFF.to_string(),
        })?;
    let mut diff = FileDiff::from(diff);
    diff.path = relative_name(&granted);
    Ok(diff)
}

// The id's file, opened as a text kind, and whether it still is one. A file that now reads as
// no kind at all (undecodable bytes in its head) is shown, never written.
fn opened_as_text(state: &ViewerState, id: &str) -> Result<(Granted, bool), String> {
    let (granted, kind) = state.granted_as(id)?;
    let Some(kind) =
        kind.filter(|k| matches!(k, ViewKind::Code | ViewKind::Markdown | ViewKind::Html))
    else {
        return Err(CANNOT_SAVE.into());
    };
    let now = file_facts(id.to_string(), &granted, &[])?.kind;
    if now != kind && now != ViewKind::Other {
        return Err(CHANGED.into());
    }
    Ok((granted, now == kind))
}

// The write rule, but for the kind and the text, which `opened_as_text` and the load check;
// a refusal is the line the editor shows.
fn writable(
    state: &ViewerState,
    id: &str,
    granted: &Granted,
    known: &[PathBuf],
) -> Result<(), &'static str> {
    if in_git(&granted.path) {
        return Err(IN_GIT);
    }
    let origin = state.origin(id).ok_or(CANNOT_SAVE)?;
    // A config grant is written only through the config write rule.
    if matches!(origin, Origin::Server | Origin::Config) {
        return Err(CANNOT_SAVE);
    }
    let folder = granted.path.parent().ok_or(CANNOT_SAVE)?;
    if origin != Origin::Picked && check_known(&folder.to_string_lossy(), known).is_err() {
        return Err(OUTSIDE);
    }
    Ok(())
}

pub(super) fn in_git(path: &Path) -> bool {
    path.components()
        .any(|c| matches!(c, Component::Normal(name) if name.eq_ignore_ascii_case(".git")))
}

#[cfg(unix)]
fn linked(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).is_ok_and(|meta| meta.nlink() > 1)
}

#[cfg(not(unix))]
fn linked(_path: &Path) -> bool {
    false
}

fn text_encoding(loaded: &Loaded) -> TextEncoding {
    if loaded.lossy {
        return TextEncoding::Lossy;
    }
    match loaded.encoding {
        Encoding::Utf8 => TextEncoding::Utf8,
        Encoding::Utf8Bom => TextEncoding::Utf8Bom,
        Encoding::Utf16Le => TextEncoding::Utf16Le,
        Encoding::Utf16Be => TextEncoding::Utf16Be,
    }
}

fn line_ends(loaded: &Loaded) -> LineEnds {
    use peroun_edit::text::LineEnds as Found;
    match loaded.line_ends {
        Found::Lf => LineEnds::Lf,
        Found::Crlf => LineEnds::Crlf,
        Found::Mixed => LineEnds::Mixed,
        Found::None => LineEnds::None,
    }
}

fn write_ends(ends: WriteEnds) -> peroun_edit::text::WriteEnds {
    match ends {
        WriteEnds::Lf => peroun_edit::text::WriteEnds::Lf,
        WriteEnds::Crlf => peroun_edit::text::WriteEnds::Crlf,
    }
}

fn edit_base(stamp: Stamp) -> EditBase {
    EditBase {
        hash: stamp.hash,
        bytes: stamp.bytes,
        modified_ms: stamp.modified_ms,
    }
}

fn save_error(error: &EditError) -> &'static str {
    match error {
        EditError::TooLarge => SAVE_TOO_LARGE,
        EditError::ReadOnly => READ_ONLY,
        EditError::InUse => IN_USE,
        EditError::Linked => LINKED,
        EditError::Unreadable | EditError::Failed | EditError::Exists => NOT_SAVED,
    }
}

// The file's path below its root with `/` between parts; a file that is its own root gives its
// name.
fn relative_name(granted: &Granted) -> String {
    let parts: Vec<String> = granted
        .path
        .strip_prefix(&granted.root)
        .map(|rest| {
            rest.components()
                .filter_map(|c| match c {
                    Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    if parts.is_empty() {
        granted
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        parts.join("/")
    }
}

async fn blocking<T: Send + 'static>(
    app: AppHandle,
    failed: &'static str,
    f: impl FnOnce(&AppHandle, &ViewerState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    watch_page_loads(&app);
    tauri::async_runtime::spawn_blocking(move || match app.try_state::<ViewerState>() {
        Some(state) => f(&app, &state),
        None => Err(failed.to_string()),
    })
    .await
    .map_err(|_| failed.to_string())?
}

/// Why a config file opens read-only: a ruled level, or a plugin's item.
pub fn config_refusal(
    config: &ConfigState,
    roots: &Roots,
    known: &[PathBuf],
    path: &Path,
) -> Option<String> {
    config_route(path, roots, known)
        .and_then(Result::ok)
        .and_then(|e| rulings::refusal(&config.rulings, path, e.level))
        .map(str::to_string)
        .or_else(|| plugin_items::read_only_line(&config.plugin_files, path))
}

#[tauri::command]
pub async fn editor_open(app: AppHandle, id: String) -> Result<EditorText, String> {
    blocking(app, UNREADABLE, move |app, state| {
        if let Some((path, _)) = state.path_of(&id) {
            crate::config::ensure_rulings(app, Some(&path));
        }
        let roots = roots(&crate::config::agent_env(app)?, None);
        let known = known_folders(app);
        let config = app.try_state::<ConfigState>();
        let refused = |p: &Path| config_refusal(config.as_deref()?, &roots, &known, p);
        editor_open_routed(state, &id, &known, &roots, &refused)
    })
    .await
}

#[tauri::command]
pub async fn editor_save(
    app: AppHandle,
    id: String,
    text: String,
    base_hash: String,
    line_ends: WriteEnds,
) -> Result<SaveOutcome, String> {
    blocking(app, NOT_SAVED, move |app, state| {
        if let Some((path, _)) = state.path_of(&id) {
            crate::config::ensure_rulings(app, Some(&path));
        }
        crate::config::with_deps(app, |deps| {
            editor_save_routed(deps, &id, &text, &base_hash, line_ends)
        })
    })
    .await
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SavedAs {
    Saved {
        id: String,
        path: String,
        base: EditBase,
    },
    Cancelled,
}

pub const DIRTY_TARGET: &str = "is open with unsaved changes; save or discard it first";
pub const FOLDER_TARGET: &str = "A folder with that name is already there";
pub const NO_FOLDER: &str = "That folder is no longer there";

/// Writes the id's text to `target`, the save dialog's answer (`None`: cancelled), as the
/// editor saves, and grants the new file.
#[allow(clippy::too_many_arguments)]
pub fn editor_save_as_with(
    state: &ViewerState,
    id: &str,
    text: &str,
    ends: WriteEnds,
    target: Option<&Path>,
    dirty: &[String],
    known: &[PathBuf],
    roots: &Roots,
) -> Result<SavedAs, String> {
    let Some(target) = target else {
        return Ok(SavedAs::Cancelled);
    };
    let encoding = source_encoding(state, id)?;
    let real = save_as_target(target, dirty, known, roots)?;
    let bytes = encode(text, encoding, write_ends(ends));
    let stamp = write_target(&real, &bytes)?;
    let shown = crate::links::plain_form(real.clone());
    let (new_id, granted) = match real.parent() {
        Some(folder) if check_known(&folder.to_string_lossy(), known).is_ok() => state.admit(
            &shown.to_string_lossy(),
            &crate::ResolvedPaths::new(1),
            known,
        )?,
        _ => state.admit_picked(&real)?,
    };
    Ok(SavedAs::Saved {
        id: new_id,
        path: crate::links::plain_form(granted.path)
            .to_string_lossy()
            .into_owned(),
        base: edit_base(stamp),
    })
}

// The encoding the id's file is saved in; a file gone since is written as UTF-8.
fn source_encoding(state: &ViewerState, id: &str) -> Result<Encoding, String> {
    let (path, _) = state.path_of(id).ok_or(GONE)?;
    match load(&path, TEXT_LIMIT) {
        Ok(loaded) if loaded.lossy => Err(CANNOT_SAVE.into()),
        Ok(loaded) => Ok(loaded.encoding),
        Err(_) => Ok(Encoding::Utf8),
    }
}

// The dialog's answer as the act will name it: its folder canonical, its name never resolved.
fn save_as_target(
    target: &Path,
    dirty: &[String],
    known: &[PathBuf],
    roots: &Roots,
) -> Result<PathBuf, String> {
    let refused = || CANNOT_SAVE.to_string();
    if !target.is_absolute() || target.components().any(|c| c == Component::ParentDir) {
        return Err(refused());
    }
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(refused)?;
    super::files::new_name(name)?;
    let folder = target.parent().ok_or_else(refused)?;
    let folder = std::fs::canonicalize(folder).map_err(|_| NO_FOLDER.to_string())?;
    if !folder.is_dir() {
        return Err(NO_FOLDER.into());
    }
    let real = folder.join(name);
    if in_git(target) || in_git(&real) {
        return Err(IN_GIT.into());
    }
    let routed = |p: &Path| config_route(p, roots, known).is_some();
    if routed(target) || routed(&real) {
        return Err(super::files::CONFIG.into());
    }
    match std::fs::symlink_metadata(&real) {
        Ok(meta) if meta.is_dir() => return Err(FOLDER_TARGET.into()),
        Ok(meta) if !meta.is_file() => return Err(refused()),
        _ => {}
    }
    let same = |d: &String| {
        let d = Path::new(d);
        d == target
            || d == real
            || std::fs::canonicalize(d)
                .is_ok_and(|d| std::fs::canonicalize(&real).is_ok_and(|r| d == r))
    };
    if dirty.iter().any(same) {
        let name = crate::config::confirm::shown(name, true);
        return Err(format!("{name} {DIRTY_TARGET}"));
    }
    Ok(real)
}

// A new file is created; one the dialog asked to replace is replaced atomically, checked
// against what it held just before.
fn write_target(real: &Path, bytes: &[u8]) -> Result<Stamp, String> {
    if bytes.len() as u64 > TEXT_LIMIT {
        return Err(SAVE_TOO_LARGE.into());
    }
    if std::fs::symlink_metadata(real).is_err() {
        return peroun_edit::save::create(real, bytes, false).map_err(|e| match e {
            EditError::Exists => super::files::EXISTS.to_string(),
            e => save_error(&e).to_string(),
        });
    }
    let base = load(real, TEXT_LIMIT)
        .map_err(|e| save_error(&e))?
        .stamp
        .hash;
    match save(real, bytes, &base, TEXT_LIMIT) {
        Ok(Saved::Written(stamp)) => Ok(stamp),
        Ok(Saved::Conflict { .. }) => Err(CHANGED.into()),
        Err(e) => Err(save_error(&e).into()),
    }
}

#[tauri::command]
pub async fn editor_save_as(
    app: AppHandle,
    id: String,
    text: String,
    line_ends: WriteEnds,
    dirty: Vec<String>,
) -> Result<SavedAs, String> {
    blocking(app, NOT_SAVED, move |app, state| {
        let start = state.path_of(&id).map(|(path, _)| path);
        let picked = pick_target(app, start.as_deref());
        let roots = roots(&crate::config::agent_env(app)?, None);
        let known = known_folders(app);
        editor_save_as_with(
            state,
            &id,
            &text,
            line_ends,
            picked.as_deref(),
            &dirty,
            &known,
            &roots,
        )
    })
    .await
}

// The core's own save dialog, at the file's folder with its name; the system asks before an
// existing file is chosen.
fn pick_target(app: &AppHandle, start: Option<&Path>) -> Option<PathBuf> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app.dialog().file().set_title("Save As");
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    if let Some(folder) = start.and_then(Path::parent) {
        dialog = dialog.set_directory(folder);
    }
    if let Some(name) = start.and_then(Path::file_name) {
        dialog = dialog.set_file_name(name.to_string_lossy());
    }
    dialog.blocking_save_file()?.into_path().ok()
}

#[tauri::command]
pub async fn editor_compare(
    app: AppHandle,
    id: String,
    text: String,
    line_ends: WriteEnds,
) -> Result<FileDiff, String> {
    blocking(app, NO_DIFF, move |app, state| {
        let temp = compare_folder(app).ok_or(NO_DIFF)?;
        with_git(|git| editor_compare_with(state, &id, &text, line_ends, git, &temp))
    })
    .await
}

// The app's own cache folder, never a repository, so no repository's configuration applies.
fn compare_folder(app: &AppHandle) -> Option<PathBuf> {
    static SWEPT: std::sync::Once = std::sync::Once::new();
    let folder = app.path().app_cache_dir().ok()?.join("compare");
    std::fs::create_dir_all(&folder).ok()?;
    let folder = std::fs::canonicalize(&folder).ok()?;
    SWEPT.call_once(|| remove_stale_copies(&folder, STALE_COPY));
    Some(folder)
}

const STALE_COPY: std::time::Duration = std::time::Duration::from_secs(60);

// Copies a crash or a kill left behind; a compare still running is younger than `age`.
fn remove_stale_copies(folder: &Path, age: std::time::Duration) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let ours = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(".peroun-compare-"));
        let old = entry
            .metadata()
            .ok()
            .filter(std::fs::Metadata::is_file)
            .and_then(|meta| meta.modified().ok())
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|since| since >= age);
        if ours && old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known_file() -> (tempfile::TempDir, PathBuf, ViewerState, String) {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        let file = root.join("fake-notes.md");
        std::fs::write(&file, "fake text\n").unwrap();
        let state = ViewerState::default();
        let links = crate::links::ResolvedPaths::new(8);
        let (id, _) = state
            .admit(file.to_str().unwrap(), &links, std::slice::from_ref(&root))
            .unwrap();
        state.record_kind(&id, ViewKind::Code);
        (dir, root, state, id)
    }

    #[test]
    fn a_gone_file_saves_as_a_conflict_without_a_base() {
        let (_dir, root, state, id) = known_file();
        let base = peroun_edit::text::hash_hex(b"fake text\n");
        std::fs::remove_file(root.join("fake-notes.md")).unwrap();
        let known = [root.clone()];
        let outcome = editor_save_with(&state, &id, "mine\n", &base, WriteEnds::Lf, &known);
        assert_eq!(outcome, Ok(SaveOutcome::Conflict { disk: None }));
        assert!(!root.join("fake-notes.md").exists());
        let unknown = editor_save_with(&state, "fake-id", "mine\n", &base, WriteEnds::Lf, &known);
        assert_eq!(unknown, Err(GONE.to_string()));
    }

    #[cfg(unix)]
    #[test]
    fn a_file_the_owner_cannot_write_opens_and_saves_read_only() {
        use std::os::unix::fs::PermissionsExt;
        let (_dir, root, state, id) = known_file();
        state.record_kind(&id, ViewKind::Markdown);
        let file = root.join("fake-notes.md");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o464)).unwrap();
        if std::fs::OpenOptions::new().append(true).open(&file).is_ok() {
            eprintln!("skipped: permission bits do not bind this process");
            return;
        }
        let known = [root.clone()];
        let opened = editor_open_with(&state, &id, &known).unwrap();
        assert!(!opened.writable);
        assert_eq!(opened.read_only.as_deref(), Some(READ_ONLY));
        let base = peroun_edit::text::hash_hex(b"fake text\n");
        let saved = editor_save_with(&state, &id, "mine\n", &base, WriteEnds::Lf, &known);
        assert_eq!(saved, Err(READ_ONLY.to_string()));
        assert_eq!(std::fs::read(&file).unwrap(), b"fake text\n");
    }

    #[cfg(unix)]
    #[test]
    fn save_as_never_splits_a_file_with_other_names() {
        let (_dir, root, state, id) = known_file();
        let target = root.join("fake-target.md");
        let other = root.join("fake-other-name.md");
        std::fs::write(&target, "fake kept\n").unwrap();
        std::fs::hard_link(&target, &other).unwrap();
        let env = peroun_paths::Env {
            os: if cfg!(target_os = "macos") {
                peroun_paths::Os::Macos
            } else {
                peroun_paths::Os::Linux
            },
            home: root.join("home"),
            vars: std::collections::HashMap::new(),
            path: Vec::new(),
        };
        let roots = roots(&env, Some(root.as_path()));
        let known = [root.clone()];
        let saved = editor_save_as_with(
            &state,
            &id,
            "mine\n",
            WriteEnds::Lf,
            Some(&target),
            &[],
            &known,
            &roots,
        );
        assert_eq!(saved.err().as_deref(), Some(LINKED));
        assert_eq!(std::fs::read(&target).unwrap(), b"fake kept\n");
        assert_eq!(std::fs::read(&other).unwrap(), b"fake kept\n");
    }

    #[test]
    fn only_old_compare_copies_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join(".peroun-compare-old.tmp");
        let other = dir.path().join("fake-other.tmp");
        std::fs::write(&old, "x").unwrap();
        std::fs::write(&other, "x").unwrap();
        remove_stale_copies(dir.path(), std::time::Duration::from_secs(3600));
        assert!(old.exists(), "a young copy is kept");
        remove_stale_copies(dir.path(), std::time::Duration::ZERO);
        assert!(!old.exists());
        assert!(other.exists());
    }
}
