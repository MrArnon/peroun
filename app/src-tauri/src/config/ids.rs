//! The ids the webview names config files by: `cfg-<n>`, never repeated in a run.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use super::types::{ConfigEntry, MAX_CONFIG_IDS};

#[derive(Default)]
pub struct ConfigIds {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    next: u64,
    entries: HashMap<String, ConfigEntry>,
    by_path: HashMap<PathBuf, String>,
    order: VecDeque<String>,
    pinned: HashSet<String>,
}

impl ConfigIds {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The id already issued for the entry's path, or a new one; past the cap the oldest
    /// unpinned id is dropped.
    pub fn issue(&self, entry: ConfigEntry) -> String {
        let mut inner = self.lock();
        if let Some(id) = inner.by_path.get(&entry.path).cloned() {
            inner.entries.insert(id.clone(), entry);
            return id;
        }
        inner.next += 1;
        let id = format!("cfg-{}", inner.next);
        inner.by_path.insert(entry.path.clone(), id.clone());
        inner.entries.insert(id.clone(), entry);
        inner.order.push_back(id.clone());
        while inner.entries.len() > MAX_CONFIG_IDS as usize {
            let Some(at) = inner.order.iter().position(|i| !inner.pinned.contains(i)) else {
                break;
            };
            if let Some(old) = inner.order.remove(at)
                && let Some(gone) = inner.entries.remove(&old)
            {
                inner.by_path.remove(&gone.path);
            }
        }
        id
    }

    /// Keeps the id while an editor tab holds it.
    pub fn pin(&self, id: &str) {
        let mut inner = self.lock();
        if inner.entries.contains_key(id) {
            inner.pinned.insert(id.to_string());
        }
    }

    pub fn entry(&self, id: &str) -> Option<ConfigEntry> {
        self.lock().entries.get(id).cloned()
    }
}
