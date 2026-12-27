//! Peroun's record of the hooks it turned off.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use peroun_config::Level;
use peroun_config::limits::MAX_MATCHER_CHARS;
use serde::{Deserialize, Serialize};

use super::types::{MAX_OFF_HOOKS, MAX_PEROUN_CONFIG_BYTES};

pub const TEXT_OFF_NOT_KEPT: &str =
    "The hook was removed, but Peroun could not keep it; its JSON is in the backups";
pub const TEXT_ON_NOT_DROPPED: &str = "The hook is on again, but Peroun could not drop its record; \
remove the record instead of turning it on again";
const TEXT_TOO_MANY: &str = "Too many hooks are turned off; turn some on or remove them";
const TEXT_NOT_WRITTEN: &str = "Peroun could not save its record of turned-off hooks";
const VERSION: u32 = 1;
const SET_ASIDE_KEPT: usize = 3;
const MAX_EVENT_CHARS: usize = 200;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OffRecord {
    pub key: String,
    pub level: Level,
    pub folder: Option<PathBuf>,
    pub event: String,
    pub matcher: Option<String>,
    pub json: serde_json::Value,
    pub off_ms: u64,
}

// The JSON holds the hook's command, which can embed a token, so only its size prints.
impl std::fmt::Debug for OffRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OffRecord")
            .field("key", &self.key)
            .field("level", &self.level)
            .field("folder", &self.folder)
            .field("event", &self.event)
            .field("matcher", &self.matcher)
            .field("json_bytes", &self.json.to_string().len())
            .field("off_ms", &self.off_ms)
            .finish()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OffFile {
    version: u32,
    off_hooks: Vec<OffRecord>,
}

pub struct OffRecords {
    path: PathBuf,
    records: Mutex<Vec<OffRecord>>,
    status: Mutex<Option<String>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl OffRecords {
    pub fn open(path: PathBuf) -> OffRecords {
        let (records, status) = match load(&path) {
            Loaded::Missing => (Vec::new(), None),
            Loaded::Good(records) => (records, None),
            Loaded::Broken => {
                let status = set_aside(&path).ok().flatten().map(|kept| {
                    format!("Turned-off hooks could not be read; the file was kept as {kept}")
                });
                (Vec::new(), status)
            }
        };
        OffRecords {
            path,
            records: Mutex::new(records),
            status: Mutex::new(status),
        }
    }

    pub fn rows(&self, level: Level, folder: Option<&Path>) -> Vec<OffRecord> {
        lock(&self.records)
            .iter()
            .filter(|r| r.level == level && r.folder.as_deref() == folder)
            .cloned()
            .collect()
    }

    /// `Err` with the line to show when one more record would pass the count or the file's size.
    pub fn fits(&self, r: &OffRecord) -> Result<(), String> {
        let records = lock(&self.records);
        with_one_more(&records, r).map(|_| ())
    }

    pub fn add(&self, r: OffRecord) -> Result<(), String> {
        let mut records = lock(&self.records);
        let (next, bytes) = with_one_more(&records, &r)?;
        write_atomic(&self.path, &bytes).map_err(|_| TEXT_NOT_WRITTEN.to_string())?;
        *records = next;
        Ok(())
    }

    pub fn drop(&self, key: &str) -> Result<(), String> {
        let mut records = lock(&self.records);
        let Some(at) = records.iter().position(|r| r.key == key) else {
            return Ok(());
        };
        let mut next = records.clone();
        next.remove(at);
        let bytes = encoded(&next).map_err(|_| TEXT_NOT_WRITTEN.to_string())?;
        write_atomic(&self.path, &bytes).map_err(|_| TEXT_NOT_WRITTEN.to_string())?;
        *records = next;
        Ok(())
    }

    /// The line saying the records could not be read, once.
    pub fn status(&self) -> Option<String> {
        lock(&self.status).take()
    }
}

// The records with `r` added and their file's bytes, within both caps.
fn with_one_more(
    records: &[OffRecord],
    r: &OffRecord,
) -> Result<(Vec<OffRecord>, Vec<u8>), String> {
    if records.len() >= MAX_OFF_HOOKS {
        return Err(TEXT_TOO_MANY.to_string());
    }
    let mut next = records.to_vec();
    next.push(r.clone());
    let bytes = encoded(&next).map_err(|_| TEXT_NOT_WRITTEN.to_string())?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_PEROUN_CONFIG_BYTES {
        return Err(TEXT_TOO_MANY.to_string());
    }
    Ok((next, bytes))
}

fn encoded(records: &[OffRecord]) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec_pretty(&OffFile {
        version: VERSION,
        off_hooks: records.to_vec(),
    })
}

enum Loaded {
    Missing,
    Good(Vec<OffRecord>),
    Broken,
}

fn load(path: &Path) -> Loaded {
    let file = match std::fs::File::open(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Loaded::Missing,
        Err(_) => return Loaded::Broken,
        Ok(file) => file,
    };
    let mut bytes = Vec::new();
    if file
        .take(MAX_PEROUN_CONFIG_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .is_err()
        || u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_PEROUN_CONFIG_BYTES
    {
        return Loaded::Broken;
    }
    match serde_json::from_slice::<OffFile>(&bytes) {
        Ok(file)
            if file.version == VERSION
                && file.off_hooks.len() <= MAX_OFF_HOOKS
                && file.off_hooks.iter().all(valid) =>
        {
            Loaded::Good(file.off_hooks)
        }
        _ => Loaded::Broken,
    }
}

fn valid(r: &OffRecord) -> bool {
    r.key.len() == 16
        && r.key
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && !r.event.is_empty()
        && r.event.chars().count() <= MAX_EVENT_CHARS
        && r.matcher
            .as_ref()
            .is_none_or(|m| m.chars().count() <= MAX_MATCHER_CHARS)
        && r.json.is_object()
        && r.folder.as_deref().is_none_or(Path::is_absolute)
        && !matches!(r.level, Level::Managed | Level::CommandLine)
}

/// Renames the file to `<name>.corrupt-<ms>[-<n>]` and keeps the newest of them; `None` when
/// the file is gone already.
fn set_aside(path: &Path) -> std::io::Result<Option<String>> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(std::io::Error::other("no folder for the record"));
    };
    let prefix = format!("{}.corrupt-", name.to_string_lossy());
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let mut kept = format!("{prefix}{ms}");
    let mut n = 0;
    while std::fs::symlink_metadata(dir.join(&kept)).is_ok() {
        n += 1;
        kept = format!("{prefix}{ms}-{n}");
    }
    match std::fs::rename(path, dir.join(&kept)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        other => other?,
    }
    prune(dir, &prefix);
    Ok(Some(kept))
}

fn prune(dir: &Path, prefix: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let order = |suffix: &str| -> Option<(u128, u32)> {
        let (ms, n) = suffix.split_once('-').unwrap_or((suffix, "0"));
        Some((ms.parse().ok()?, n.parse().ok()?))
    };
    let mut kept: Vec<((u128, u32), PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            Some((order(name.strip_prefix(prefix)?)?, e.path()))
        })
        .collect();
    kept.sort_by_key(|k| std::cmp::Reverse(k.0));
    for (_, old) in kept.into_iter().skip(SET_ASIDE_KEPT) {
        let _ = std::fs::remove_file(old);
    }
}

// Through a new file in the same folder, so a reader sees the old records or the new, never part.
fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .ok_or_else(|| std::io::Error::other("no folder for the record"))?;
    std::fs::create_dir_all(dir)?;
    let name = path
        .file_name()
        .map_or_else(Default::default, |n| n.to_string_lossy().into_owned());
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".{name}.{}-{nanos}-{n}.tmp", std::process::id()));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let written = opts.open(&tmp).and_then(|mut out| {
        out.write_all(bytes)?;
        out.sync_all()
    });
    let renamed = written.and_then(|()| std::fs::rename(&tmp, path));
    if renamed.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    renamed
}

#[cfg(test)]
mod tests {
    use super::super::previews::Then;
    use super::*;

    #[test]
    fn debug_holds_no_command() {
        let secret = "fake-token-0123456789";
        let record = OffRecord {
            key: "0123456789abcdef".to_string(),
            level: Level::User,
            folder: None,
            event: "Stop".to_string(),
            matcher: None,
            json: serde_json::json!({ "type": "command", "command": format!("notify {secret}") }),
            off_ms: 1,
        };
        let printed = format!("{record:?} {:?}", Then::RecordOff(record.clone()));
        assert!(!printed.contains(secret), "{printed}");
        assert!(printed.contains("json_bytes"));
    }
}
