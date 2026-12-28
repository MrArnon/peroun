use std::collections::{HashMap, VecDeque};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager};

use super::ViewKind;
use crate::links::lexically_under;
use crate::{ResolvedPaths, check_known, is_inside};

/// Ids held at once. A tab's id, once read, is never evicted until the page loads again; with
/// every slot so held, an open is refused.
pub const MAX_OPEN_IDS: usize = 256;
pub const MAX_GRANTS: usize = 4096;
/// Files granted from language servers' answers, kept apart so they never push out the others.
pub const MAX_SERVER_GRANTS: usize = 512;

pub const REFUSED: &str = "Peroun cannot open this file here";
pub const GONE: &str = "The file was moved or deleted";
pub const TOO_MANY: &str = "Too many files are open; close some tabs";

/// The files the viewer may read, by id.
#[derive(Default)]
pub struct ViewerState {
    inner: Mutex<Inner>,
    watching: AtomicBool,
}

/// Where a grant, and an id admitted through it, came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Link,
    Known,
    Picked,
    Relative,
    Server,
    /// The configuration view's own grant: the file alone is its root.
    Config,
}

#[derive(Default)]
struct Inner {
    ids: HashMap<String, Slot>,
    tick: u64,
    grants: HashMap<PathBuf, (PathBuf, Origin)>,
    grant_order: VecDeque<PathBuf>,
    server_order: VecDeque<PathBuf>,
}

struct Slot {
    granted: Granted,
    used: u64,
    /// Opened by path or by the dialog, as a tab opens its file.
    tab: bool,
    /// A tab id once it is read; never evicted.
    pinned: bool,
    kind: Option<ViewKind>,
    origin: Origin,
}

/// A file the access rule admits, and the root it was admitted under. Both are canonical.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Granted {
    pub path: PathBuf,
    pub root: PathBuf,
}

impl ViewerState {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A path from the UI: a chat link the core resolved, a file inside a known folder, or a
    /// file granted earlier in this run.
    pub fn admit(
        &self,
        path: &str,
        links: &ResolvedPaths,
        known: &[PathBuf],
    ) -> Result<(String, Granted), String> {
        if path.is_empty() || path.contains('\0') || stream_name(path) {
            return Err(REFUSED.into());
        }
        let linked = links.check_with_root(path).ok();
        if linked.is_none() && !self.lexically_admitted(Path::new(path), known) {
            return Err(REFUSED.into());
        }
        let real = regular_file(Path::new(path)).ok_or(REFUSED)?;
        let (root, origin) = linked
            .and_then(|(resolved, root)| (resolved == real).then_some((root, Origin::Link)))
            .or_else(|| known_root(&real, known).map(|root| (root, Origin::Known)))
            .or_else(|| self.lock().grants.get(&real).cloned())
            .ok_or(REFUSED)?;
        self.open(Granted { path: real, root }, true, origin)
    }

    // Run before the path is resolved, so a path outside every root (on Windows, a network
    // share) is never touched just to be refused.
    fn lexically_admitted(&self, given: &Path, known: &[PathBuf]) -> bool {
        // A verbatim Windows path keeps `..` as a plain name, so the text is checked as well.
        let dot_dot = given.components().any(|c| c == Component::ParentDir)
            || given
                .to_string_lossy()
                .split(['/', '\\'])
                .any(|part| part == "..");
        if !given.is_absolute() || dot_dot {
            return false;
        }
        let under_known = known.iter().any(|k| {
            lexically_under(given, k)
                || std::fs::canonicalize(k).is_ok_and(|real| lexically_under(given, &real))
        });
        under_known || self.lock().grants.keys().any(|g| lexically_under(given, g))
    }

    /// The file the core's own dialog returned, granted with its folder as root.
    pub fn admit_picked(&self, path: &Path) -> Result<(String, Granted), String> {
        let real = regular_file(path).ok_or(REFUSED)?;
        let root = real.parent().ok_or(REFUSED)?.to_path_buf();
        let granted = Granted { path: real, root };
        self.grant(&granted, Origin::Picked);
        self.open(granted, true, Origin::Picked)
    }

    /// A file the system dropped, granted as a picked file but with itself as root.
    pub fn admit_dropped(&self, path: &Path) -> Result<(String, Granted), String> {
        let real = regular_file(path).ok_or(REFUSED)?;
        let granted = Granted {
            root: real.clone(),
            path: real,
        };
        self.grant(&granted, Origin::Picked);
        self.open(granted, true, Origin::Picked)
    }

    /// A config file, granted with itself as root, so nothing beside it opens from its tab.
    pub fn admit_config(&self, path: &Path) -> Result<(String, Granted), String> {
        let real = regular_file(path).ok_or(REFUSED)?;
        let granted = Granted {
            root: real.clone(),
            path: real,
        };
        self.grant(&granted, Origin::Config);
        self.open(granted, true, Origin::Config)
    }

    /// A resource named relative to the id's file, admitted only inside the id's root. An id a
    /// language server's answer or the configuration view granted opens nothing beside it.
    pub fn admit_relative(&self, id: &str, rel: &str) -> Result<(String, Granted), String> {
        let given = Path::new(rel);
        if rel.is_empty() || rel.contains('\0') || anchored(given) || stream_name(rel) {
            return Err(REFUSED.into());
        }
        if matches!(self.origin(id), Some(Origin::Server | Origin::Config)) {
            return Err(REFUSED.into());
        }
        let base = self.granted_in(id).map_err(|_| REFUSED)?;
        let folder = base.path.parent().ok_or(REFUSED)?;
        let real = regular_file(&folder.join(given)).ok_or(REFUSED)?;
        if !is_inside(&real, &base.root) {
            return Err(REFUSED.into());
        }
        let granted = Granted {
            path: real,
            root: base.root,
        };
        self.grant(&granted, Origin::Relative);
        self.open(granted, false, Origin::Relative)
    }

    /// Where the id's grant came from: a chat link, a known folder, the dialog, a relative open,
    /// or a language server's answer.
    pub fn origin(&self, id: &str) -> Option<Origin> {
        self.lock().ids.get(id).map(|slot| slot.origin)
    }

    /// Grants `path` for reading with the file itself as root and [`Origin::Server`], when it is
    /// a regular file; answers whether the file can now be admitted. An existing grant of another
    /// origin is kept.
    pub fn grant_read(&self, path: &Path) -> bool {
        let Some(real) = regular_file(path) else {
            return false;
        };
        let granted = Granted {
            root: real.clone(),
            path: real,
        };
        self.grant(&granted, Origin::Server);
        true
    }

    /// The id's file, after checking again that it is a regular file inside its root.
    pub fn granted_in(&self, id: &str) -> Result<Granted, String> {
        self.granted_as(id).map(|(granted, _)| granted)
    }

    /// [`Self::granted_in`], with the kind the file had when it was opened, once recorded.
    pub fn granted_as(&self, id: &str) -> Result<(Granted, Option<ViewKind>), String> {
        let (granted, kind) = {
            let mut inner = self.lock();
            inner.tick += 1;
            let tick = inner.tick;
            let slot = inner.ids.get_mut(id).ok_or(GONE)?;
            slot.used = tick;
            slot.pinned |= slot.tab;
            (slot.granted.clone(), slot.kind.clone())
        };
        if unchanged(&granted) {
            Ok((granted, kind))
        } else {
            Err(GONE.into())
        }
    }

    /// The id's file and origin, checked as [`Self::granted_in`] checks it, without pinning or
    /// touching the id: for readers that are not the tab holding it.
    pub fn path_of(&self, id: &str) -> Option<(PathBuf, Origin)> {
        let (granted, origin) = {
            let inner = self.lock();
            let slot = inner.ids.get(id)?;
            (slot.granted.clone(), slot.origin)
        };
        unchanged(&granted).then_some((granted.path, origin))
    }

    /// Forgets the id; a grant made with it stays.
    pub fn close(&self, id: &str) {
        self.lock().ids.remove(id);
    }

    /// Forgets every id, as a page that loads again holds none; grants stay.
    pub fn page_loaded(&self) {
        self.lock().ids.clear();
    }

    /// Remembers the kind found when the id's file was opened; `false` for an id not open.
    pub fn record_kind(&self, id: &str, kind: ViewKind) -> bool {
        match self.lock().ids.get_mut(id) {
            Some(slot) => {
                slot.kind = Some(kind);
                true
            }
            None => false,
        }
    }

    // The least recently used id that no tab is reading makes room; with none, the open fails.
    fn open(
        &self,
        granted: Granted,
        tab: bool,
        origin: Origin,
    ) -> Result<(String, Granted), String> {
        let id = new_id();
        let mut inner = self.lock();
        inner.tick += 1;
        let slot = Slot {
            granted: granted.clone(),
            used: inner.tick,
            tab,
            pinned: false,
            kind: None,
            origin,
        };
        inner.ids.insert(id.clone(), slot);
        while inner.ids.len() > MAX_OPEN_IDS {
            let oldest = inner
                .ids
                .iter()
                .filter(|(k, slot)| !slot.pinned && **k != id)
                .min_by_key(|(_, slot)| slot.used)
                .map(|(k, _)| k.clone());
            let Some(k) = oldest else {
                inner.ids.remove(&id);
                return Err(TOO_MANY.into());
            };
            inner.ids.remove(&k);
        }
        Ok((id, granted))
    }

    fn grant(&self, granted: &Granted, origin: Origin) {
        let mut inner = self.lock();
        let Inner {
            grants,
            grant_order,
            server_order,
            ..
        } = &mut *inner;
        let path = &granted.path;
        let before = grants.get(path).map(|(_, o)| *o);
        if origin == Origin::Server && before.is_some_and(|o| o != Origin::Server) {
            return;
        }
        grants.insert(path.clone(), (granted.root.clone(), origin));
        match before {
            Some(Origin::Server) => server_order.retain(|p| p != path),
            Some(_) => grant_order.retain(|p| p != path),
            None => {}
        }
        let (order, limit) = if origin == Origin::Server {
            (server_order, MAX_SERVER_GRANTS)
        } else {
            (grant_order, MAX_GRANTS)
        };
        order.push_back(path.clone());
        while order.len() > limit {
            if let Some(old) = order.pop_front() {
                grants.remove(&old);
            }
        }
    }
}

fn unchanged(granted: &Granted) -> bool {
    regular_file(&granted.path)
        .is_some_and(|real| real == granted.path && is_inside(&real, &granted.root))
}

/// From the first viewer command on, every page load clears the ids, so the tabs of a webview
/// that reloaded without closing them do not stay pinned.
pub fn watch_page_loads(app: &AppHandle) {
    let Some(state) = app.try_state::<ViewerState>() else {
        return;
    };
    if state.watching.swap(true, Ordering::AcqRel) {
        return;
    }
    let hook = tauri::plugin::Builder::<tauri::Wry>::new("viewer-page-loads")
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started
                && let Some(state) = webview.try_state::<ViewerState>()
            {
                state.page_loaded();
            }
        })
        .build();
    if app.plugin(hook).is_err() {
        state.watching.store(false, Ordering::Release);
    }
}

/// What [`ViewerState::granted_in`] answers, through the app's managed state.
pub fn granted(app: &AppHandle, id: &str) -> Result<Granted, String> {
    app.try_state::<ViewerState>()
        .ok_or(REFUSED)?
        .granted_in(id)
}

fn regular_file(path: &Path) -> Option<PathBuf> {
    let real = std::fs::canonicalize(path).ok()?;
    let meta = std::fs::metadata(&real).ok()?;
    (meta.is_file() && !stream_name(&real.to_string_lossy())).then_some(real)
}

fn known_root(real: &Path, known: &[PathBuf]) -> Option<PathBuf> {
    let parent = real.parent()?;
    check_known(&parent.to_string_lossy(), known).ok()?;
    known
        .iter()
        .filter_map(|k| std::fs::canonicalize(k).ok())
        .find(|k| parent.starts_with(k))
}

fn anchored(path: &Path) -> bool {
    path.has_root() || matches!(path.components().next(), Some(Component::Prefix(_)))
}

#[cfg(windows)]
fn stream_name(path: &str) -> bool {
    crate::names_a_stream(path)
}

#[cfg(not(windows))]
fn stream_name(_path: &str) -> bool {
    false
}

// 128 bits from two randomly keyed hashes of a counter and the time.
fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let half = |salt: u8| {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u8(salt);
        h.write_u64(count);
        h.write_u128(nanos);
        h.finish()
    };
    format!("{:016x}{:016x}", half(0), half(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_outside_every_root_are_refused_before_they_are_resolved() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        let state = ViewerState::default();
        let known = [root.clone()];
        let outside = root.parent().unwrap().join("fake-elsewhere").join("a.txt");
        assert!(state.lexically_admitted(&root.join("a.txt"), &known));
        assert!(!state.lexically_admitted(&outside, &known));
        assert!(!state.lexically_admitted(Path::new("a.txt"), &known));
        assert!(!state.lexically_admitted(&outside, &[]));
    }

    fn one_file() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        let file = root.join("a.md");
        std::fs::write(&file, "fake").unwrap();
        (dir, root, file)
    }

    #[test]
    fn read_tabs_are_never_evicted_and_one_past_the_limit_is_refused() {
        let (_dir, root, file) = one_file();
        let (state, links, known) = (ViewerState::default(), ResolvedPaths::new(1), [root]);
        let path = file.to_string_lossy();
        let tabs: Vec<String> = (0..MAX_OPEN_IDS)
            .map(|_| state.admit(&path, &links, &known).unwrap().0)
            .collect();
        for id in &tabs {
            state.granted_in(id).unwrap();
        }
        assert_eq!(
            state.admit(&path, &links, &known).err(),
            Some(TOO_MANY.into())
        );
        assert_eq!(state.admit_picked(&file).err(), Some(TOO_MANY.into()));
        assert_eq!(
            state.admit_relative(&tabs[0], "a.md").err(),
            Some(TOO_MANY.into())
        );
        assert!(tabs.iter().all(|id| state.granted_in(id).is_ok()));
        state.close(&tabs[0]);
        assert!(state.admit(&path, &links, &known).is_ok());
    }

    #[test]
    fn a_page_load_frees_every_pinned_id_and_keeps_the_grants() {
        let (_dir, root, file) = one_file();
        let (state, links) = (ViewerState::default(), ResolvedPaths::new(1));
        let picked = state.admit_picked(&file).unwrap().0;
        let path = file.to_string_lossy();
        let mut tabs = vec![picked];
        while tabs.len() < MAX_OPEN_IDS {
            tabs.push(state.admit(&path, &links, &[]).unwrap().0);
        }
        for id in &tabs {
            state.granted_in(id).unwrap();
        }
        assert_eq!(state.admit_picked(&file).err(), Some(TOO_MANY.into()));
        state.page_loaded();
        assert!(tabs.iter().all(|id| state.granted_in(id).is_err()));
        let (id, granted) = state.admit(&path, &links, &[]).unwrap();
        assert_eq!(granted.root, root);
        assert!(state.granted_in(&id).is_ok());
    }

    #[test]
    fn relative_ids_never_evict_a_read_tab() {
        let (_dir, root, file) = one_file();
        let (state, links, known) = (ViewerState::default(), ResolvedPaths::new(1), [root]);
        let path = file.to_string_lossy();
        let (idle, _) = state.admit(&path, &links, &known).unwrap();
        let (base, _) = state.admit(&path, &links, &known).unwrap();
        state.granted_in(&idle).unwrap();
        for _ in 0..=MAX_OPEN_IDS {
            state.admit_relative(&base, "a.md").unwrap();
        }
        assert!(state.granted_in(&idle).is_ok());
    }

    #[test]
    fn dot_dot_is_refused_even_when_it_stays_inside() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::create_dir(root.join("sub")).unwrap();
        std::fs::write(root.join("a.txt"), "fake").unwrap();
        let state = ViewerState::default();
        let known = [root.clone()];
        // Built as text: joining onto a verbatim Windows root folds `..` away.
        let sep = std::path::MAIN_SEPARATOR;
        let up = PathBuf::from(format!("{}{sep}sub{sep}..{sep}a.txt", root.display()));
        let links = ResolvedPaths::new(1);
        assert_eq!(
            state.admit(&up.to_string_lossy(), &links, &known).err(),
            Some(REFUSED.to_string())
        );
        assert!(
            state
                .admit(&root.join("a.txt").to_string_lossy(), &links, &known)
                .is_ok()
        );
    }
}
