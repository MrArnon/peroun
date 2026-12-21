use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::PathBuf;

use anyhow::Result;

use crate::parse::parse_line;
use crate::read::read_new_lines;
use crate::scan::{FileRole, SessionFile, classify, discover};
use crate::session::Accumulator;
use crate::store::{FileState, Store};

pub const PARSER_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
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
    projects_dir: PathBuf,
}

impl Indexer {
    pub fn new(store: Store, projects_dir: PathBuf) -> Self {
        Self {
            store,
            projects_dir,
        }
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn sync_all(&mut self) -> Result<SyncReport> {
        if self.store.parser_version()? != Some(PARSER_VERSION) {
            self.store.clear()?;
            self.store.set_parser_version(PARSER_VERSION)?;
        }
        let files = discover(&self.projects_dir)?;
        let mut report = SyncReport::default();
        let present: HashSet<PathBuf> = files.iter().map(|f| f.path.clone()).collect();
        for file in &files {
            self.sync_file(file, &mut report)?;
        }
        for tracked in self.store.tracked_files()? {
            if tracked.starts_with(&self.projects_dir) && !present.contains(&tracked) {
                self.store.remove_file(&tracked)?;
                report.files_removed += 1;
            }
        }
        Ok(report)
    }

    pub fn sync_paths(&mut self, paths: &[PathBuf]) -> Result<SyncReport> {
        let mut report = SyncReport::default();
        for path in paths {
            let Some(file) = classify(&self.projects_dir, path) else {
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
        let len = match fs::metadata(&file.path) {
            Ok(m) => m.len(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        report.files_seen += 1;
        let state = self.store.file_state(&file.path)?;
        let offset = state.map_or(0, |s| s.offset);
        if state.is_some() && offset == len {
            return Ok(());
        }
        let read = match read_new_lines(&file.path, offset) {
            Ok(r) => r,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        let consumed = read.new_offset - if read.reset { 0 } else { offset };
        if consumed == 0 && !read.reset {
            return Ok(());
        }
        if read.reset {
            self.store.forget_session(&file.id)?;
        }
        report.files_changed += 1;
        report.bytes_read += consumed;

        let stored = if state.is_some() && !read.reset {
            self.store.get(&file.id)?
        } else {
            None
        };
        let mut acc = match stored {
            Some(meta) => Accumulator::from_meta(meta),
            None => Accumulator::new(file.id.clone(), parent_of(file), file.path.clone()),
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
        )
    }
}

fn parent_of(file: &SessionFile) -> Option<String> {
    match &file.role {
        FileRole::Session => None,
        FileRole::Subagent { parent_session_id } => Some(parent_session_id.clone()),
    }
}
