use std::path::PathBuf;

use tauri::AppHandle;

use crate::NOT_AVAILABLE;

/// The files the viewer may read, by id.
#[derive(Default)]
pub struct ViewerState {}

/// A file the access rule admits, and the root it was admitted under.
pub struct Granted {
    pub path: PathBuf,
    pub root: PathBuf,
}

pub fn granted(app: &AppHandle, id: &str) -> Result<Granted, String> {
    let _ = (app, id);
    Err(NOT_AVAILABLE.to_string())
}
