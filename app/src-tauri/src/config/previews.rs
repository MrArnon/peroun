//! Previews held between the review and the save, with the exact bytes reviewed.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};

use super::off::OffRecord;
use super::types::{ConfigEntry, MAX_PREVIEWS, PREVIEW_TTL};
use crate::profiles::Profile;

/// `bytes` `None` deletes the file.
#[derive(Clone, PartialEq)]
pub struct Held {
    pub entry: ConfigEntry,
    pub base_hash: Option<String>,
    pub bytes: Option<Vec<u8>>,
    pub then: Option<Then>,
}

// The bytes may hold secrets, so only their size prints.
impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Held")
            .field("entry", &self.entry)
            .field("base_hash", &self.base_hash)
            .field("bytes_len", &self.bytes.as_ref().map(Vec::len))
            .field("then", &self.then.is_some())
            .finish()
    }
}

/// What happens after the write; `Debug` comes from [`OffRecord`], which hides the command.
#[derive(Debug, Clone, PartialEq)]
pub enum Then {
    RecordOff(OffRecord),
    DropOff(String),
    /// Moves `env.<name>` into the new profile's key.
    MoveKey {
        name: String,
        profile: Profile,
    },
}

#[derive(Default)]
pub struct Previews {
    held: Mutex<VecDeque<(String, u64, Held)>>,
}

impl Previews {
    fn lock(&self) -> MutexGuard<'_, VecDeque<(String, u64, Held)>> {
        self.held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Holds the preview for [`PREVIEW_TTL`]; past [`MAX_PREVIEWS`] the oldest goes.
    pub fn hold(&self, held: Held, now_ms: u64) -> String {
        let id = format!("prv-{}", &peroun_edit::text::hash_hex(&seed())[..16]);
        let mut all = self.lock();
        all.retain(|(_, at, _)| !expired(*at, now_ms));
        all.push_back((id.clone(), now_ms, held));
        while all.len() > MAX_PREVIEWS {
            all.pop_front();
        }
        id
    }

    /// The held preview, once; `None` when it is unknown, taken or expired.
    pub fn take(&self, id: &str, now_ms: u64) -> Option<Held> {
        self.take_timed(id, now_ms).map(|(held, _)| held)
    }

    /// The held preview and when it was held, once.
    pub(crate) fn take_timed(&self, id: &str, now_ms: u64) -> Option<(Held, u64)> {
        let mut all = self.lock();
        let at = all.iter().position(|(held_id, _, _)| held_id == id)?;
        let (_, held_at, held) = all.remove(at)?;
        (!expired(held_at, now_ms)).then_some((held, held_at))
    }

    /// Holds a taken preview again under its id and first time, as if it was never taken.
    pub(crate) fn put_back(&self, id: &str, held: Held, held_at: u64) {
        let mut all = self.lock();
        all.push_back((id.to_string(), held_at, held));
        while all.len() > MAX_PREVIEWS {
            all.pop_front();
        }
    }
}

fn expired(at: u64, now_ms: u64) -> bool {
    let ttl = u64::try_from(PREVIEW_TTL.as_millis()).unwrap_or(u64::MAX);
    now_ms.saturating_sub(at) >= ttl
}

// Ids are unguessable, so a page cannot name a preview it was not shown.
fn seed() -> Vec<u8> {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut out = Vec::new();
    for round in 0..2u64 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
        h.write_u64(round);
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        out.extend(h.finish().to_le_bytes());
    }
    out
}
