//! Taking one change of a file back, in the core, saved through the editor's rule.

use std::path::{Component, Path, PathBuf};

use peroun_git::hunks::{ChangeRef, RevertError, changes, revert_text};
use peroun_git::{ChangeStatus, DEFAULT_LIMITS, FileDiff, GitError};
use serde::Serialize;
use tauri::AppHandle;

use super::limits::{REVERT_NEW_FILE, REVERT_OUTSIDE};
use crate::changes::{git_error_message, with_git};
use crate::check_known;
use crate::config::types::ConfigDeps;
use crate::editor::save::{
    CANNOT_SAVE, NOT_SAVED, config_refusal, editor_open_routed, editor_save_routed,
};
use crate::editor::{EditBase, LineEnds, SaveOutcome, WriteEnds};
use crate::viewer::access::watch_page_loads;

pub const REVERT_BINARY: &str = "A binary file cannot be rejected here";
pub const REVERT_MIXED: &str = "This file mixes line ends; save it with one kind first";
pub const REVERT_NOT_SAVED: &str = "Not saved";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RevertOutcome {
    /// `before`: the text to undo with.
    Reverted {
        base: EditBase,
        before: String,
    },
    Moved,
    Changed,
    Refused {
        line: String,
    },
}

fn refused(line: impl Into<String>) -> Result<RevertOutcome, String> {
    Ok(RevertOutcome::Refused { line: line.into() })
}

/// Puts one change of the id's file back as the last commit has it, after checking the hash the
/// view read and the change's fingerprint; `diff` gives the file's whole-file diff.
pub fn change_revert_with(
    deps: &ConfigDeps<'_>,
    id: &str,
    cwd: &str,
    change: &ChangeRef,
    base_hash: &str,
    diff: &dyn Fn(&str, &str) -> Result<FileDiff, String>,
) -> Result<RevertOutcome, String> {
    let roots = deps.roots();
    let ruled = |p: &Path| config_refusal(deps.state, &roots, deps.known, p);
    let opened = match editor_open_routed(deps.viewer, id, deps.known, &roots, &ruled) {
        Ok(opened) => opened,
        Err(line) => return refused(line),
    };
    if !opened.writable {
        return refused(opened.read_only.as_deref().unwrap_or(CANNOT_SAVE));
    }
    if opened.base.hash != base_hash {
        return Ok(RevertOutcome::Changed);
    }
    let Some((path, _)) = deps.viewer.path_of(id) else {
        return refused(CANNOT_SAVE);
    };
    let Some(name) = in_repository(&path, cwd, deps.known) else {
        return refused(REVERT_OUTSIDE);
    };
    let file = match diff(cwd, &name) {
        Ok(file) => file,
        Err(line) => return refused(line),
    };
    if file.binary {
        return refused(REVERT_BINARY);
    }
    if matches!(file.status, ChangeStatus::Added | ChangeStatus::Untracked) {
        return refused(REVERT_NEW_FILE);
    }
    if file.too_large {
        return refused(git_error_message(&GitError::TooLarge));
    }
    let Some(hunk) = file.hunks.iter().find(|hunk| {
        changes(hunk)
            .iter()
            .any(|c| c.fingerprint == change.fingerprint)
    }) else {
        return Ok(RevertOutcome::Moved);
    };
    let text = match revert_text(&opened.text, hunk, change) {
        Ok(text) => text,
        Err(RevertError::Moved) => return Ok(RevertOutcome::Moved),
        Err(RevertError::NewFile) => return refused(REVERT_NEW_FILE),
        Err(RevertError::Binary) => return refused(REVERT_BINARY),
    };
    let ends = match opened.line_ends {
        LineEnds::Crlf => WriteEnds::Crlf,
        LineEnds::Lf | LineEnds::None => WriteEnds::Lf,
        LineEnds::Mixed => return refused(REVERT_MIXED),
    };
    match editor_save_routed(deps, id, &text, base_hash, ends) {
        Ok(SaveOutcome::Saved { base }) => Ok(RevertOutcome::Reverted {
            base,
            before: opened.text,
        }),
        Ok(SaveOutcome::Conflict { .. }) => Ok(RevertOutcome::Changed),
        Ok(SaveOutcome::Cancelled) => refused(REVERT_NOT_SAVED),
        Ok(SaveOutcome::Invalid { problems }) => refused(problems.first().map_or_else(
            || REVERT_NOT_SAVED.to_string(),
            |p| format!("{REVERT_NOT_SAVED}: {}", p.message),
        )),
        Err(line) => refused(line),
    }
}

// The file's path below `cwd`, with `/` between parts, when `cwd` is a known folder that holds
// the file and the file sits in a git repository.
fn in_repository(path: &Path, cwd: &str, known: &[PathBuf]) -> Option<String> {
    let folder = check_known(cwd, known).ok()?;
    let path = std::fs::canonicalize(path).ok()?;
    let rest = path.strip_prefix(&folder).ok()?;
    let parts: Vec<String> = rest
        .components()
        .map(|c| match c {
            Component::Normal(part) => part.to_str().map(str::to_string),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let repository = path
        .ancestors()
        .skip(1)
        .any(|dir| std::fs::symlink_metadata(dir.join(".git")).is_ok());
    (!parts.is_empty() && repository).then(|| parts.join("/"))
}

#[tauri::command]
pub async fn viewer_change_revert(
    app: AppHandle,
    id: String,
    cwd: String,
    change: ChangeRef,
    base_hash: String,
) -> Result<RevertOutcome, String> {
    watch_page_loads(&app);
    tauri::async_runtime::spawn_blocking(move || {
        crate::config::with_deps(&app, |deps| {
            let diff = |cwd: &str, path: &str| {
                let folder = check_known(cwd, deps.known)?;
                with_git(|git| {
                    peroun_git::file_diff_full(&folder, git, path, DEFAULT_LIMITS)
                        .map_err(|e| git_error_message(&e))
                })
            };
            change_revert_with(deps, &id, &cwd, &change, &base_hash, &diff)
        })
    })
    .await
    .map_err(|_| NOT_SAVED.to_string())?
}
