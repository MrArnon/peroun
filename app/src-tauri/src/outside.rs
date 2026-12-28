use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::State;

use crate::NOT_AVAILABLE;
use crate::viewer::ViewerFile;
use crate::viewer::access::ViewerState;

pub const OUTSIDE_PENDING_MAX: usize = 64;
pub const OUTSIDE_FILES_MAX: usize = 20;
pub const OUTSIDE_PATH_MAX: usize = 4096;
pub const NOT_FROM_OUTSIDE: &str = "This file was not opened from outside";
pub const FOLDER_FROM_OUTSIDE: &str =
    "Peroun opens files from outside; add a folder from New session";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub paths: Vec<PathBuf>,
    pub folders: usize,
}

#[derive(Debug, Default)]
pub struct OutsideLog {}

impl OutsideLog {
    pub fn record(&self, _found: Found) -> usize {
        0
    }

    pub fn take(&self) -> (Vec<PathBuf>, usize) {
        (Vec::new(), 0)
    }

    pub fn claim(&self, _path: &Path) -> bool {
        false
    }
}

pub fn paths_from_args(_args: &[OsString], _cwd: &Path) -> Found {
    Found::default()
}

pub fn paths_from_urls(_urls: &[url::Url]) -> Found {
    Found::default()
}

pub fn open_outside_with(
    _state: &ViewerState,
    _log: &OutsideLog,
    _path: &str,
) -> Result<ViewerFile, String> {
    Err(NOT_AVAILABLE.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutsideFiles {
    pub paths: Vec<String>,
    pub folders_skipped: usize,
}

#[tauri::command]
pub fn outside_files_take(log: State<'_, OutsideLog>) -> OutsideFiles {
    let (paths, folders_skipped) = log.take();
    OutsideFiles {
        paths: paths
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
        folders_skipped,
    }
}

#[tauri::command]
pub fn viewer_open_outside(
    viewer: State<'_, ViewerState>,
    log: State<'_, OutsideLog>,
    path: String,
) -> Result<ViewerFile, String> {
    open_outside_with(&viewer, &log, &path)
}
