//! Files Peroun deleted that still have backups, and their restore.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use peroun_config::limits::{MAX_PATH_CHARS, MAX_SETTINGS_BYTES};
use peroun_config::{ItemKind, Level};
use peroun_edit::text::TEXT_LIMIT;

use super::rulings::refusal;
use super::types::{
    Backup, ConfigDeps, ConfigEntry, DeletedFile, MAX_DELETED_LISTED, Preview, TEXT_TOO_LARGE,
};
use super::write::{check_target, config_route, decode, previewed, ruled};
use crate::viewer::access::GONE;
use crate::viewer::read::{UNREADABLE, display_path};

pub fn deleted_with(deps: &ConfigDeps<'_>) -> Result<Vec<DeletedFile>, String> {
    let roots = deps.roots();
    let backups = &deps.state.backups;
    let mut found: Vec<(ConfigEntry, Vec<Backup>)> = fs::read_dir(backups.dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|folder| recorded_path(&folder.path()))
        .filter(|path| fs::symlink_metadata(path).is_err())
        .filter_map(|path| config_route(&path, &roots, deps.known)?.ok())
        .filter(|entry| refusal(&deps.state.rulings, &entry.path, entry.level).is_none())
        .filter_map(|entry| {
            let list = backups.list(&entry.path);
            (!list.is_empty()).then_some((entry, list))
        })
        .collect();
    found.sort_by(|(a, x), (b, y)| y[0].ms.cmp(&x[0].ms).then_with(|| a.path.cmp(&b.path)));
    found.truncate(MAX_DELETED_LISTED);
    Ok(found
        .into_iter()
        .map(|(entry, backups)| DeletedFile {
            level: entry.level,
            kind: entry.kind,
            label: label_of(&entry),
            path: display_path(&entry.path),
            backups,
            id: deps.state.ids.issue(entry),
        })
        .collect())
}

// The path a backup folder names, when its record is a plain file of a bounded path.
fn recorded_path(folder: &Path) -> Option<PathBuf> {
    if !fs::symlink_metadata(folder).ok()?.is_dir() {
        return None;
    }
    let record = folder.join("path");
    if !fs::symlink_metadata(&record).ok()?.is_file() {
        return None;
    }
    let cap = u64::try_from(MAX_PATH_CHARS * 4 + 1).ok()?;
    let mut bytes = Vec::new();
    File::open(&record)
        .ok()?
        .take(cap)
        .read_to_end(&mut bytes)
        .ok()?;
    let text = String::from_utf8(bytes).ok()?;
    if text.is_empty() || text.chars().count() > MAX_PATH_CHARS {
        return None;
    }
    let path = PathBuf::from(text);
    path.is_absolute().then_some(path)
}

/// A preview that creates the deleted file again with the backup's bytes, reviewed as new.
pub fn restore_deleted_with(
    deps: &ConfigDeps<'_>,
    deleted_id: &str,
    backup_id: &str,
) -> Result<Preview, String> {
    let entry = deps.state.ids.entry(deleted_id).ok_or(GONE)?;
    ruled(deps, &entry.path, entry.level)?;
    check_target(&entry.path, &deps.roots(), deps.known)?;
    let bytes = deps
        .state
        .backups
        .read(&entry.path, backup_id)
        .map_err(|_| UNREADABLE)?;
    if bytes.len() > limit_of(entry.kind) {
        return Err(TEXT_TOO_LARGE.to_string());
    }
    let new = decode(&bytes).ok_or(UNREADABLE)?;
    previewed(
        deps,
        entry,
        None,
        None,
        Some((&new, bytes)),
        None,
        true,
        Vec::new(),
    )
}

fn limit_of(kind: ItemKind) -> usize {
    match kind {
        ItemKind::Settings => MAX_SETTINGS_BYTES,
        _ => usize::try_from(TEXT_LIMIT).unwrap_or(usize::MAX),
    }
}

// The name and level, as a preview labels the file.
fn label_of(entry: &ConfigEntry) -> String {
    let name = entry
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let level = match entry.level {
        Level::Managed => "Managed",
        Level::CommandLine => "Command line",
        Level::Local => "Local",
        Level::Project => "Project",
        Level::User => "User",
    };
    format!("{name} ({level})")
}
