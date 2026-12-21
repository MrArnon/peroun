use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use crate::pty::PtyHub;
use anyhow::Result;
use simargl_index::{Indexer, Store, SyncReport, WatcherHandle, spawn_watcher};

const DEBOUNCE: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatus {
    pub indexing: bool,
    pub files_done: u32,
    pub files_total: u32,
    pub sessions: u32,
    pub last_error: Option<String>,
}

type Shared<T> = Arc<Mutex<T>>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub struct AppState {
    reader: Mutex<Store>,
    status: Shared<IndexStatus>,
    projects_dir: PathBuf,
    pending: Mutex<Option<Indexer>>,
    watcher: Shared<Option<WatcherHandle>>,
    ptys: PtyHub,
}

impl AppState {
    pub fn new(db_path: &Path, projects_dir: &Path) -> Result<AppState> {
        let projects_dir = std::path::absolute(projects_dir)?;
        let writer = Store::open(db_path)?;
        let reader = Store::open(db_path)?;
        Ok(AppState {
            reader: Mutex::new(reader),
            status: Arc::default(),
            pending: Mutex::new(Some(Indexer::new(writer, projects_dir.clone()))),
            projects_dir,
            watcher: Arc::default(),
            ptys: PtyHub::default(),
        })
    }

    pub(crate) fn store(&self) -> MutexGuard<'_, Store> {
        lock(&self.reader)
    }

    pub fn close_terminals(&self) {
        self.ptys.close_all();
    }

    pub(crate) fn ptys(&self) -> &PtyHub {
        &self.ptys
    }

    pub(crate) fn status(&self) -> IndexStatus {
        lock(&self.status).clone()
    }

    pub fn start_background(&self, on_update: impl Fn(SyncReport) + Send + 'static) {
        let Some(indexer) = lock(&self.pending).take() else {
            return;
        };
        lock(&self.status).indexing = true;
        let status = Arc::clone(&self.status);
        let dir = self.projects_dir.clone();
        let handle_slot = Arc::downgrade(&self.watcher);
        let spawned = std::thread::Builder::new()
            .name("simargl-index".to_string())
            .spawn(move || run_index(indexer, &dir, &status, &handle_slot, on_update));
        if let Err(e) = spawned {
            let mut s = lock(&self.status);
            s.indexing = false;
            s.last_error = Some(format!("could not start indexing: {e}"));
        }
    }
}

fn finish(status: &Mutex<IndexStatus>, indexer: &Indexer, result: &Result<SyncReport>) {
    let mut s = lock(status);
    s.indexing = false;
    s.last_error = match result {
        Err(e) => Some(format!("indexing failed: {e}")),
        Ok(_) => match indexer.last_errors().len() {
            0 => None,
            1 => Some("1 file could not be read".to_string()),
            n => Some(format!("{n} files could not be read")),
        },
    };
}

// Clears the indexing flag if the thread unwinds, so the status never sticks on "indexing".
struct PanicGuard<'a>(&'a Mutex<IndexStatus>);

impl Drop for PanicGuard<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let mut s = lock(self.0);
            s.indexing = false;
            s.last_error = Some("indexing stopped unexpectedly".to_string());
        }
    }
}

fn run_index(
    mut indexer: Indexer,
    dir: &Path,
    status: &Shared<IndexStatus>,
    handle_slot: &Weak<Mutex<Option<WatcherHandle>>>,
    on_update: impl Fn(SyncReport) + Send + 'static,
) {
    let _guard = PanicGuard(status);
    if !dir.is_dir() {
        let mut s = lock(status);
        s.indexing = false;
        s.last_error = Some(format!("projects directory not found: {}", dir.display()));
        drop(s);
        on_update(SyncReport::default());
        return;
    }
    let progress_status = Arc::clone(status);
    let result = indexer.sync_all_with_progress(|done, total| {
        let mut s = lock(&progress_status);
        s.files_total = total;
        s.files_done = done;
    });
    finish(status, &indexer, &result);
    on_update(result.unwrap_or_default());

    let indexer = Arc::new(Mutex::new(indexer));
    let on_update = Arc::new(Mutex::new(on_update));
    let sync = {
        let (indexer, status, on_update) = (
            Arc::clone(&indexer),
            Arc::clone(status),
            Arc::clone(&on_update),
        );
        move |paths: &[PathBuf]| {
            let _guard = PanicGuard(&status);
            lock(&status).indexing = true;
            let mut ix = lock(&indexer);
            let result = ix.sync_paths(paths);
            finish(&status, &ix, &result);
            if let Ok(report) = result
                && report.files_changed + report.files_removed > 0
            {
                (lock(&on_update))(report);
            }
        }
    };
    let on_change = sync.clone();
    let watched = spawn_watcher(dir.to_path_buf(), DEBOUNCE, move |paths: Vec<PathBuf>| {
        on_change(&paths)
    });
    match watched {
        Ok(handle) => {
            if let Some(slot) = handle_slot.upgrade() {
                *lock(&slot) = Some(handle);
            }
            // Files written while the first sync ran were seen by nobody.
            sync(&[dir.to_path_buf()]);
        }
        Err(e) => lock(status).last_error = Some(format!("live updates unavailable: {e}")),
    }
}
