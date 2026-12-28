use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use tauri::State;

use crate::viewer::ViewerFile;
use crate::viewer::access::ViewerState;
use crate::viewer::read::file_facts;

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

/// Paths the system asked Peroun to open, until the page opens them.
#[derive(Debug, Default)]
pub struct OutsideLog {
    inner: Mutex<Pending>,
}

#[derive(Debug, Default)]
struct Pending {
    recorded: Vec<PathBuf>,
    // What the last take gave and the page has not opened yet.
    given: Vec<PathBuf>,
    folders: usize,
}

impl OutsideLog {
    fn lock(&self) -> MutexGuard<'_, Pending> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn record(&self, found: Found) -> usize {
        let mut p = self.lock();
        p.folders = p.folders.saturating_add(found.folders);
        let (mut kept, mut refused) = (0, 0);
        for path in found.paths {
            if p.recorded.contains(&path) {
                kept += 1;
            } else if let Some(at) = p.given.iter().position(|g| *g == path) {
                p.given.remove(at);
                p.recorded.push(path);
                kept += 1;
            } else if p.recorded.len() + p.given.len() >= OUTSIDE_PENDING_MAX {
                refused += 1;
            } else {
                p.recorded.push(path);
                kept += 1;
            }
        }
        if refused > 0 {
            eprintln!(
                "files from outside: {refused} not kept, {OUTSIDE_PENDING_MAX} already wait to open"
            );
        }
        kept
    }

    pub fn take(&self) -> (Vec<PathBuf>, usize) {
        let mut p = self.lock();
        let paths = std::mem::take(&mut p.recorded);
        p.given.clone_from(&paths);
        (paths, std::mem::take(&mut p.folders))
    }

    pub fn claim(&self, path: &Path) -> bool {
        let mut guard = self.lock();
        let p = &mut *guard;
        for list in [&mut p.given, &mut p.recorded] {
            if let Some(at) = list.iter().position(|g| g == path) {
                list.remove(at);
                return true;
            }
        }
        false
    }
}

pub fn paths_from_args(args: &[OsString], cwd: &Path) -> Found {
    let mut found = Found::default();
    for arg in args {
        let bytes = arg.as_encoded_bytes();
        if bytes.is_empty() || bytes.starts_with(b"-") || bytes.len() > OUTSIDE_PATH_MAX {
            continue;
        }
        // Drops `.` parts and repeated separators, which a long argument may hold.
        let given: PathBuf = Path::new(arg).components().collect();
        add(&mut found, &cwd.join(given));
    }
    found
}

pub fn paths_from_urls(urls: &[url::Url]) -> Found {
    let mut found = Found::default();
    for url in urls.iter().filter(|u| u.scheme() == "file") {
        if let Ok(path) = url.to_file_path()
            && path.as_os_str().as_encoded_bytes().len() <= OUTSIDE_PATH_MAX
        {
            add(&mut found, &path);
        }
    }
    found
}

fn add(found: &mut Found, path: &Path) {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_dir() => found.folders += 1,
        Ok(meta) if meta.is_file() => {
            if let Ok(real) = std::fs::canonicalize(path) {
                let real = plain(real);
                if !found.paths.contains(&real) {
                    found.paths.push(real);
                }
            }
        }
        _ => {}
    }
}

#[cfg(windows)]
fn plain(path: PathBuf) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path;
    };
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\")
        && rest.as_bytes().get(1) == Some(&b':')
    {
        return PathBuf::from(rest);
    }
    path
}

#[cfg(not(windows))]
fn plain(path: PathBuf) -> PathBuf {
    path
}

pub fn open_outside_with(
    state: &ViewerState,
    log: &OutsideLog,
    path: &str,
) -> Result<ViewerFile, String> {
    let given = Path::new(path);
    if path.is_empty() || !log.claim(given) {
        return Err(NOT_FROM_OUTSIDE.into());
    }
    if std::fs::metadata(given).is_ok_and(|m| m.is_dir()) {
        return Err(FOLDER_FROM_OUTSIDE.into());
    }
    let (id, granted) = state.admit_dropped(given)?;
    let file = file_facts(id.clone(), &granted, &[]).inspect_err(|_| state.close(&id))?;
    state.record_kind(&id, file.kind.clone());
    Ok(file)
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
