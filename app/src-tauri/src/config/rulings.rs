//! The levels the agent's own order rules out of editing, kept for the app's run.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use peroun_config::{Level, Roots};

use super::types::{ConfigProvenance, TEXT_OTHER_CONFIG_DIR, TEXT_SAME_FILE};
use super::write::canonical_form;

/// Each ruled canonical settings file and level, with its line, for the app's run.
#[derive(Default)]
pub struct Rulings {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    entries: Vec<Entry>,
    /// The folders recorded so far, `None` for everywhere.
    recorded: Vec<Option<PathBuf>>,
}

struct Entry {
    file: PathBuf,
    level: Level,
    line: &'static str,
    folder: Option<PathBuf>,
}

impl Rulings {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn real(path: &Path) -> PathBuf {
    canonical_form(path).unwrap_or_else(|| path.to_path_buf())
}

pub fn record(rulings: &Rulings, folder: Option<&Path>, ruled: &[(PathBuf, Level, &'static str)]) {
    put(&mut rulings.lock(), folder.map(real), ruled);
}

// The user level does not depend on the folder, so its entries go whatever folder records.
fn put(inner: &mut Inner, folder: Option<PathBuf>, ruled: &[(PathBuf, Level, &'static str)]) {
    inner
        .entries
        .retain(|e| e.level != Level::User && e.folder != folder);
    inner
        .entries
        .extend(ruled.iter().map(|(file, level, line)| Entry {
            file: real(file),
            level: *level,
            line,
            folder: folder.clone(),
        }));
    if !inner.recorded.contains(&folder) {
        inner.recorded.push(folder);
    }
}

/// Reads the agent's order once, from the folder that stands for everywhere, when no overview
/// has recorded one yet; a failed read records nothing, so the next write asks again.
pub fn ensure_with(
    rulings: &Rulings,
    roots: &Roots,
    scratch: &Path,
    provenance: &dyn Fn(&Path) -> Result<ConfigProvenance, String>,
) {
    if !rulings.lock().recorded.is_empty() {
        return;
    }
    let Some(answer) = provenance(scratch).ok().filter(|a| a.error.is_none()) else {
        return;
    };
    let config = real(&roots.config);
    let outside = answer.tiers.iter().any(|t| {
        t.source == "user"
            && t.path
                .as_ref()
                .is_some_and(|p| !real(Path::new(p)).starts_with(&config))
    });
    let ruled = match outside {
        true => vec![(
            config.join("settings.json"),
            Level::User,
            TEXT_OTHER_CONFIG_DIR,
        )],
        false => Vec::new(),
    };
    let mut inner = rulings.lock();
    if inner.recorded.is_empty() {
        put(&mut inner, None, &ruled);
    }
}

/// The line a write to `path` at `level` is refused with, if its level is ruled.
pub fn refusal(rulings: &Rulings, path: &Path, level: Level) -> Option<&'static str> {
    let path = real(path);
    let inner = rulings.lock();
    inner
        .entries
        .iter()
        .find(|e| refuses(e, &path, level))
        .map(|e| e.line)
}

// A user ruling covers every file of the config folder; a same-file ruling every project write
// of the folder that recorded it.
fn refuses(entry: &Entry, path: &Path, level: Level) -> bool {
    if entry.line == TEXT_OTHER_CONFIG_DIR {
        level == Level::User || entry.file.parent().is_some_and(|dir| path.starts_with(dir))
    } else if entry.line == TEXT_SAME_FILE {
        level == Level::Project && entry.folder.as_ref().is_some_and(|f| path.starts_with(f))
    } else {
        level == entry.level && path == entry.file
    }
}
