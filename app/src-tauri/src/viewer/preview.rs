//! The system's preview of a file the viewers cannot show: a still image on Windows, the
//! desktop's previewer on Linux.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Output;

use peroun_reader_protocol::limits::{PREVIEW_SIDE, PREVIEW_TIMEOUT};
use peroun_reader_protocol::{Op, png_of};
use tauri::{AppHandle, Manager};

use super::NOT_AVAILABLE;
use super::access::ViewerState;
use super::isolated::ReaderPool;
use super::limits::{PREVIEW_NONE, READER_FAILED};

const PREVIEWER: &str = "org.gnome.NautilusPreviewer";
const BUS_LISTS: [&str; 2] = [
    "org.freedesktop.DBus.ListActivatableNames",
    "org.freedesktop.DBus.ListNames",
];

/// The PNG the system draws for the id's file, in a reader started for this request alone.
pub fn system_preview_with(
    state: &ViewerState,
    pool: &ReaderPool,
    id: &str,
) -> Result<Vec<u8>, String> {
    let granted = state.granted_in(id)?;
    let op = Op::Thumbnail {
        path: granted.path,
        root: granted.root,
        side: PREVIEW_SIDE,
    };
    let ok = pool.one_shot(op, PREVIEW_TIMEOUT).map_err(|line| {
        if line == READER_FAILED {
            PREVIEW_NONE.to_string()
        } else {
            line
        }
    })?;
    png_of(&ok).ok_or_else(|| PREVIEW_NONE.to_string())
}

/// The `gdbus` program when the desktop's previewer answers on the session bus.
pub fn linux_previewer(
    login_path: &OsStr,
    run: &dyn Fn(&Path, &[&str]) -> Option<Output>,
) -> Option<PathBuf> {
    let gdbus = peroun_paths::find_program(&["gdbus"], login_path, None)?;
    // Listing names starts nothing; asking the previewer itself would open its window.
    let quoted = format!("'{PREVIEWER}'");
    let listed = |method: &str| {
        let args = [
            "call",
            "--session",
            "--dest",
            "org.freedesktop.DBus",
            "--object-path",
            "/org/freedesktop/DBus",
            "--method",
            method,
        ];
        run(&gdbus, &args).is_some_and(|out| {
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains(&quoted)
        })
    };
    BUS_LISTS
        .iter()
        .any(|method| listed(method))
        .then_some(gdbus)
}

/// The program and arguments that show `path` in the previewer.
pub fn linux_command(gdbus: &Path, path: &Path) -> Option<(PathBuf, Vec<OsString>)> {
    let uri = url::Url::from_file_path(path).ok()?;
    let args = [
        "call",
        "--session",
        "--dest",
        PREVIEWER,
        "--object-path",
        "/org/gnome/NautilusPreviewer",
        "--method",
        "org.gnome.NautilusPreviewer.ShowFile",
        uri.as_str(),
        "0",
        "false",
    ];
    Some((
        gdbus.to_path_buf(),
        args.iter().map(OsString::from).collect(),
    ))
}

#[tauri::command]
pub async fn viewer_system_preview(
    app: AppHandle,
    id: String,
) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let viewer = app.try_state::<ViewerState>().ok_or(NOT_AVAILABLE)?;
        let pool = app.try_state::<ReaderPool>().ok_or(NOT_AVAILABLE)?;
        system_preview_with(&viewer, &pool, &id).map(tauri::ipc::Response::new)
    })
    .await
    .map_err(|_| NOT_AVAILABLE.to_string())?
}
