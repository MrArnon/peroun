//! Files dropped on a pane, opened once the core's drop log names them.

use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::NOT_AVAILABLE;
use super::access::ViewerState;
use super::limits::DROP_AGAIN;
use crate::{AttachError, AttachmentState, DropLog};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DroppedOpen {
    pub opened: Vec<super::ViewerFile>,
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

pub fn open_dropped_with(
    _state: &ViewerState,
    _drops: &DropLog,
    _paths: &[PathBuf],
    _now: Instant,
) -> Result<DroppedOpen, String> {
    Err(NOT_AVAILABLE.to_string())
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
