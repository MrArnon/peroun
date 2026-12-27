//! Previews held between the review and the save, with the exact bytes reviewed.

use super::off::OffRecord;
use super::types::ConfigEntry;

/// `bytes` `None` deletes the file.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    pub entry: ConfigEntry,
    pub base_hash: Option<String>,
    pub bytes: Option<Vec<u8>>,
    pub then: Option<Then>,
}

/// What happens after the write.
#[derive(Debug, Clone, PartialEq)]
pub enum Then {
    RecordOff(OffRecord),
    DropOff(String),
}

#[derive(Default)]
pub struct Previews {}

impl Previews {
    pub fn hold(&self, _held: Held, _now_ms: u64) -> String {
        String::new()
    }

    pub fn take(&self, _id: &str, _now_ms: u64) -> Option<Held> {
        None
    }
}
