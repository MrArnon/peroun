//! The system's still image of a file, where the system has one.

use std::path::{Path, PathBuf};

use peroun_reader_protocol::limits::PREVIEW_SIDE;
use peroun_tables::TableError;

pub const PREVIEW_NONE: &str = "The system has no preview for this file";

fn none() -> String {
    PREVIEW_NONE.to_string()
}

fn unreadable() -> String {
    TableError::Unreadable.message().to_string()
}

/// The system's PNG of `path`, a granted file inside `root`, at most `side` (and never more than
/// `PREVIEW_SIDE`) pixels on its longer side and at most `max_bytes` long.
pub fn answer(path: &Path, root: &Path, side: u32, max_bytes: usize) -> Result<Vec<u8>, String> {
    if shell_resolves(path) {
        return Err(none());
    }
    granted(path, root)?;
    let png = draw(path, side.min(PREVIEW_SIDE))?;
    if png.len() > max_bytes {
        return Err(none());
    }
    Ok(png)
}

/// Kinds the shell resolves to another item, or reads a share name from, before it draws.
const SHELL_LINKS: [&str; 4] = ["lnk", "url", "library-ms", "searchconnector-ms"];

/// Whether the system would draw `path` from something it names instead of from the file.
pub fn shell_resolves(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SHELL_LINKS.iter().any(|kind| e.eq_ignore_ascii_case(kind)))
}

/// The reader's grant rules, and the path must name its file directly: no link along it, since
/// the system is asked by path and, on Windows, the opened handle cannot say which file it holds.
fn granted(path: &Path, root: &Path) -> Result<(), String> {
    #[cfg(windows)]
    refuse_cloud(path)?;
    drop(crate::open::check(path, root)?);
    let real = path.canonicalize().map_err(|_| unreadable())?;
    if plain(&real) == plain(path) {
        Ok(())
    } else {
        Err(unreadable())
    }
}

// Checked before the file is opened, so a placeholder the system recalls on open stays where it is.
#[cfg(windows)]
fn refuse_cloud(path: &Path) -> Result<(), String> {
    use std::os::windows::fs::MetadataExt;
    let meta = std::fs::symlink_metadata(path).map_err(|_| unreadable())?;
    if peroun_winproc::thumbnail::is_cloud_placeholder(meta.file_attributes()) {
        Err(none())
    } else {
        Ok(())
    }
}

/// The path without the verbatim `\\?\` prefix canonicalizing gives on Windows.
fn plain(path: &Path) -> PathBuf {
    if cfg!(windows) {
        let text = path.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = text.strip_prefix(r"\\?\")
            && rest.as_bytes().get(1) == Some(&b':')
        {
            return PathBuf::from(rest);
        }
    }
    path.to_path_buf()
}

#[cfg(windows)]
fn draw(path: &Path, side: u32) -> Result<Vec<u8>, String> {
    peroun_winproc::thumbnail::shell_image(path, side).map_err(|_| none())
}

#[cfg(not(windows))]
fn draw(_path: &Path, _side: u32) -> Result<Vec<u8>, String> {
    Err(none())
}
