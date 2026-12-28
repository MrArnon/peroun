//! Files dropped on a pane, opened once the core's drop log names them.

use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::NOT_AVAILABLE;
use super::ViewerFile;
use super::access::{Granted, ViewerState};
use super::limits::{DROP_AGAIN, DROP_OPEN_MAX};
use super::read::file_facts;
use crate::{AttachError, AttachmentState, DropLog};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DroppedOpen {
    pub opened: Vec<ViewerFile>,
    pub folders: u32,
    pub refused: u32,
    pub more: u32,
}

/// The line for a drop the log does not hold.
pub fn claim_line(error: &AttachError) -> &'static str {
    match error {
        AttachError::NotDropped => DROP_AGAIN,
        _ => NOT_AVAILABLE,
    }
}

enum Dropped {
    File,
    Folder,
    Other,
}

fn dropped_kind(path: &Path) -> Dropped {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() => Dropped::File,
        Ok(meta) if meta.is_dir() => Dropped::Folder,
        _ => Dropped::Other,
    }
}

// Recorded as the dialog's open records it.
fn facts(state: &ViewerState, (id, granted): (String, Granted)) -> Result<ViewerFile, String> {
    let file = file_facts(id.clone(), &granted, &[]).inspect_err(|_| state.close(&id))?;
    state.record_kind(&id, file.kind.clone());
    Ok(file)
}

/// Opens the dropped files the drop log still holds, the first [`DROP_OPEN_MAX`] of them, each as
/// granted as a picked file; folders and anything else are counted. Everything but the files past the cap
/// is claimed at once, so a path the system did not drop refuses the whole drop.
pub fn open_dropped_with(
    state: &ViewerState,
    drops: &DropLog,
    paths: &[PathBuf],
    now: Instant,
) -> Result<DroppedOpen, String> {
    let mut claimed = Vec::new();
    let mut files = Vec::new();
    let (mut folders, mut refused, mut more) = (0u32, 0u32, 0u32);
    for path in paths {
        match dropped_kind(path) {
            Dropped::File if files.len() >= DROP_OPEN_MAX => {
                more += 1;
                continue;
            }
            Dropped::File => files.push(path),
            Dropped::Folder => folders += 1,
            Dropped::Other => refused += 1,
        }
        claimed.push(path.clone());
    }
    drops.claim(&claimed, now).map_err(|e| claim_line(&e))?;

    let mut opened = Vec::with_capacity(files.len());
    let mut failed = None;
    for path in files {
        match state
            .admit_picked(path)
            .and_then(|admitted| facts(state, admitted))
        {
            Ok(file) => opened.push(file),
            Err(line) => {
                refused += 1;
                failed.get_or_insert(line);
            }
        }
    }
    match failed {
        Some(line) if opened.is_empty() && folders == 0 => Err(line),
        _ => Ok(DroppedOpen {
            opened,
            folders,
            refused,
            more,
        }),
    }
}

#[tauri::command]
pub async fn viewer_open_dropped(
    app: AppHandle,
    paths: Vec<PathBuf>,
) -> Result<DroppedOpen, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let viewer = app.try_state::<ViewerState>().ok_or(NOT_AVAILABLE)?;
        let attachments = app.try_state::<AttachmentState>().ok_or(NOT_AVAILABLE)?;
        open_dropped_with(&viewer, &attachments.drops, &paths, Instant::now())
    })
    .await
    .map_err(|_| NOT_AVAILABLE.to_string())?
}
