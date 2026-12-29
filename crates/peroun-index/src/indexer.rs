use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::PathBuf;

use anyhow::Result;

use crate::parse::parse_line;
use crate::read::read_new_lines_limited;
use crate::scan::{FileRole, SessionFile, classify, discover};
use crate::session::Accumulator;
use crate::store::{FileState, Store};

pub const PARSER_VERSION: u32 = 2;

const CHUNK_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub files_seen: u32,
    pub files_changed: u32,
    pub files_removed: u32,
    pub bytes_read: u64,
    pub malformed_lines: u32,
}

#[derive(Debug)]
pub struct Indexer {
    store: Store,
    projects_dirs: Vec<PathBuf>,
    chunk_bytes: u64,
    errors: Vec<(PathBuf, String)>,
}

// File I/O problems skip one file; store errors abort the sync.
enum Failure {
    Io(io::Error),
    Fatal(anyhow::Error),
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Failure::Io(e)
    }
}

impl From<anyhow::Error> for Failure {
    fn from(e: anyhow::Error) -> Self {
        Failure::Fatal(e)
    }
}

impl Indexer {
    pub fn new(store: Store, projects_dir: PathBuf) -> Self {
        Self::with_dirs(store, vec![projects_dir])
    }

    /// An indexer over several projects folders, the first the owner's own.
    pub fn with_dirs(store: Store, projects_dirs: Vec<PathBuf>) -> Self {
        Self {
            store,
            projects_dirs,
            chunk_bytes: CHUNK_BYTES,
            errors: Vec::new(),
        }
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Indexes `dir` too from the next sync on.
    pub fn add_dir(&mut self, dir: PathBuf) {
        if !self.projects_dirs.contains(&dir) {
            self.projects_dirs.push(dir);
        }
    }

    /// Files skipped by the most recent sync because of an I/O error, with the error text.
    pub fn last_errors(&self) -> &[(PathBuf, String)] {
        &self.errors
    }

    fn ensure_parser_version(&mut self) -> Result<()> {
        if self.store.parser_version()? != Some(PARSER_VERSION) {
            self.store.clear()?;
            self.store.set_parser_version(PARSER_VERSION)?;
        }
        Ok(())
    }

    pub fn sync_all(&mut self) -> Result<SyncReport> {
        self.sync_all_with_progress(|_, _| {})
    }

    /// Like [`Indexer::sync_all`]; `progress(done, total)` runs once with `done == 0` after
    /// discovery and again after each file.
    pub fn sync_all_with_progress(
        &mut self,
        mut progress: impl FnMut(u32, u32),
    ) -> Result<SyncReport> {
        self.errors.clear();
        self.ensure_parser_version()?;
        let mut files = Vec::new();
        for (i, dir) in self.projects_dirs.iter().enumerate() {
            match discover(dir) {
                Ok(found) => files.extend(found),
                Err(e) if i == 0 => return Err(e.into()),
                Err(_) => {}
            }
        }
        let mut report = SyncReport::default();
        let present: HashSet<PathBuf> = files.iter().map(|f| f.path.clone()).collect();
        let total = u32::try_from(files.len()).unwrap_or(u32::MAX);
        progress(0, total);
        for (i, file) in files.iter().enumerate() {
            self.sync_file(file, &mut report)?;
            progress(u32::try_from(i + 1).unwrap_or(u32::MAX), total);
        }
        for tracked in self.store.tracked_files()? {
            let ours = self.projects_dirs.iter().any(|d| tracked.starts_with(d));
            if ours && !present.contains(&tracked) {
                self.store.remove_file(&tracked)?;
                report.files_removed += 1;
            }
        }
        Ok(report)
    }

    /// Syncs only the given files. Passing exactly the projects directory (as the watcher does
    /// after an error or rescan) performs a full [`Indexer::sync_all`].
    pub fn sync_paths(&mut self, paths: &[PathBuf]) -> Result<SyncReport> {
        if self.projects_dirs.iter().any(|d| paths.contains(d)) {
            return self.sync_all();
        }
        self.errors.clear();
        self.ensure_parser_version()?;
        let mut report = SyncReport::default();
        for path in paths {
            let Some(file) = self.projects_dirs.iter().find_map(|d| classify(d, path)) else {
                continue;
            };
            if path.is_file() {
                self.sync_file(&file, &mut report)?;
            } else if self.store.file_state(path)?.is_some() {
                self.store.remove_file(path)?;
                report.files_removed += 1;
            }
        }
        Ok(report)
    }

    fn sync_file(&mut self, file: &SessionFile, report: &mut SyncReport) -> Result<()> {
        let mut local = SyncReport::default();
        match self.read_file(file, &mut local) {
            Ok(()) => {}
            Err(Failure::Fatal(e)) => return Err(e),
            Err(Failure::Io(e)) => self.errors.push((file.path.clone(), e.to_string())),
        }
        report.files_seen += local.files_seen;
        report.files_changed += local.files_changed;
        report.bytes_read += local.bytes_read;
        report.malformed_lines += local.malformed_lines;
        Ok(())
    }

    fn read_file(&mut self, file: &SessionFile, report: &mut SyncReport) -> Result<(), Failure> {
        let len = match fs::metadata(&file.path) {
            Ok(m) => m.len(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        report.files_seen += 1;
        let state = self.store.file_state(&file.path)?;
        let mut offset = state.map_or(0, |s| s.offset);
        if state.is_some() && offset == len {
            return Ok(());
        }
        let mut have_state = state.is_some();
        let mut acc: Option<Accumulator> = None;
        let mut changed = false;
        loop {
            let read = match read_new_lines_limited(&file.path, offset, self.chunk_bytes) {
                Ok(r) => r,
                Err(e) if e.kind() == io::ErrorKind::NotFound => break,
                Err(e) => return Err(e.into()),
            };
            if read.reset {
                self.store.forget_session(&file.id)?;
                have_state = false;
                acc = None;
                changed = true;
            }
            let base = if read.reset { 0 } else { offset };
            let consumed = read.new_offset - base;
            if consumed == 0 {
                break;
            }
            changed = true;
            report.bytes_read += consumed;
            let acc = match &mut acc {
                Some(a) => a,
                None => acc.insert(self.start_accumulator(file, have_state)?),
            };
            let before = acc.meta().malformed_lines;
            for line in &read.lines {
                acc.apply(&parse_line(line));
            }
            let meta = acc.meta();
            report.malformed_lines += meta.malformed_lines - before;
            let prompts = acc.take_new_prompts();
            self.store.put_session(
                &meta,
                &prompts,
                FileState {
                    offset: read.new_offset,
                    size: len,
                },
            )?;
            have_state = true;
            offset = read.new_offset;
        }
        if changed {
            report.files_changed += 1;
        }
        Ok(())
    }

    fn start_accumulator(&mut self, file: &SessionFile, have_state: bool) -> Result<Accumulator> {
        let stored = self.store.get(&file.id)?;
        if have_state && let Some(meta) = stored {
            return Ok(Accumulator::from_meta(meta));
        }
        if stored.is_some() {
            self.store.forget_session(&file.id)?;
        }
        let parent = match &file.role {
            FileRole::Session => None,
            FileRole::Subagent { parent_session_id } => Some(parent_session_id.clone()),
        };
        Ok(Accumulator::new(file.id.clone(), parent, file.path.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn user(text: &str) -> String {
        json!({"type":"user","timestamp":"2026-01-01T10:00:00Z","message":{"content":text}})
            .to_string()
    }

    fn write_lines(path: &std::path::Path, n: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let body: String = (0..n)
            .map(|i| user(&format!("question {i}")) + "\n")
            .collect();
        fs::write(path, body).unwrap();
    }

    #[test]
    fn chunked_sync_matches_single_chunk() {
        let tmp = tempfile::tempdir().unwrap();
        let projects = tmp.path().join("projects");
        let file = projects.join("p").join("s.jsonl");
        write_lines(&file, 20);
        let len = fs::metadata(&file).unwrap().len();

        let mut chunked = Indexer::new(Store::open_in_memory().unwrap(), projects.clone());
        chunked.chunk_bytes = 100;
        let report = chunked.sync_all().unwrap();
        assert_eq!(report.bytes_read, len);
        assert_eq!(report.files_changed, 1);
        let meta = chunked.store().get("s").unwrap().unwrap();
        assert_eq!(meta.user_messages, 20);
        assert_eq!(chunked.store().search("question", 50).unwrap().len(), 1);
        let state = chunked.store().file_state(&file).unwrap().unwrap();
        assert_eq!(state.offset, len);
        assert_eq!(chunked.sync_all().unwrap().bytes_read, 0);
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_file_is_skipped_and_reported() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let projects = tmp.path().join("projects");
        let good = projects.join("p").join("a.jsonl");
        let bad = projects.join("p").join("b.jsonl");
        write_lines(&good, 2);
        write_lines(&bad, 2);
        fs::set_permissions(&bad, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::File::open(&bad).is_ok() {
            return;
        }
        let mut ix = Indexer::new(Store::open_in_memory().unwrap(), projects);
        let report = ix.sync_all().unwrap();
        fs::set_permissions(&bad, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(report.files_changed, 1);
        assert!(ix.store().get("a").unwrap().is_some());
        assert!(ix.store().get("b").unwrap().is_none());
        assert_eq!(ix.last_errors().len(), 1);
        assert_eq!(ix.last_errors()[0].0, bad);
        ix.sync_all().unwrap();
        assert!(ix.last_errors().is_empty());
        assert!(ix.store().get("b").unwrap().is_some());
    }

    #[test]
    fn existing_session_without_file_row_is_not_duplicated() {
        let tmp = tempfile::tempdir().unwrap();
        let projects = tmp.path().join("projects");
        let file = projects.join("p").join("s.jsonl");
        write_lines(&file, 3);
        let mut ix = Indexer::new(Store::open_in_memory().unwrap(), projects);
        let stale = crate::SessionMeta {
            id: "s".to_string(),
            title: "stale".to_string(),
            file: tmp.path().join("old.jsonl"),
            user_messages: 9,
            ..crate::SessionMeta::default()
        };
        let state = FileState { offset: 1, size: 1 };
        ix.store
            .put_session(&stale, &["legacyword".to_string()], state)
            .unwrap();
        ix.sync_all().unwrap();
        assert_eq!(ix.store().get("s").unwrap().unwrap().user_messages, 3);
        assert!(ix.store().search("legacyword", 5).unwrap().is_empty());
    }

    #[test]
    fn sync_paths_on_projects_dir_is_full_sync() {
        let tmp = tempfile::tempdir().unwrap();
        let projects = tmp.path().join("projects");
        write_lines(&projects.join("p").join("s.jsonl"), 1);
        let mut ix = Indexer::new(Store::open_in_memory().unwrap(), projects.clone());
        let report = ix.sync_paths(&[projects]).unwrap();
        assert_eq!(report.files_changed, 1);
    }
}
