//! Other agents' configuration files, listed and shown read-only.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use peroun_config::limits::MAX_OTHER_FILE_BYTES;
use peroun_config::others::{self as core, Notation, OtherFound};

use super::overview::OverviewDeps;
use super::types::{
    MAX_CONFIG_IDS, OtherAgent, OtherAgents, OtherFile, OtherLevel, OtherText, TEXT_NOT_KNOWN,
    TEXT_NOT_TEXT, TEXT_OTHER_UNDOCUMENTED, TEXT_OTHER_UNKNOWN,
};
use crate::known_folder::check_known;

const NOT_LISTED: &str = "Not a file Peroun listed";
const UNREADABLE: &str = "The file could not be read";
const BOM: &[u8] = b"\xEF\xBB\xBF";
/// Agents whose makers document no configuration files; none today.
const UNDOCUMENTED: &[&str] = &[];

/// The `oth-<n>` ids issued for the app's run, each naming a path and its notation.
#[derive(Default)]
pub struct OtherIds {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    next: u64,
    /// id → (listing key, canonical path, notation)
    entries: HashMap<String, (String, PathBuf, Notation)>,
    by_key: HashMap<String, String>,
    order: VecDeque<String>,
}

impl OtherIds {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The id already issued for the listing's key, or a new one; past the cap the oldest goes.
    fn issue(&self, key: String, path: PathBuf, notation: Notation) -> String {
        let mut inner = self.lock();
        if let Some(id) = inner.by_key.get(&key).cloned() {
            inner.entries.insert(id.clone(), (key, path, notation));
            return id;
        }
        inner.next += 1;
        let id = format!("oth-{}", inner.next);
        inner.by_key.insert(key.clone(), id.clone());
        inner.entries.insert(id.clone(), (key, path, notation));
        inner.order.push_back(id.clone());
        while inner.entries.len() > MAX_CONFIG_IDS as usize {
            let Some(old) = inner.order.pop_front() else {
                break;
            };
            if let Some((key, ..)) = inner.entries.remove(&old) {
                inner.by_key.remove(&key);
            }
        }
        id
    }

    fn entry(&self, id: &str) -> Option<(PathBuf, Notation)> {
        let inner = self.lock();
        inner.entries.get(id).map(|(_, p, n)| (p.clone(), *n))
    }
}

pub fn other_agents_with(
    deps: &OverviewDeps<'_>,
    ids: &OtherIds,
    system: &Path,
    installed: &dyn Fn(&str) -> bool,
    folder: Option<&str>,
) -> Result<OtherAgents, String> {
    let project = match folder {
        None => None,
        Some(f) if !Path::new(f).is_absolute() => return Err(TEXT_NOT_KNOWN.to_string()),
        Some(f) => Some(check_known(f, deps.known).map_err(|_| TEXT_NOT_KNOWN.to_string())?),
    };
    let found = core::other_files(deps.env, system, project.as_deref());
    let agents = peroun_agents::rows::rows()
        .iter()
        .map(|row| {
            let installed = installed(row.id);
            let note = if UNDOCUMENTED.contains(&row.id) {
                Some(TEXT_OTHER_UNDOCUMENTED)
            } else if !core::AGENT_FILES.iter().any(|s| s.agent == row.id) {
                Some(TEXT_OTHER_UNKNOWN)
            } else {
                None
            };
            let files = match note {
                Some(_) => Vec::new(),
                None => found
                    .iter()
                    .filter(|f| f.agent == row.id)
                    .map(|f| listed(ids, f))
                    .collect(),
            };
            OtherAgent {
                id: row.id.to_string(),
                installed,
                files,
                note: note.map(str::to_string),
            }
        })
        .collect();
    Ok(OtherAgents { agents })
}

fn listed(ids: &OtherIds, f: &OtherFound) -> OtherFile {
    let level = match f.level {
        core::OtherLevel::System => OtherLevel::System,
        core::OtherLevel::User => OtherLevel::User,
        core::OtherLevel::Project => OtherLevel::Project,
    };
    let path = real(&f.path);
    let key = format!("{}\0{level:?}\0{}", f.agent, f.path.display());
    OtherFile {
        id: ids.issue(key, path.clone(), f.notation),
        level,
        label: f.label.clone(),
        path: path.to_string_lossy().into_owned(),
        exists: f.exists,
        bytes: f.bytes,
        problem: None,
    }
}

/// The canonical path, or the canonical folder and the name for a file not there.
fn real(path: &Path) -> PathBuf {
    if let Ok(real) = fs::canonicalize(path) {
        return real;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => fs::canonicalize(parent)
            .map(|p| p.join(name))
            .unwrap_or_else(|_| path.to_path_buf()),
        _ => path.to_path_buf(),
    }
}

pub fn other_text_with(ids: &OtherIds, item_id: &str) -> Result<OtherText, String> {
    let (path, notation) = ids.entry(item_id).ok_or(NOT_LISTED)?;
    // The listed path is canonical, so a link put in its way since then changes it.
    let unchanged = fs::canonicalize(&path).is_ok_and(|now| now == path);
    let file = fs::File::open(&path).ok().filter(|_| unchanged);
    let file = file.filter(|f| f.metadata().is_ok_and(|m| m.is_file()) && same_file(f, &path));
    let mut bytes = Vec::new();
    file.ok_or(UNREADABLE)?
        .take(MAX_OTHER_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| UNREADABLE)?;
    // A link swapped in and out around the open is caught by one of the two checks.
    if !fs::canonicalize(&path).is_ok_and(|now| now == path) {
        return Err(UNREADABLE.to_string());
    }
    let cut = bytes.len() > MAX_OTHER_FILE_BYTES;
    bytes.truncate(MAX_OTHER_FILE_BYTES);
    let body = bytes.strip_prefix(BOM).unwrap_or(&bytes);
    let text = match std::str::from_utf8(body) {
        Ok(text) => text,
        // A character the cut split in two is dropped, not taken for binary.
        Err(e) if cut && e.error_len().is_none() => {
            std::str::from_utf8(&body[..e.valid_up_to()]).map_err(|_| TEXT_NOT_TEXT)?
        }
        Err(_) => return Err(TEXT_NOT_TEXT.to_string()),
    };
    let (text, masked) = core::masked_lines(text, notation);
    Ok(OtherText { text, masked, cut })
}

/// Whether the open file is the one the canonical path names now.
#[cfg(unix)]
fn same_file(file: &fs::File, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (file.metadata(), fs::metadata(path)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_file(_: &fs::File, _: &Path) -> bool {
    true
}
