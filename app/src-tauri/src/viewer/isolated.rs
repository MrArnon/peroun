//! Tables in the hostile formats, each read by a reader process of its own.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use peroun_reader_protocol::Op;
use peroun_tables::IsolatedFormat;

use super::NOT_AVAILABLE;
use super::access::Granted;
use super::limits::READER_MISSING;
use super::tables::{TableInfo, TableOps, TableSource, TableState, table_info};

/// How to start a reader: the program, and smaller limits for tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReaderSpec {
    pub program: Option<PathBuf>,
    pub limits_env: Option<String>,
}

/// The running readers, at most `READERS_MAX`, each ended after `READER_IDLE` unused.
pub struct ReaderPool {
    spec: ReaderSpec,
    _now: Arc<dyn Fn() -> Instant + Send + Sync>,
}

impl ReaderPool {
    pub fn new(spec: ReaderSpec, now: Arc<dyn Fn() -> Instant + Send + Sync>) -> ReaderPool {
        ReaderPool { spec, _now: now }
    }

    fn unavailable(&self) -> String {
        match self.spec.program {
            None => READER_MISSING.to_string(),
            Some(_) => NOT_AVAILABLE.to_string(),
        }
    }

    pub fn open(
        &self,
        _path: &Path,
        _root: &Path,
        _format: IsolatedFormat,
    ) -> Result<Box<dyn TableOps>, String> {
        Err(self.unavailable())
    }

    /// One request in a reader started for it alone, ended after the answer.
    pub fn one_shot(&self, _op: Op, _timeout: Duration) -> Result<serde_json::Value, String> {
        Err(self.unavailable())
    }

    pub fn live(&self) -> usize {
        0
    }

    pub fn sweep_idle(&self) {}
}

pub fn open_isolated(
    tables: &TableState,
    pool: &ReaderPool,
    granted: &Granted,
    format: IsolatedFormat,
) -> Result<TableInfo, String> {
    let ops = pool.open(&granted.path, &granted.root, format)?;
    let info = ops.info()?;
    let source = TableSource {
        path: granted.path.clone(),
        root: granted.root.clone(),
        format: info.format.into(),
        delimiter: info.delimiter,
        header: info.header,
    };
    let id = tables.insert(ops, Some(source));
    Ok(table_info(&id, info))
}
