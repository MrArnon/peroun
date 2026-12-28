//! The sizes and times of the files a poll compares, for the levels and folders it watches.

use std::collections::HashSet;
use std::fs::Metadata;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use crate::limits::MAX_WATCHED_FILES;
use crate::scan::walk_paths;
use crate::{ItemKind, Level, Roots};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStamp {
    pub path: PathBuf,
    pub level: Level,
    pub kind: ItemKind,
    pub bytes: u64,
    pub modified_ms: u64,
}

fn modified_ms(meta: &Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The user level's files, then each folder's project and local files, each part by path.
pub fn stamps(roots: &Roots, folders: &[PathBuf]) -> Vec<FileStamp> {
    let mut out: Vec<FileStamp> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut keep = |walked: Vec<(PathBuf, Level, ItemKind, Metadata)>,
                    levels: &[Level],
                    out: &mut Vec<FileStamp>| {
        let mut part: Vec<FileStamp> = walked
            .into_iter()
            .filter(|(_, level, kind, _)| *kind != ItemKind::Memory && levels.contains(level))
            .filter(|(path, ..)| seen.insert(path.clone()))
            .map(|(path, level, kind, meta)| FileStamp {
                path,
                level,
                kind,
                bytes: meta.len(),
                modified_ms: modified_ms(&meta),
            })
            .collect();
        part.sort_by(|a, b| a.path.cmp(&b.path));
        out.extend(part);
    };
    let shared = Roots {
        project: None,
        ..roots.clone()
    };
    keep(
        walk_paths(&shared, true, MAX_WATCHED_FILES),
        &[Level::User],
        &mut out,
    );
    let mut done: HashSet<&PathBuf> = HashSet::new();
    for folder in folders {
        let left = MAX_WATCHED_FILES.saturating_sub(out.len());
        if left == 0 {
            break;
        }
        if !done.insert(folder) {
            continue;
        }
        let with_project = Roots {
            project: Some(folder.clone()),
            ..shared.clone()
        };
        keep(
            walk_paths(&with_project, false, left),
            &[Level::Project, Level::Local],
            &mut out,
        );
    }
    out
}
