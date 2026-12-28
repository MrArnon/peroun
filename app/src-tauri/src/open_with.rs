use std::ffi::{OsStr, OsString};
use std::path::Path;

use serde::Serialize;
use tauri::State;

use crate::NOT_AVAILABLE;
use crate::viewer::access::ViewerState;

pub const PROGRAMS_REFUSED: &str = "Peroun does not open programs; use Show in folder";
pub const WINDOWS_PROGRAM_EXTENSIONS: &[&str] = &[
    "lnk",
    "url",
    "appref-ms",
    "msi",
    "msc",
    "scr",
    "cpl",
    "hta",
    "ps1",
    "vbs",
    "wsf",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum OpenWithOutcome {
    Opened,
    Cancelled,
    Unsupported,
}

pub trait Chooser {
    fn pick_and_open(&self, file: &Path) -> Result<OpenWithOutcome, String>;
}

struct SystemChooser;

impl Chooser for SystemChooser {
    fn pick_and_open(&self, _file: &Path) -> Result<OpenWithOutcome, String> {
        Ok(OpenWithOutcome::Unsupported)
    }
}

pub fn open_with_pick_with(
    _chooser: &dyn Chooser,
    _viewer: &ViewerState,
    _id: &str,
) -> Result<OpenWithOutcome, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn mac_open_args(_app: &Path, _file: &Path) -> Vec<OsString> {
    Vec::new()
}

pub fn is_windows_program(_file: &Path, _pathext: Option<&OsStr>) -> bool {
    false
}

#[tauri::command]
pub fn open_with_pick(
    viewer: State<'_, ViewerState>,
    id: String,
) -> Result<OpenWithOutcome, String> {
    open_with_pick_with(&SystemChooser, &viewer, &id)
}
