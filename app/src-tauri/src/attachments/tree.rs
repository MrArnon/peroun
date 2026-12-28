use std::path::{Path, PathBuf};

use tauri::AppHandle;

use super::{AttachError, Attachment};
use crate::known_folder::{NOT_KNOWN, check_known};
use crate::links::resolve_inside;

pub const TREE_ATTACH_MAX: usize = 20;

/// The canonical form of each path when every one lies inside a known folder; links are
/// resolved first, so one that leads out is refused. The count is checked before any path.
pub fn admit_tree_paths(paths: &[String], known: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    if paths.len() > TREE_ATTACH_MAX {
        return Err(format!(
            "Up to {TREE_ATTACH_MAX} files or folders at a time from the tree."
        ));
    }
    let roots: Vec<PathBuf> = known
        .iter()
        .filter_map(|k| check_known(&k.to_string_lossy(), known).ok())
        .collect();
    paths.iter().map(|p| admit(p, &roots)).collect()
}

fn admit(path: &str, roots: &[PathBuf]) -> Result<PathBuf, String> {
    let given = Path::new(path);
    if !given.is_absolute() || std::fs::symlink_metadata(given).is_err() {
        return Err(AttachError::NotFound.into());
    }
    let folder = if given.is_dir() {
        Some(given)
    } else {
        given.parent()
    };
    let folder = folder.ok_or_else(|| NOT_KNOWN.to_string())?;
    check_known(&folder.to_string_lossy(), roots)?;
    roots
        .iter()
        .find_map(|root| resolve_inside(root, path))
        .ok_or_else(|| NOT_KNOWN.to_string())
}

#[tauri::command]
pub async fn attachment_add_tree_paths(
    app: AppHandle,
    key: String,
    paths: Vec<String>,
) -> Result<Vec<Attachment>, String> {
    super::open_session(&app, &key)?;
    let admitted = admit_tree_paths(&paths, &crate::known_folders(&app))?;
    super::add_blocking(app, key, admitted).await
}
