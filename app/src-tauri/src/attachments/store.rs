use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_cli::text::clean_line;
use serde_json::Value;

use super::sniff::has_image_magic;
use super::{
    AttachError, Attachment, AttachmentKind, DROP_TTL, MAX_HELD_IMAGE_BYTES, MAX_IMAGE_BYTES,
    MAX_IMAGE_SIDE, MAX_MESSAGE_IMAGE_BYTES, MAX_PENDING, MAX_PENDING_IMAGE_BYTES, MAX_PER_MESSAGE,
    Taken, sniff_image,
};
use crate::agent::LiveSession;

const NAME_MAX_BYTES: usize = 120;
const SNIFF_BYTES: usize = 32;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct Pending {
    shown: Attachment,
    taken: Taken,
}

/// Attachments taken for one message, in the order asked for.
pub struct Held(Vec<Pending>);

impl Held {
    #[must_use]
    pub fn items(&self) -> Vec<Taken> {
        self.0.iter().map(|p| p.taken.clone()).collect()
    }

    #[must_use]
    pub fn into_taken(self) -> Vec<Taken> {
        self.0.into_iter().map(|p| p.taken).collect()
    }
}

#[derive(Default)]
struct Inner {
    next_id: u64,
    sessions: HashMap<String, Vec<Pending>>,
}

#[derive(Default)]
pub struct AttachmentStore {
    inner: Mutex<Inner>,
}

impl AttachmentStore {
    pub fn add_image(
        &self,
        key: &str,
        bytes: Vec<u8>,
        name: &str,
    ) -> Result<Attachment, AttachError> {
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err(AttachError::TooLarge);
        }
        let info = sniff_image(&bytes).ok_or(AttachError::NotImage)?;
        if info.width > MAX_IMAGE_SIDE || info.height > MAX_IMAGE_SIDE {
            return Err(AttachError::TooBig);
        }
        let mut name = clean_line(name, NAME_MAX_BYTES);
        if name.is_empty() {
            name = "pasted image".to_string();
        }
        self.insert(key, image(name, info, None, bytes))
    }

    pub fn add_path(&self, key: &str, path: &Path) -> Result<Attachment, AttachError> {
        if !path.is_absolute() {
            return Err(AttachError::NotFound);
        }
        if bad_name(path) {
            return Err(AttachError::BadName);
        }
        let real = super::plain(std::fs::canonicalize(path).map_err(|_| AttachError::NotFound)?);
        if bad_name(&real) {
            return Err(AttachError::BadName);
        }
        let meta = std::fs::metadata(&real).map_err(|_| AttachError::NotFound)?;
        let name = real.file_name().map_or_else(
            || real.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let name = clean_line(&name, NAME_MAX_BYTES);
        if meta.is_dir() {
            return self.insert(key, at_path(AttachmentKind::Folder, name, real, 0));
        }
        // Opening a pipe or a device could block for good, so only regular files are read.
        if meta.is_file()
            && let Some((info, bytes)) = read_image(&real, meta.len())?
        {
            return self.insert(key, image(name, info, Some(&real), bytes));
        }
        self.insert(key, at_path(AttachmentKind::File, name, real, meta.len()))
    }

    pub fn remove(&self, key: &str, id: &str) {
        if let Some(list) = lock(&self.inner).sessions.get_mut(key) {
            list.retain(|p| p.shown.id != id);
        }
    }

    pub fn take(&self, key: &str, ids: &[String]) -> Result<Vec<Taken>, AttachError> {
        Ok(self.hold(key, ids)?.into_taken())
    }

    /// Takes the attachments out but keeps them whole, so `put_back` can return them.
    pub fn hold(&self, key: &str, ids: &[String]) -> Result<Held, AttachError> {
        if ids.len() > MAX_PER_MESSAGE {
            return Err(AttachError::TooMany);
        }
        let mut inner = lock(&self.inner);
        let list = inner.sessions.get_mut(key).ok_or(AttachError::Unknown)?;
        let mut at = Vec::with_capacity(ids.len());
        for id in ids {
            let found = list
                .iter()
                .position(|p| &p.shown.id == id)
                .filter(|i| !at.contains(i))
                .ok_or(AttachError::Unknown)?;
            at.push(found);
        }
        let image_bytes: usize = at.iter().map(|&i| image_len(&list[i].taken)).sum();
        if image_bytes > MAX_MESSAGE_IMAGE_BYTES {
            return Err(AttachError::MessageTooLarge);
        }
        let mut slots: Vec<Option<Pending>> = std::mem::take(list).into_iter().map(Some).collect();
        let held = at.iter().filter_map(|&i| slots[i].take()).collect();
        *list = slots.into_iter().flatten().collect();
        Ok(Held(held))
    }

    /// Returns held attachments to the front of the session's list, ids unchanged. A session
    /// dropped meanwhile gets nothing back.
    pub fn put_back(&self, key: &str, held: Held) {
        let mut inner = lock(&self.inner);
        let Some(list) = inner.sessions.get_mut(key) else {
            return;
        };
        let rest = std::mem::take(list);
        *list = held.0.into_iter().chain(rest).collect();
    }

    pub fn drop_session(&self, key: &str) {
        lock(&self.inner).sessions.remove(key);
    }

    /// Forgets what waits for a session once the agent reports it closed. A restarted session
    /// takes a new key, so nothing could send these again.
    pub fn on_agent_event(&self, name: &str, payload: &Value) {
        if name == "agent-event"
            && payload["event"]["kind"] == "closed"
            && let Some(key) = payload["sessionKey"].as_str()
        {
            self.drop_session(key);
        }
    }

    /// Forgets what waits for a session that closed or is gone.
    pub fn drop_closed(&self, sessions: &[LiveSession]) {
        lock(&self.inner)
            .sessions
            .retain(|key, _| super::check_open(sessions, key).is_ok());
    }

    /// Bytes every session's waiting attachments hold.
    pub fn held_bytes(&self) -> usize {
        lock(&self.inner)
            .sessions
            .values()
            .flatten()
            .map(held_len)
            .sum()
    }

    // The preview goes back to the caller once and is not kept.
    fn insert(&self, key: &str, pending: Pending) -> Result<Attachment, AttachError> {
        let mut inner = lock(&self.inner);
        let id = format!("a-{}", inner.next_id + 1);
        let held: usize = inner.sessions.values().flatten().map(held_len).sum();
        let list = inner.sessions.entry(key.to_string()).or_default();
        let image_bytes: usize = list.iter().map(|p| image_len(&p.taken)).sum();
        let adding = image_len(&pending.taken);
        if list.len() >= MAX_PENDING
            || image_bytes + adding > MAX_PENDING_IMAGE_BYTES
            || held + adding > MAX_HELD_IMAGE_BYTES
        {
            return Err(AttachError::SessionFull);
        }
        let mut pending = pending;
        pending.shown.id = id;
        let shown = pending.shown.clone();
        pending.shown.preview_data_url = None;
        list.push(pending);
        inner.next_id += 1;
        Ok(shown)
    }
}

fn image_len(taken: &Taken) -> usize {
    match taken {
        Taken::Image { data, .. } => data.len(),
        Taken::Path { .. } => 0,
    }
}

fn held_len(p: &Pending) -> usize {
    image_len(&p.taken) + p.shown.preview_data_url.as_ref().map_or(0, String::len)
}

// A double quote would end the agent's `@"..."` mention, so it is refused with the rest.
fn bad_name(path: &Path) -> bool {
    let Some(text) = path.to_str() else {
        return true;
    };
    text.chars().any(|c| {
        c.is_control()
            || c == '"'
            || matches!(
                c,
                '\u{61c}'
                    | '\u{200b}'..='\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{2060}'..='\u{2064}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{feff}'
            )
    })
}

// Only a file whose first bytes look like an image is read further, and only within the limits.
fn read_image(path: &Path, len: u64) -> Result<Option<(super::ImageInfo, Vec<u8>)>, AttachError> {
    let mut file = File::open(path).map_err(|_| AttachError::NotFound)?;
    let mut head = Vec::with_capacity(SNIFF_BYTES);
    (&mut file)
        .take(SNIFF_BYTES as u64)
        .read_to_end(&mut head)
        .map_err(|_| AttachError::NotFound)?;
    if !has_image_magic(&head) || len > MAX_IMAGE_BYTES as u64 {
        return Ok(None);
    }
    let mut bytes = head;
    file.take(MAX_IMAGE_BYTES as u64 + 1 - bytes.len() as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| AttachError::NotFound)?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Ok(None);
    }
    Ok(sniff_image(&bytes)
        .filter(|i| i.width <= MAX_IMAGE_SIDE && i.height <= MAX_IMAGE_SIDE)
        .map(|i| (i, bytes)))
}

fn image(name: String, info: super::ImageInfo, path: Option<&Path>, data: Vec<u8>) -> Pending {
    let preview = format!("data:{};base64,{}", info.media_type, STANDARD.encode(&data));
    Pending {
        shown: Attachment {
            id: String::new(),
            kind: AttachmentKind::Image,
            name: name.clone(),
            path: path.map(|p| p.display().to_string()),
            media_type: Some(info.media_type.to_string()),
            bytes: data.len() as u64,
            width: Some(info.width),
            height: Some(info.height),
            preview_data_url: Some(preview),
        },
        taken: Taken::Image {
            name,
            media_type: info.media_type,
            data,
        },
    }
}

fn at_path(kind: AttachmentKind, name: String, path: PathBuf, bytes: u64) -> Pending {
    Pending {
        shown: Attachment {
            id: String::new(),
            kind,
            name,
            path: Some(path.display().to_string()),
            media_type: None,
            bytes,
            width: None,
            height: None,
            preview_data_url: None,
        },
        taken: Taken::Path { kind, path },
    }
}

struct DropEntry {
    at: Instant,
    paths: Vec<(PathBuf, bool)>,
}

#[derive(Default)]
pub struct DropLog {
    drops: Mutex<Vec<DropEntry>>,
}

impl DropLog {
    pub fn record(&self, paths: Vec<PathBuf>, at: Instant) {
        let mut drops = lock(&self.drops);
        drops.retain(|d| at.saturating_duration_since(d.at) < DROP_TTL);
        drops.push(DropEntry {
            at,
            paths: paths.into_iter().map(|p| (p, false)).collect(),
        });
    }

    /// All or nothing: every path must be unused in a drop younger than DROP_TTL at `now`.
    pub fn claim(&self, paths: &[PathBuf], now: Instant) -> Result<(), AttachError> {
        let mut drops = lock(&self.drops);
        let mut chosen: Vec<(usize, usize)> = Vec::with_capacity(paths.len());
        for path in paths {
            let found = drops
                .iter()
                .enumerate()
                .filter(|(_, d)| now.saturating_duration_since(d.at) < DROP_TTL)
                .find_map(|(i, d)| {
                    (0..d.paths.len())
                        .find(|&j| {
                            let (p, used) = &d.paths[j];
                            !used && p == path && !chosen.contains(&(i, j))
                        })
                        .map(|j| (i, j))
                })
                .ok_or(AttachError::NotDropped)?;
            chosen.push(found);
        }
        for (i, j) in chosen {
            drops[i].paths[j].1 = true;
        }
        Ok(())
    }
}
