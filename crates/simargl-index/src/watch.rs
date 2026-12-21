use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Result;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

pub struct WatcherHandle {
    _watcher: RecommendedWatcher,
    stopped: Arc<AtomicBool>,
}

impl Drop for WatcherHandle {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
    }
}

fn jsonl_paths(event: Event) -> Vec<PathBuf> {
    if matches!(event.kind, EventKind::Access(_)) {
        return Vec::new();
    }
    event
        .paths
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .collect()
}

pub fn spawn_watcher(
    projects_dir: PathBuf,
    debounce: Duration,
    on_change: impl Fn(Vec<PathBuf>) + Send + 'static,
) -> Result<WatcherHandle> {
    let root = std::path::absolute(&projects_dir)?;
    let (tx, rx) = mpsc::channel::<Vec<PathBuf>>();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        if let Ok(event) = res {
            let paths = jsonl_paths(event);
            if !paths.is_empty() {
                let _ = tx.send(paths);
            }
        }
    })?;
    watcher.watch(&root, RecursiveMode::Recursive)?;

    let stopped = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stopped);
    thread::spawn(move || {
        // The channel closes when the watcher is dropped, which ends this thread.
        while let Ok(first) = rx.recv() {
            let mut batch: BTreeSet<PathBuf> = first.into_iter().collect();
            let deadline = Instant::now() + debounce;
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                match rx.recv_timeout(left) {
                    Ok(more) => batch.extend(more),
                    Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
                }
            }
            if flag.load(Ordering::SeqCst) {
                return;
            }
            on_change(batch.into_iter().collect());
        }
    });

    Ok(WatcherHandle {
        _watcher: watcher,
        stopped,
    })
}
