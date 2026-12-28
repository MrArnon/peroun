use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::viewer::access::ViewerState;
use crate::viewer::read::file_facts;
use crate::viewer::{NOT_AVAILABLE, ViewerFile};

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
        self.claim_where(|g| g == path).is_some()
    }

    // The page holds each path as text, so a name that is not UTF-8 comes back in its lossy form.
    fn claim_text(&self, text: &str) -> Option<PathBuf> {
        self.claim_where(|g| g == Path::new(text))
            .or_else(|| self.claim_where(|g| g.to_str().is_none() && g.to_string_lossy() == text))
    }

    fn claim_where(&self, matches: impl Fn(&Path) -> bool) -> Option<PathBuf> {
        let mut guard = self.lock();
        let p = &mut *guard;
        for list in [&mut p.given, &mut p.recorded] {
            if let Some(at) = list.iter().position(|g| matches(g)) {
                return Some(list.remove(at));
            }
        }
        None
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
        let path = cwd.join(given);
        if path.as_os_str().as_encoded_bytes().len() <= OUTSIDE_PATH_MAX {
            add(&mut found, &path);
        }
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
    match path.to_str().and_then(strip_verbatim) {
        Some(text) => PathBuf::from(text),
        None => path,
    }
}

/// The plain form of a verbatim path, only where it names the same file.
#[cfg(any(windows, test))]
fn strip_verbatim(text: &str) -> Option<String> {
    let (plain, parts) = if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        (format!(r"\\{rest}"), rest)
    } else {
        let rest = text.strip_prefix(r"\\?\")?;
        if rest.as_bytes().get(1) != Some(&b':') {
            return None;
        }
        (rest.to_owned(), rest.get(2..)?)
    };
    let short = plain.encode_utf16().count() < 260;
    (short && parts.split('\\').filter(|p| !p.is_empty()).all(plain_part)).then_some(plain)
}

#[cfg(any(windows, test))]
fn plain_part(part: &str) -> bool {
    const RESERVED: [&str; 6] = ["AUX", "NUL", "PRN", "CON", "CONIN$", "CONOUT$"];
    let stem = part.split('.').next().unwrap_or("").trim_end();
    !part.ends_with(['.', ' '])
        && !part.bytes().any(|c| {
            matches!(
                c,
                0..=31 | b'<' | b'>' | b':' | b'"' | b'/' | b'|' | b'?' | b'*'
            )
        })
        && !RESERVED.iter().any(|r| stem.eq_ignore_ascii_case(r))
        && !numbered_device(stem)
}

#[cfg(any(windows, test))]
fn numbered_device(stem: &str) -> bool {
    let mut chars = stem.chars();
    let name: String = chars.by_ref().take(3).collect();
    let digit = chars
        .next()
        .is_some_and(|c| matches!(c, '0'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}'));
    digit
        && chars.next().is_none()
        && (name.eq_ignore_ascii_case("COM") || name.eq_ignore_ascii_case("LPT"))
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
    let claimed = if path.is_empty() {
        None
    } else {
        log.claim_text(path)
    };
    let Some(given) = claimed else {
        return Err(NOT_FROM_OUTSIDE.into());
    };
    if std::fs::metadata(&given).is_ok_and(|m| m.is_dir()) {
        return Err(FOLDER_FROM_OUTSIDE.into());
    }
    let (id, granted) = state.admit_dropped(&given)?;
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
pub async fn viewer_open_outside(app: AppHandle, path: String) -> Result<ViewerFile, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let viewer = app.try_state::<ViewerState>().ok_or(NOT_AVAILABLE)?;
        let log = app.try_state::<OutsideLog>().ok_or(NOT_AVAILABLE)?;
        open_outside_with(&viewer, &log, &path)
    })
    .await
    .map_err(|_| NOT_AVAILABLE.to_string())?
}

#[cfg(test)]
mod tests {
    use super::strip_verbatim;

    #[test]
    fn verbatim_paths_turn_plain_when_they_name_the_same_file() {
        let plain = strip_verbatim;
        assert_eq!(
            plain(r"\\?\C:\fake\notes.txt").as_deref(),
            Some(r"C:\fake\notes.txt")
        );
        assert_eq!(
            plain(r"\\?\UNC\fakehost\share\a b.txt").as_deref(),
            Some(r"\\fakehost\share\a b.txt")
        );
        for kept in [
            r"\\?\C:\fake\notes.",
            r"\\?\C:\fake \notes.txt",
            r"\\?\C:\fake\nul.txt",
            r"\\?\C:\fake\Com1",
            r"\\?\C:\fake\..\notes.txt",
            r"\\?\C:\fake\a?b.txt",
            r"\\?\UNC\fakehost\share\aux",
            r"\\?\Volume{fake}\notes.txt",
            r"\\?\C:\fake\CONIN$",
            r"\\?\C:\fake\conout$.txt",
            r"\\?\C:\fake\COM¹.txt",
            r"\\?\C:\fake\LPT³",
            r"\\?\C:\fake\COM0",
            r"\\?\C:\fake\lpt0.log",
        ] {
            assert_eq!(plain(kept), None, "{kept}");
        }
        let long = format!(r"\\?\C:\{}", "a".repeat(257));
        assert_eq!(plain(&long), None);
        assert!(plain(&format!(r"\\?\C:\{}", "a".repeat(256))).is_some());
        assert!(plain(r"\\?\C:\fake\console.txt").is_some());
    }
}
