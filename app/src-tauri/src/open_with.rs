use std::ffi::{OsStr, OsString};
use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::NOT_AVAILABLE;
use crate::viewer::access::{GONE, ViewerState};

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
const DEFAULT_PATHEXT: &str = ".COM;.EXE;.BAT;.CMD;.VBS;.VBE;.JS;.JSE;.WSF;.WSH;.MSC";
const NOT_OPENED: &str = "Could not open the file with that app";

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

pub fn open_with_pick_with(
    chooser: &dyn Chooser,
    viewer: &ViewerState,
    id: &str,
) -> Result<OpenWithOutcome, String> {
    let file = viewer.granted_in(id)?.path;
    let meta = std::fs::metadata(&file).map_err(|_| GONE.to_string())?;
    let facts = crate::entry_facts(&file, &meta);
    let program = !facts.is_file || facts.executable || facts.alias;
    // Only Windows decides by extension; elsewhere the chosen app is the point.
    if program
        || (cfg!(windows) && is_windows_program(&file, std::env::var_os("PATHEXT").as_deref()))
    {
        return Err(PROGRAMS_REFUSED.into());
    }
    chooser.pick_and_open(&file)
}

pub fn mac_open_args(app: &Path, file: &Path) -> Vec<OsString> {
    let absolute = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    vec![
        OsString::from("-a"),
        absolute(app).into_os_string(),
        absolute(file).into_os_string(),
    ]
}

pub fn is_windows_program(file: &Path, pathext: Option<&OsStr>) -> bool {
    let Some(name) = file.file_name().map(OsStr::to_string_lossy) else {
        return false;
    };
    // The system drops trailing dots and blanks from a name.
    let Some((_, extension)) = name.trim_end_matches(['.', ' ']).rsplit_once('.') else {
        return false;
    };
    let listed = pathext
        .map(OsStr::to_string_lossy)
        .filter(|list| !list.trim().is_empty());
    let listed = listed.as_deref().unwrap_or(DEFAULT_PATHEXT);
    listed
        .split(';')
        .map(|e| e.trim().trim_start_matches('.'))
        .chain(WINDOWS_PROGRAM_EXTENSIONS.iter().copied())
        .any(|e| !e.is_empty() && e.eq_ignore_ascii_case(extension))
}

struct SystemChooser {
    #[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
    app: AppHandle,
}

impl Chooser for SystemChooser {
    #[cfg(target_os = "macos")]
    fn pick_and_open(&self, file: &Path) -> Result<OpenWithOutcome, String> {
        use std::process::{Command, Stdio};
        use tauri_plugin_dialog::DialogExt;

        let mut dialog = self
            .app
            .dialog()
            .file()
            .set_title("Open with")
            .set_directory("/Applications")
            .add_filter("Applications", &["app"]);
        if let Some(window) = self.app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        let Some(picked) = dialog.blocking_pick_file() else {
            return Ok(OpenWithOutcome::Cancelled);
        };
        let app = picked.into_path().map_err(|_| NOT_OPENED.to_string())?;
        let status = Command::new("/usr/bin/open")
            .args(mac_open_args(&app, file))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        match status {
            Ok(status) if status.success() => Ok(OpenWithOutcome::Opened),
            _ => Err(NOT_OPENED.into()),
        }
    }

    #[cfg(windows)]
    fn pick_and_open(&self, file: &Path) -> Result<OpenWithOutcome, String> {
        let parent = self
            .app
            .get_webview_window("main")
            .and_then(|window| window.hwnd().ok())
            .map_or(0, |hwnd| hwnd.0 as isize);
        match peroun_winproc::open_with::open_with_dialog(parent, file) {
            Ok(true) => Ok(OpenWithOutcome::Opened),
            Ok(false) => Ok(OpenWithOutcome::Cancelled),
            Err(_) => Err(NOT_OPENED.into()),
        }
    }

    #[cfg(not(any(target_os = "macos", windows)))]
    fn pick_and_open(&self, _file: &Path) -> Result<OpenWithOutcome, String> {
        Ok(OpenWithOutcome::Unsupported)
    }
}

// The pickers block, so they run off the main thread.
#[tauri::command]
pub async fn open_with_pick(app: AppHandle, id: String) -> Result<OpenWithOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let viewer = app.try_state::<ViewerState>().ok_or(NOT_AVAILABLE)?;
        let chooser = SystemChooser { app: app.clone() };
        open_with_pick_with(&chooser, &viewer, &id)
    })
    .await
    .map_err(|_| NOT_OPENED.to_string())?
}
