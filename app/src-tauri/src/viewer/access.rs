use std::collections::{HashMap, VecDeque};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use crate::{ResolvedPaths, check_known, is_inside};

pub const MAX_OPEN_IDS: usize = 256;
pub const MAX_GRANTS: usize = 4096;

pub const REFUSED: &str = "Peroun cannot open this file here";
pub const GONE: &str = "The file was moved or deleted";

/// The files the viewer may read, by id.
#[derive(Default)]
pub struct ViewerState {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    ids: HashMap<String, (Granted, u64)>,
    tick: u64,
    grants: HashMap<PathBuf, PathBuf>,
    grant_order: VecDeque<PathBuf>,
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
        let real = regular_file(Path::new(path)).ok_or(REFUSED)?;
        let root = link_root(links, path, &real)
            .or_else(|| known_root(&real, known))
            .or_else(|| self.lock().grants.get(&real).cloned())
            .ok_or(REFUSED)?;
        Ok(self.open(Granted { path: real, root }))
    }

    /// The file the core's own dialog returned, granted with its folder as root.
    pub fn admit_picked(&self, path: &Path) -> Result<(String, Granted), String> {
        let real = regular_file(path).ok_or(REFUSED)?;
        let root = real.parent().ok_or(REFUSED)?.to_path_buf();
        let granted = Granted { path: real, root };
        self.grant(&granted);
        Ok(self.open(granted))
    }

    /// A resource named relative to the id's file, admitted only inside the id's root.
    pub fn admit_relative(&self, id: &str, rel: &str) -> Result<(String, Granted), String> {
        let given = Path::new(rel);
        if rel.is_empty() || rel.contains('\0') || anchored(given) || stream_name(rel) {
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
        self.grant(&granted);
        Ok(self.open(granted))
    }

    /// The id's file, after checking again that it is a regular file inside its root.
    pub fn granted_in(&self, id: &str) -> Result<Granted, String> {
        let granted = {
            let mut inner = self.lock();
            inner.tick += 1;
            let tick = inner.tick;
            let (granted, used) = inner.ids.get_mut(id).ok_or(GONE)?;
            *used = tick;
            granted.clone()
        };
        let unchanged = regular_file(&granted.path)
            .is_some_and(|real| real == granted.path && is_inside(&real, &granted.root));
        if unchanged {
            Ok(granted)
        } else {
            Err(GONE.into())
        }
    }

    /// Forgets the id; a grant made with it stays.
    pub fn close(&self, id: &str) {
        self.lock().ids.remove(id);
    }

    fn open(&self, granted: Granted) -> (String, Granted) {
        let id = new_id();
        let mut inner = self.lock();
        inner.tick += 1;
        let tick = inner.tick;
        inner.ids.insert(id.clone(), (granted.clone(), tick));
        while inner.ids.len() > MAX_OPEN_IDS {
            let oldest = inner
                .ids
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(k, _)| k.clone());
            match oldest {
                Some(k) => inner.ids.remove(&k),
                None => break,
            };
        }
        (id, granted)
    }

    fn grant(&self, granted: &Granted) {
        let mut inner = self.lock();
        let Inner {
            grants,
            grant_order,
            ..
        } = &mut *inner;
        if grants
            .insert(granted.path.clone(), granted.root.clone())
            .is_some()
        {
            grant_order.retain(|p| p != &granted.path);
        }
        grant_order.push_back(granted.path.clone());
        while grant_order.len() > MAX_GRANTS {
            if let Some(old) = grant_order.pop_front() {
                grants.remove(&old);
            }
        }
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

fn link_root(links: &ResolvedPaths, shown: &str, real: &Path) -> Option<PathBuf> {
    match links.check_with_root(shown) {
        Ok((resolved, root)) if resolved == real => Some(root),
        _ => None,
    }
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
