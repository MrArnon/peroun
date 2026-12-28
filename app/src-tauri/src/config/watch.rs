//! Changes made outside Peroun to the files open sessions read.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, UNIX_EPOCH};

use peroun_config::applies::{Applies, applies, changed};
use peroun_config::document::parse;
use peroun_config::limits::{MAX_SETTINGS_BYTES, MAX_WATCHED_FILES, SERVER_KEYS};
use peroun_config::locations::roots;
use peroun_config::stamps::{FileStamp, stamps};
use peroun_config::{Category, ItemKind, Level};
use peroun_paths::Env;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use super::notice::reached;
use super::types::{
    CATEGORY_WORDS, ConfigState, MAX_WATCHED_FOLDERS, OUTSIDE_POLL_MS, OUTSIDE_SETTLE_POLLS,
    TEXT_NOTICE_OUTSIDE, TEXT_NOTICE_OUTSIDE_NEW, Written,
};
use super::write::decode;
use crate::agent::AgentState;
use crate::{LiveSession, check_known, known_folders};

/// Size and modification time in ms; `None` for a file that is not there.
type Seen = Option<(u64, u64)>;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Owner {
    User,
    Folder(PathBuf),
}

struct File {
    owner: Owner,
    /// Level and kind as the walk names them; `None` until a poll lists the file.
    item: Option<(Level, ItemKind)>,
    base: Seen,
    /// A settings file's value at the baseline; `None` when it does not parse.
    value: Option<Value>,
    /// The stamp last seen away from the baseline, and for how many polls in a row.
    pending: Option<(Seen, u32)>,
    /// A file Peroun wrote that one poll has not listed yet.
    missed: bool,
}

#[derive(Default)]
struct State {
    files: HashMap<PathBuf, File>,
    folders: Vec<PathBuf>,
    /// The user level's folder; `None` until the first poll with a session.
    config: Option<PathBuf>,
}

impl State {
    /// The watched level a path belongs to: the deepest folder holding it.
    fn owner_of(&self, path: &Path, user: bool) -> Option<Owner> {
        let config = self.config.as_ref().filter(|c| user && path.starts_with(c));
        let folder = self
            .folders
            .iter()
            .filter(|f| path.starts_with(f))
            .max_by_key(|f| f.components().count());
        match (config, folder) {
            (Some(c), Some(f)) if f.components().count() > c.components().count() => {
                Some(Owner::Folder(f.clone()))
            }
            (Some(_), _) => Some(Owner::User),
            (None, f) => f.cloned().map(Owner::Folder),
        }
    }
}

fn seen_of(stamp: Option<&FileStamp>) -> Seen {
    stamp.map(|s| (s.bytes, s.modified_ms))
}

fn seen_now(path: &Path) -> Seen {
    let meta = fs::metadata(path).ok()?;
    let ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    Some((meta.len(), ms))
}

/// A settings file's value up to `MAX_SETTINGS_BYTES`; an absent file is empty.
fn value_of(path: &Path) -> Option<Value> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Some(Value::Object(serde_json::Map::new()));
        }
        Err(_) => return None,
    };
    let cap = u64::try_from(MAX_SETTINGS_BYTES).unwrap_or(u64::MAX);
    let mut bytes = Vec::new();
    file.take(cap.saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MAX_SETTINGS_BYTES {
        return None;
    }
    let text = decode(&bytes)?;
    parse(&text).ok().map(|doc| doc.value().clone())
}

/// What the plugin and marketplace commands write is left out.
fn without_server_keys(value: &Value) -> Value {
    let mut value = value.clone();
    if let Some(map) = value.as_object_mut() {
        for key in SERVER_KEYS {
            map.remove(key);
        }
    }
    value
}

/// The categories of a change that a session reads only when it starts.
fn categories(kind: ItemKind, old: Option<&Value>, new: Option<&Value>) -> Vec<Category> {
    let found = match kind {
        ItemKind::Settings => match (old, new) {
            (Some(a), Some(b)) => changed(&without_server_keys(a), &without_server_keys(b)),
            _ => vec![Category::Other],
        },
        ItemKind::Instructions => vec![Category::Instructions],
        ItemKind::Agent => vec![Category::Agents],
        ItemKind::Command => vec![Category::Commands],
        ItemKind::Skill | ItemKind::SkillFile => vec![Category::Skills],
        ItemKind::OutputStyle => vec![Category::OutputStyles],
        ItemKind::Keybindings => vec![Category::Keybindings],
        ItemKind::Memory => Vec::new(),
    };
    found
        .into_iter()
        .filter(|c| applies(*c) != Applies::Now)
        .collect()
}

fn notice_line(mut categories: Vec<Category>) -> String {
    categories.sort_by_key(|c| *c as u8);
    categories.dedup();
    let restart = categories.iter().any(|c| applies(*c) == Applies::Restart);
    let words: Vec<&str> = categories
        .iter()
        .filter_map(|c| CATEGORY_WORDS.iter().find(|(k, _)| k == c).map(|(_, w)| *w))
        .collect();
    let template = if restart {
        TEXT_NOTICE_OUTSIDE
    } else {
        TEXT_NOTICE_OUTSIDE_NEW
    };
    template.replace("{list}", &words.join(", "))
}

/// Moves `file` towards `now`; true when a different stamp has settled and become the baseline.
fn settles(file: &mut File, now: Seen) -> bool {
    if now == file.base {
        file.pending = None;
        return false;
    }
    let polls = match file.pending {
        Some((seen, polls)) if seen == now => polls.saturating_add(1),
        _ => 1,
    };
    if polls >= OUTSIDE_SETTLE_POLLS {
        file.base = now;
        file.pending = None;
        true
    } else {
        file.pending = Some((now, polls));
        false
    }
}

pub struct Watch {
    state: Mutex<State>,
}

impl Watch {
    pub fn new() -> Watch {
        Watch {
            state: Mutex::new(State::default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Forgets every baseline, so the next session's poll starts afresh.
    fn clear(&self) {
        *self.lock() = State::default();
    }

    /// Takes a file Peroun wrote as the new baseline.
    pub fn wrote(&self, path: &Path) {
        let json = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"));
        let seen = seen_now(path);
        let value = if json { value_of(path) } else { None };
        let mut state = self.lock();
        let key = match state.files.contains_key(path) {
            true => Some(path.to_path_buf()),
            false => fs::canonicalize(path)
                .ok()
                .filter(|real| state.files.contains_key(real)),
        };
        if let Some(file) = key.and_then(|k| state.files.get_mut(&k)) {
            file.base = seen;
            file.value = value;
            file.pending = None;
            return;
        }
        let Some(owner) = state.owner_of(path, true) else {
            return;
        };
        let file = File {
            owner,
            item: None,
            base: seen,
            value,
            pending: None,
            missed: false,
        };
        state.files.insert(path.to_path_buf(), file);
    }

    /// Compares the watched files once; `post(session key, line)` gives a session its notice.
    pub fn poll_with(
        &self,
        env: &Env,
        known: &[PathBuf],
        live: &[LiveSession],
        post: &dyn Fn(&str, &str),
    ) {
        let sessions: Vec<&LiveSession> = live
            .iter()
            .filter(|s| s.agent_id.is_none() && s.state != "closed")
            .collect();
        if sessions.is_empty() {
            self.clear();
            return;
        }
        let mut folders: Vec<PathBuf> = Vec::new();
        for session in sessions {
            if folders.len() >= MAX_WATCHED_FOLDERS {
                break;
            }
            if let Ok(folder) = check_known(&session.cwd, known)
                && !folders.contains(&folder)
            {
                folders.push(folder);
            }
        }
        let mut roots = roots(env, None);
        if let Ok(real) = fs::canonicalize(&roots.config) {
            roots.config = real;
        }
        let now = stamps(&roots, &folders);
        let lines = self.compare(roots.config, folders, now, live);
        for (key, line) in lines {
            post(&key, &line);
        }
    }

    fn compare(
        &self,
        config: PathBuf,
        folders: Vec<PathBuf>,
        now: Vec<FileStamp>,
        live: &[LiveSession],
    ) -> Vec<(String, String)> {
        let mut state = self.lock();
        let first = state.config.as_ref() != Some(&config);
        let joining: Vec<PathBuf> = folders
            .iter()
            .filter(|f| !state.folders.contains(f))
            .cloned()
            .collect();
        state.files.retain(|_, file| match &file.owner {
            Owner::User => !first,
            Owner::Folder(f) => folders.contains(f) && !joining.contains(f),
        });
        state.config = Some(config);
        state.folders = folders;
        let capped = now.len() >= MAX_WATCHED_FILES;
        let now: HashMap<PathBuf, FileStamp> =
            now.into_iter().map(|s| (s.path.clone(), s)).collect();
        for stamp in now.values() {
            if state.files.contains_key(&stamp.path) {
                continue;
            }
            let Some(owner) = state.owner_of(&stamp.path, stamp.level == Level::User) else {
                continue;
            };
            let joined = match &owner {
                Owner::User => first,
                Owner::Folder(f) => joining.contains(f),
            };
            let settings = stamp.kind == ItemKind::Settings;
            let file = File {
                owner,
                item: Some((stamp.level, stamp.kind)),
                base: if joined { seen_of(Some(stamp)) } else { None },
                value: match (joined, settings) {
                    (true, true) => value_of(&stamp.path),
                    _ => Some(Value::Object(serde_json::Map::new())),
                },
                pending: None,
                missed: false,
            };
            state.files.insert(stamp.path.clone(), file);
        }
        let mut written: Vec<Written> = Vec::new();
        let mut gone: Vec<PathBuf> = Vec::new();
        for (path, file) in &mut state.files {
            let stamp = now.get(path);
            if let Some(s) = stamp {
                file.item = Some((s.level, s.kind));
            } else if file.item.is_none() {
                // Not watched after all, unless the walk ran before the write.
                if std::mem::replace(&mut file.missed, true) {
                    gone.push(path.clone());
                }
                continue;
            } else if capped && path.exists() {
                continue;
            }
            let seen = seen_of(stamp);
            let moved = settles(file, seen);
            if file.base.is_none() && file.pending.is_none() {
                gone.push(path.clone());
            }
            let Some((level, kind)) = file.item.filter(|_| moved) else {
                continue;
            };
            let new = match kind {
                ItemKind::Settings => value_of(path),
                _ => None,
            };
            let found = categories(kind, file.value.as_ref(), new.as_ref());
            file.value = new;
            if found.is_empty() {
                continue;
            }
            let folder = match &file.owner {
                Owner::User => None,
                Owner::Folder(f) => Some(f.clone()),
            };
            written.push(Written {
                level,
                folder,
                kind,
                categories: found,
            });
        }
        for path in gone {
            state.files.remove(&path);
        }
        drop(state);
        lines(&written, live)
    }
}

/// One line per session the changes reach, with the categories of all of them.
fn lines(written: &[Written], live: &[LiveSession]) -> Vec<(String, String)> {
    let mut per: Vec<(String, Vec<Category>)> = Vec::new();
    for change in written {
        for key in reached(change, live) {
            match per.iter_mut().find(|(k, _)| *k == key) {
                Some((_, found)) => found.extend(change.categories.iter().copied()),
                None => per.push((key, change.categories.clone())),
            }
        }
    }
    per.into_iter()
        .map(|(key, found)| (key, notice_line(found)))
        .collect()
}

impl Default for Watch {
    fn default() -> Watch {
        Watch::new()
    }
}

/// Polls the watched files on a thread of its own while the app runs.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("config-watch".into())
        .spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(OUTSIDE_POLL_MS));
                poll_app(&app);
            }
        });
}

fn poll_app(app: &AppHandle) {
    let Some(config) = app.try_state::<ConfigState>() else {
        return;
    };
    let live = app
        .try_state::<AgentState>()
        .map(|agents| agents.list())
        .unwrap_or_default();
    if live.is_empty() {
        config.watch.clear();
        return;
    }
    let Some(agents) = app.try_state::<AgentState>() else {
        return;
    };
    let host = agents.host();
    let known = known_folders(app);
    config
        .watch
        .poll_with(host.agent_env(), &known, &live, &|key, text| {
            host.post_notice(key, text);
        });
}
