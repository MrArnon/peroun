use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use crate::config::types::ConfigState;
use crate::pty::PtyHub;
use anyhow::Result;
use peroun_index::{Indexer, Store, SyncReport, WatcherHandle, spawn_watcher};
use peroun_paths::Env;

const DEBOUNCE: Duration = Duration::from_millis(300);
const DIR_POLL: Duration = Duration::from_secs(5);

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

/// A projects folder and the connection whose sessions it holds.
pub type Root = (String, PathBuf);

type Sync = Arc<dyn Fn(&[PathBuf]) + Send + std::marker::Sync>;

// The running indexer, once its first sync is done.
#[derive(Clone)]
struct Live {
    indexer: Arc<Mutex<Indexer>>,
    sync: Sync,
}

pub struct AppState {
    reader: Shared<Option<Store>>,
    status: Shared<IndexStatus>,
    roots: Shared<Vec<Root>>,
    pending: Mutex<Option<PathBuf>>,
    watcher: Shared<Option<WatcherHandle>>,
    others: Shared<Vec<WatcherHandle>>,
    live: Shared<Option<Live>>,
    ptys: PtyHub,
    dir_poll: Duration,
    index_path: Option<PathBuf>,
    /// "Also from other terminals", kept in `notify.json` in the config folder.
    pub notify_others: Arc<AtomicBool>,
}

/// The second notify switch as `notify.json` holds it; absent or unreadable is off.
pub fn read_notify_others(config_dir: &Path) -> bool {
    std::fs::read(config_dir.join("notify.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|v| v["others"].as_bool())
        .unwrap_or(false)
}

#[cfg(unix)]
fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)
}

impl AppState {
    pub fn new(db_path: &Path, roots: &[Root]) -> Result<AppState> {
        let roots = roots
            .iter()
            .map(|(id, dir)| Ok((id.clone(), std::path::absolute(dir)?)))
            .collect::<Result<Vec<Root>>>()?;
        Ok(AppState {
            reader: Arc::new(Mutex::new(Store::open_in_memory().ok())),
            status: Arc::new(Mutex::new(IndexStatus {
                indexing: true,
                ..IndexStatus::default()
            })),
            pending: Mutex::new(Some(db_path.to_path_buf())),
            roots: Arc::new(Mutex::new(roots)),
            watcher: Arc::default(),
            others: Arc::default(),
            live: Arc::default(),
            ptys: PtyHub::default(),
            dir_poll: DIR_POLL,
            index_path: Some(db_path.to_path_buf()),
            notify_others: Arc::default(),
        })
    }

    /// Never fails: a problem is reported in `IndexStatus::last_error` so the window still opens.
    /// `others` are the account connections' projects folders, beside the owner's own.
    pub fn open(data_dir: Result<PathBuf, String>, env: &Env, others: &[Root]) -> AppState {
        let projects = peroun_paths::projects_dir(env);
        if !env.has_home() && !projects.is_absolute() {
            return AppState::unavailable("home directory not found".to_string());
        }
        let data_dir = match data_dir {
            Ok(dir) => dir,
            Err(e) => return AppState::unavailable(format!("no app data directory: {e}")),
        };
        if let Err(e) = create_private_dir(&data_dir) {
            return AppState::unavailable(format!("could not create {}: {e}", data_dir.display()));
        }
        let mut roots = vec![(peroun_index::OWN_CONNECTION.to_string(), projects)];
        roots.extend_from_slice(others);
        AppState::new(&data_dir.join("index.db"), &roots)
            .unwrap_or_else(|e| AppState::unavailable(format!("could not open the index: {e}")))
    }

    fn unavailable(reason: String) -> AppState {
        AppState {
            reader: Arc::new(Mutex::new(Store::open_in_memory().ok())),
            status: Arc::new(Mutex::new(IndexStatus {
                last_error: Some(reason),
                ..IndexStatus::default()
            })),
            roots: Arc::default(),
            pending: Mutex::new(None),
            watcher: Arc::default(),
            others: Arc::default(),
            live: Arc::default(),
            ptys: PtyHub::default(),
            dir_poll: DIR_POLL,
            index_path: None,
            notify_others: Arc::default(),
        }
    }

    /// The index database's path, for a writer of its own; `None` when the index is unavailable.
    pub fn index_path(&self) -> Option<PathBuf> {
        self.index_path.clone()
    }

    pub(crate) fn with_store<T>(&self, f: impl FnOnce(&Store) -> Result<T>) -> Result<T, String> {
        match lock(&self.reader).as_ref() {
            Some(store) => f(store).map_err(|e| e.to_string()),
            None => Err("the session index is unavailable".to_string()),
        }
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
        let Some(db_path) = lock(&self.pending).take() else {
            return;
        };
        lock(&self.status).indexing = true;
        let status = Arc::clone(&self.status);
        let reader = Arc::clone(&self.reader);
        let roots = lock(&self.roots).clone();
        let slots = Slots {
            watcher: Arc::downgrade(&self.watcher),
            others: Arc::downgrade(&self.others),
            live: Arc::downgrade(&self.live),
        };
        let poll = self.dir_poll;
        let spawned = std::thread::Builder::new()
            .name("peroun-index".to_string())
            .spawn(move || {
                let _guard = PanicGuard(&status);
                let Some(indexer) = open_index(&db_path, &roots, &reader, &status) else {
                    return;
                };
                run_index(indexer, &roots, poll, &status, &slots, on_update);
            });
        if let Err(e) = spawned {
            let mut s = lock(&self.status);
            s.indexing = false;
            s.last_error = Some(format!("could not start indexing: {e}"));
        }
    }

    /// The connection whose projects folder holds the transcript `file`.
    pub fn connection_of(&self, file: &Path) -> String {
        lock(&self.roots)
            .iter()
            .find(|(_, dir)| file.starts_with(dir))
            .map_or(peroun_index::OWN_CONNECTION, |(id, _)| id.as_str())
            .to_string()
    }

    /// Indexes `dir`, the projects folder of connection `id`, too; its sessions carry `id`.
    pub fn add_root(&self, id: &str, dir: &Path) {
        let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
        let all = {
            let mut roots = lock(&self.roots);
            if roots.iter().any(|(_, d)| *d == dir) {
                return;
            }
            roots.push((id.to_string(), dir.clone()));
            roots.clone()
        };
        if let Some(store) = lock(&self.reader).as_mut() {
            store.set_connections(all);
        }
        let Some(live) = lock(&self.live).clone() else {
            return;
        };
        lock(&live.indexer).add_dir(dir.clone());
        let others = Arc::downgrade(&self.others);
        std::thread::spawn(move || {
            watch_other(&dir, &live.sync, &others);
            (live.sync)(&[dir]);
        });
    }
}

// Where the index thread leaves what it starts; gone once the app state is.
struct Slots {
    watcher: Weak<Mutex<Option<WatcherHandle>>>,
    others: Weak<Mutex<Vec<WatcherHandle>>>,
    live: Weak<Mutex<Option<Live>>>,
}

// An account's folder may not exist yet; it is watched once it is added again.
fn watch_other(dir: &Path, sync: &Sync, others: &Weak<Mutex<Vec<WatcherHandle>>>) {
    if !dir.is_dir() {
        return;
    }
    let on_change = Arc::clone(sync);
    if let Ok(handle) = spawn_watcher(dir.to_path_buf(), DEBOUNCE, move |paths: Vec<PathBuf>| {
        on_change(&paths)
    }) && let Some(slot) = others.upgrade()
    {
        lock(&slot).push(handle);
    }
}

// Opens the writer, then swaps the reader onto the same file. A failure is reported and
// the files stay as they are.
fn open_index(
    db_path: &Path,
    roots: &[Root],
    reader: &Mutex<Option<Store>>,
    status: &Mutex<IndexStatus>,
) -> Option<Indexer> {
    let opened = Store::open_or_rebuild(db_path)
        .and_then(|writer| Ok((writer, Store::open(db_path)?)))
        .map(|(writer, mut read)| {
            read.set_connections(roots.to_vec());
            *lock(reader) = Some(read);
            Indexer::with_dirs(writer, roots.iter().map(|(_, d)| d.clone()).collect())
        });
    match opened {
        Ok(indexer) => Some(indexer),
        Err(e) => {
            let mut s = lock(status);
            s.indexing = false;
            s.last_error = Some(format!("could not open the index: {e}"));
            None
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

// Returns false if the app state went away while waiting.
fn wait_for_dir(
    dir: &Path,
    poll: Duration,
    status: &Mutex<IndexStatus>,
    alive: &Weak<Mutex<Option<WatcherHandle>>>,
    on_update: &impl Fn(SyncReport),
) -> bool {
    if dir.is_dir() {
        return true;
    }
    let mut s = lock(status);
    s.indexing = false;
    s.last_error = Some(format!("projects directory not found: {}", dir.display()));
    drop(s);
    on_update(SyncReport::default());
    while !dir.is_dir() {
        std::thread::sleep(poll);
        if alive.strong_count() == 0 {
            return false;
        }
    }
    let mut s = lock(status);
    s.indexing = true;
    s.last_error = None;
    true
}

fn run_index(
    mut indexer: Indexer,
    roots: &[Root],
    poll: Duration,
    status: &Shared<IndexStatus>,
    slots: &Slots,
    on_update: impl Fn(SyncReport) + Send + 'static,
) {
    let Some((_, dir)) = roots.first() else {
        return;
    };
    if !wait_for_dir(dir, poll, status, &slots.watcher, &on_update) {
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
    let sync: Sync = {
        let (indexer, status, on_update) = (
            Arc::clone(&indexer),
            Arc::clone(status),
            Arc::clone(&on_update),
        );
        Arc::new(move |paths: &[PathBuf]| {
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
        })
    };
    if let Some(slot) = slots.live.upgrade() {
        *lock(&slot) = Some(Live {
            indexer,
            sync: Arc::clone(&sync),
        });
    }
    for (_, other) in &roots[1..] {
        watch_other(other, &sync, &slots.others);
    }
    let on_change = Arc::clone(&sync);
    let watched = spawn_watcher(dir.to_path_buf(), DEBOUNCE, move |paths: Vec<PathBuf>| {
        on_change(&paths)
    });
    match watched {
        Ok(handle) => {
            if let Some(slot) = slots.watcher.upgrade() {
                *lock(&slot) = Some(handle);
            }
            // Files written while the first sync ran were seen by nobody.
            sync(std::slice::from_ref(dir));
        }
        Err(e) => lock(status).last_error = Some(format!("live updates unavailable: {e}")),
    }
}

/// The configuration view's state: backups in Peroun's data folder, the record of turned-off
/// hooks in its config folder.
pub fn config_state(data_dir: &Path, config_dir: &Path) -> ConfigState {
    ConfigState::new(
        data_dir.join("config-backups"),
        config_dir.join("agent-config.json"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use peroun_index::ListQuery;
    use std::collections::HashMap;
    use std::time::Instant;

    fn env(home: &Path) -> Env {
        Env {
            os: peroun_paths::Os::Linux,
            home: home.to_path_buf(),
            vars: HashMap::new(),
            path: Vec::new(),
        }
    }

    fn write_session(projects: &Path, id: &str) {
        let dir = projects.join("-tmp-proj");
        std::fs::create_dir_all(&dir).unwrap();
        let line = format!(
            "{{\"type\":\"user\",\"sessionId\":\"{id}\",\"timestamp\":\"2026-03-01T10:00:00.000Z\",\
             \"cwd\":\"/tmp/proj\",\"message\":{{\"role\":\"user\",\"content\":\"hello\"}}}}\n"
        );
        std::fs::write(dir.join(format!("{id}.jsonl")), line).unwrap();
    }

    fn ids(state: &AppState) -> Vec<String> {
        let q = ListQuery {
            repo: None,
            limit: 10,
            offset: 0,
            agent: None,
        };
        let rows = state.with_store(|s| s.list(&q)).unwrap();
        rows.into_iter().map(|r| r.id).collect()
    }

    fn wait_until(mut f: impl FnMut() -> bool) -> bool {
        let end = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end {
            if f() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn reports_a_missing_home_instead_of_indexing_a_relative_path() {
        let tmp = tempfile::tempdir().unwrap();
        let state = AppState::open(Ok(tmp.path().to_path_buf()), &env(Path::new("")), &[]);
        assert_eq!(
            state.status().last_error.as_deref(),
            Some("home directory not found")
        );
        state.start_background(|_| {});
        assert!(!state.status().indexing);
        assert!(ids(&state).is_empty());
        assert!(!tmp.path().join("index.db").exists());
    }

    #[test]
    fn reports_a_missing_data_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let state = AppState::open(Err("no home".to_string()), &env(tmp.path()), &[]);
        let err = state.status().last_error.unwrap();
        assert!(err.contains("no home"), "{err}");
    }

    #[test]
    fn reports_an_index_that_cannot_be_created() {
        let tmp = tempfile::tempdir().unwrap();
        let blocker = tmp.path().join("file");
        std::fs::write(&blocker, b"x").unwrap();
        let state = AppState::open(Ok(blocker.join("data")), &env(tmp.path()), &[]);
        assert!(
            state
                .status()
                .last_error
                .unwrap()
                .contains("could not create")
        );
    }

    #[test]
    fn starts_over_a_damaged_index() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("index.db"), vec![0x5Au8; 4096]).unwrap();
        let home = tmp.path().join("home");
        write_session(&home.join(".claude").join("projects"), "s1");
        let state = AppState::open(Ok(data), &env(&home), &[]);
        assert_eq!(state.status().last_error, None);
        let (tx, rx) = std::sync::mpsc::channel();
        state.start_background(move |r| {
            let _ = tx.send(r);
        });
        rx.recv_timeout(Duration::from_secs(20)).unwrap();
        assert_eq!(ids(&state), ["s1"]);
    }

    #[cfg(unix)]
    #[test]
    fn data_dir_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("app").join("data");
        let _state = AppState::open(Ok(data.clone()), &env(tmp.path()), &[]);
        let mode = std::fs::metadata(&data).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn indexes_a_projects_dir_created_later() {
        let tmp = tempfile::tempdir().unwrap();
        let projects = tmp.path().join("projects");
        let roots = [("inherit".to_string(), projects.clone())];
        let mut state = AppState::new(&tmp.path().join("index.db"), &roots).unwrap();
        state.dir_poll = Duration::from_millis(20);
        state.start_background(|_| {});
        assert!(wait_until(|| state
            .status()
            .last_error
            .is_some_and(|e| e.contains("not found"))));
        write_session(&projects, "late");
        assert!(wait_until(|| ids(&state) == ["late"]));
        assert!(wait_until(|| state.status().last_error.is_none()));
    }

    #[test]
    fn waiting_stops_when_the_state_is_dropped() {
        let tmp = tempfile::tempdir().unwrap();
        let alive = Arc::new(Mutex::new(None));
        let weak = Arc::downgrade(&alive);
        drop(alive);
        let status = Mutex::new(IndexStatus::default());
        let missing = tmp.path().join("missing");
        assert!(!wait_for_dir(
            &missing,
            Duration::from_millis(1),
            &status,
            &weak,
            &|_| {}
        ));
    }
}
