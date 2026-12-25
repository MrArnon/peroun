use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use peroun_git::{DEFAULT_LIMITS, Entry, EntryKind, FileList, GitError};
use peroun_paths::Env;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::known_folder::{check_known, known_folders};

pub const CACHE_TTL: Duration = Duration::from_secs(15);
pub const CACHE_FOLDERS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileMatchKind {
    File,
    Folder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileMatch {
    pub path: String,
    pub kind: FileMatchKind,
}

impl From<Entry> for FileMatch {
    fn from(entry: Entry) -> Self {
        FileMatch {
            path: entry.path,
            kind: match entry.kind {
                EntryKind::File => FileMatchKind::File,
                EntryKind::Folder => FileMatchKind::Folder,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileMatches {
    pub files: Vec<FileMatch>,
    pub truncated: bool,
    pub repo: bool,
}

#[derive(Debug)]
struct Cached {
    folder: PathBuf,
    list: FileList,
    loaded: Instant,
    used: u64,
}

/// One file list per canonical folder, reused for [`CACHE_TTL`]; past [`CACHE_FOLDERS`] the
/// least recently used is dropped.
#[derive(Debug, Default)]
pub struct FileListCache {
    inner: Mutex<(Vec<Cached>, u64)>,
}

impl FileListCache {
    /// The cached list for `folder` while it is fresh, else the result of `load`, which is kept
    /// only when it succeeds.
    pub fn get_or_load(
        &self,
        folder: &Path,
        now: Instant,
        load: impl FnOnce() -> Result<FileList, GitError>,
    ) -> Result<FileList, GitError> {
        {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let (entries, tick) = &mut *guard;
            *tick += 1;
            let tick = *tick;
            if let Some(pos) = entries.iter().position(|c| c.folder == folder) {
                if now.saturating_duration_since(entries[pos].loaded) < CACHE_TTL {
                    entries[pos].used = tick;
                    return Ok(entries[pos].list.clone());
                }
                entries.remove(pos);
            }
        }
        let list = load()?;
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let (entries, tick) = &mut *guard;
        *tick += 1;
        entries.retain(|c| c.folder != folder);
        if entries.len() >= CACHE_FOLDERS
            && let Some(oldest) = (0..entries.len()).min_by_key(|&i| entries[i].used)
        {
            entries.remove(oldest);
        }
        entries.push(Cached {
            folder: folder.to_path_buf(),
            list: list.clone(),
            loaded: now,
            used: *tick,
        });
        Ok(list)
    }
}

/// The git to run, found once; None when only the macOS install stub is there.
pub(crate) fn git_program() -> Option<PathBuf> {
    static GIT: OnceLock<Option<PathBuf>> = OnceLock::new();
    GIT.get_or_init(|| peroun_git::git_program(&Env::current().path))
        .clone()
}

fn load(folder: &Path) -> Result<FileList, GitError> {
    match git_program() {
        Some(git) => peroun_git::list_files(folder, &git, DEFAULT_LIMITS),
        None => peroun_git::walk_files(folder),
    }
}

#[tauri::command]
pub async fn workspace_files(
    app: AppHandle,
    cwd: String,
    query: String,
    limit: u32,
) -> Result<FileMatches, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let folder = check_known(&cwd, &known_folders(&app))?;
        let cache = app.state::<FileListCache>();
        let list = cache
            .get_or_load(&folder, Instant::now(), || load(&folder))
            .map_err(|e| e.to_string())?;
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        Ok(FileMatches {
            files: peroun_git::rank(&list, &query, limit)
                .into_iter()
                .map(FileMatch::from)
                .collect(),
            truncated: list.truncated,
            repo: list.repo,
        })
    })
    .await
    .map_err(|_| "The file list could not be read".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_keep_their_path_and_kind() {
        let file = FileMatch::from(Entry {
            path: "src/a.rs".into(),
            kind: EntryKind::File,
        });
        assert_eq!(file.path, "src/a.rs");
        assert_eq!(file.kind, FileMatchKind::File);
        let folder = FileMatch::from(Entry {
            path: "src".into(),
            kind: EntryKind::Folder,
        });
        assert_eq!(folder.kind, FileMatchKind::Folder);
        assert_eq!(serde_json::to_value(folder).unwrap()["kind"], "folder");
    }

    #[test]
    fn a_plain_folder_is_walked() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src").join("a.rs"), "").unwrap();
        let list = load(dir.path()).unwrap();
        assert!(!list.repo);
        assert!(!list.truncated);
        let mut found: Vec<_> = list
            .entries
            .iter()
            .map(|e| (e.path.as_str(), e.kind))
            .collect();
        found.sort_by_key(|f| f.0);
        assert_eq!(
            found,
            [("src", EntryKind::Folder), ("src/a.rs", EntryKind::File)]
        );
    }
}
