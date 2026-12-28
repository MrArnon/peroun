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

/// Opens the dropped files the drop log still holds, the first [`DROP_OPEN_MAX`] of them, each
/// granted as its own root (`ViewerState::admit_dropped`); folders and anything else are counted. The whole drop is claimed before
/// any path is read, so a path the system did not drop refuses it untouched; the files past the cap
/// go back to the log as a new drop, with a new window.
pub fn open_dropped_with(
    state: &ViewerState,
    drops: &DropLog,
    paths: &[PathBuf],
    now: Instant,
) -> Result<DroppedOpen, String> {
    drops.claim(paths, now).map_err(|e| claim_line(&e))?;
    let mut files = Vec::new();
    let mut past_cap = Vec::new();
    let (mut folders, mut refused) = (0u32, 0u32);
    for path in paths {
        match dropped_kind(path) {
            Dropped::File if files.len() >= DROP_OPEN_MAX => past_cap.push(path.clone()),
            Dropped::File => files.push(path),
            Dropped::Folder => folders += 1,
            Dropped::Other => refused += 1,
        }
    }
    let more = u32::try_from(past_cap.len()).unwrap_or(u32::MAX);
    if !past_cap.is_empty() {
        drops.record(past_cap, now);
    }

    let mut opened = Vec::with_capacity(files.len());
    let mut failed = None;
    for path in files {
        match state
            .admit_dropped(path)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn files(dir: &Path, n: usize) -> Vec<PathBuf> {
        (0..n)
            .map(|i| {
                let p = dir.join(format!("fake-{i:02}.txt"));
                std::fs::write(&p, "fake text").unwrap();
                p
            })
            .collect()
    }

    #[test]
    fn an_undropped_file_past_the_cap_refuses_the_drop() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = std::fs::canonicalize(tmp.path()).unwrap();
        let mut sent = files(&dir, DROP_OPEN_MAX + 1);
        let undropped = sent.pop().unwrap();
        let (state, log, now) = (ViewerState::default(), DropLog::default(), Instant::now());
        log.record(sent.clone(), now);

        let mut probe = sent.clone();
        probe.push(undropped);
        assert_eq!(
            open_dropped_with(&state, &log, &probe, now),
            Err(DROP_AGAIN.into())
        );

        let got = open_dropped_with(&state, &log, &sent, now).unwrap();
        assert_eq!((got.opened.len(), got.more), (DROP_OPEN_MAX, 0));
    }

    #[test]
    fn files_past_the_cap_open_once() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = std::fs::canonicalize(tmp.path()).unwrap();
        let sent = files(&dir, DROP_OPEN_MAX + 1);
        let (state, log, now) = (ViewerState::default(), DropLog::default(), Instant::now());
        log.record(sent.clone(), now);

        assert_eq!(open_dropped_with(&state, &log, &sent, now).unwrap().more, 1);
        let rest = &sent[DROP_OPEN_MAX..];
        assert_eq!(
            open_dropped_with(&state, &log, rest, now)
                .unwrap()
                .opened
                .len(),
            1
        );
        assert_eq!(
            open_dropped_with(&state, &log, rest, now),
            Err(DROP_AGAIN.into())
        );
        assert_eq!(
            open_dropped_with(&state, &log, &sent[..1], now),
            Err(DROP_AGAIN.into())
        );
    }
}
