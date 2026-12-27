//! Where an agent's sessions come from: its files, or its own list.

use anyhow::Result;

use crate::indexer::{Indexer, SyncReport};
use crate::store::Store;

/// One agent's sessions; each source writes its own rows.
pub trait SessionSource {
    fn agent(&self) -> &str;
    fn sync(&mut self) -> Result<SyncReport>;
}

/// A session as the agent's own list gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedSession {
    pub session_id: String,
    pub cwd: String,
    pub title: Option<String>,
    pub updated_ms: Option<i64>,
}

/// The rows one listing returned, and the store they replace the agent's earlier rows in.
pub struct Listed {
    pub agent: String,
    pub rows: Vec<ListedSession>,
    pub store: Store,
}

impl SessionSource for Listed {
    fn agent(&self) -> &str {
        &self.agent
    }

    /// `files_changed` counts the sessions written.
    fn sync(&mut self) -> Result<SyncReport> {
        let written = self.store.replace_listed(&self.agent, &self.rows)?;
        Ok(SyncReport {
            files_changed: u32::try_from(written)?,
            ..SyncReport::default()
        })
    }
}

impl SessionSource for Indexer {
    fn agent(&self) -> &str {
        crate::session::AGENT
    }

    fn sync(&mut self) -> Result<SyncReport> {
        self.sync_all()
    }
}

/// A drive path (`X:\` or `X:/`) or a `/` path not starting with `//`: never a share, a device
/// or a namespace path.
pub fn is_plain_local_folder(cwd: &str) -> bool {
    match cwd.as_bytes() {
        [drive, b':', b'\\' | b'/', ..] => drive.is_ascii_alphabetic(),
        [b'/', rest @ ..] => rest.first() != Some(&b'/'),
        _ => false,
    }
}
