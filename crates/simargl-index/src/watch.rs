use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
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

// Backends may report the canonical form of a symlinked root; consumers know the caller's form.
fn rebase(path: &Path, canonical: &Path, given: &Path) -> Option<PathBuf> {
    if let Ok(rest) = path.strip_prefix(canonical) {
        Some(given.join(rest))
    } else if path.starts_with(given) {
        Some(path.to_path_buf())
    } else {
        None
    }
}

// An error or rescan request means events were lost: report the root so the consumer resyncs fully.
fn event_paths(res: notify::Result<Event>, canonical: &Path, given: &Path) -> Vec<PathBuf> {
    let event = match res {
        Ok(e) if e.need_rescan() => return vec![given.to_path_buf()],
        Ok(e) => e,
        Err(_) => return vec![given.to_path_buf()],
    };
    if matches!(event.kind, EventKind::Access(_)) {
        return Vec::new();
    }
    event
        .paths
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .filter_map(|p| rebase(p, canonical, given))
        .collect()
}

pub fn spawn_watcher(
    projects_dir: PathBuf,
    debounce: Duration,
    on_change: impl Fn(Vec<PathBuf>) + Send + 'static,
) -> Result<WatcherHandle> {
    let given = std::path::absolute(&projects_dir)?;
    let canonical = given.canonicalize()?;
    let (tx, rx) = mpsc::channel::<Vec<PathBuf>>();
    let (c, g) = (canonical.clone(), given.clone());
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        let paths = event_paths(res, &c, &g);
        if !paths.is_empty() {
            let _ = tx.send(paths);
        }
    })?;
    watcher.watch(&canonical, RecursiveMode::Recursive)?;

    let stopped = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stopped);
    thread::Builder::new()
        .name("simargl-watch".to_string())
        .spawn(move || {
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
        })?;

    Ok(WatcherHandle {
        _watcher: watcher,
        stopped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{CreateKind, Flag};

    fn created(p: &str) -> notify::Result<Event> {
        Ok(Event::new(EventKind::Create(CreateKind::File)).add_path(PathBuf::from(p)))
    }

    #[test]
    fn rebase_maps_canonical_prefix_and_drops_foreign() {
        let (canon, given) = (Path::new("/private/r"), Path::new("/r"));
        assert_eq!(
            rebase(Path::new("/private/r/p/a.jsonl"), canon, given),
            Some(PathBuf::from("/r/p/a.jsonl"))
        );
        assert_eq!(
            rebase(Path::new("/r/p/a.jsonl"), canon, given),
            Some(PathBuf::from("/r/p/a.jsonl"))
        );
        assert_eq!(rebase(Path::new("/other/a.jsonl"), canon, given), None);
    }

    #[test]
    fn errors_and_rescan_report_the_root() {
        let (canon, given) = (Path::new("/private/r"), Path::new("/r"));
        let err = Err(notify::Error::generic("lost"));
        assert_eq!(event_paths(err, canon, given), vec![given.to_path_buf()]);
        let rescan = Ok(Event::new(EventKind::Other).set_flag(Flag::Rescan));
        assert_eq!(event_paths(rescan, canon, given), vec![given.to_path_buf()]);
    }

    #[test]
    fn only_jsonl_events_pass() {
        let (canon, given) = (Path::new("/r"), Path::new("/r"));
        assert!(event_paths(created("/r/p/a.txt"), canon, given).is_empty());
        assert_eq!(
            event_paths(created("/r/p/a.jsonl"), canon, given),
            vec![PathBuf::from("/r/p/a.jsonl")]
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_root_reports_paths_under_given_root() {
        use std::sync::mpsc::channel;
        let tmp = tempfile::tempdir().unwrap();
        let real = tmp.path().join("real");
        std::fs::create_dir_all(real.join("p")).unwrap();
        let link = tmp.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let (tx, rx) = channel();
        let _h = spawn_watcher(link.clone(), Duration::from_millis(100), move |p| {
            let _ = tx.send(p);
        })
        .unwrap();
        thread::sleep(Duration::from_millis(300));
        let file = link.join("p").join("s.jsonl");
        std::fs::write(&file, "{}\n").unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut seen = Vec::new();
        while Instant::now() < deadline && !seen.contains(&file) {
            if let Ok(b) = rx.recv_timeout(Duration::from_millis(200)) {
                seen.extend(b);
            }
        }
        assert!(seen.contains(&file), "got {seen:?}");
        assert!(seen.iter().all(|p| p.starts_with(&link)));
    }
}
