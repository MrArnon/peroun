use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use zip::ZipArchive;

use crate::slides::{DeckError, MAX_DECK_BYTES, MAX_PART_BYTES, MAX_ZIP_ENTRIES};

const EOCD: [u8; 4] = *b"PK\x05\x06";
const EOCD_LEN: usize = 22;
const ZIP64_LOCATOR: [u8; 4] = *b"PK\x06\x07";
const ZIP64_LOCATOR_LEN: usize = 20;
const ZIP64_EOCD_SIG: [u8; 4] = *b"PK\x06\x06";
const MAX_COMMENT: usize = u16::MAX as usize;

/// An archive whose parts are looked up by name and read within the part and deck bounds.
pub(crate) struct Package {
    archive: ZipArchive<BufReader<File>>,
    remaining: u64,
}

impl Package {
    pub(crate) fn open(path: &Path) -> Result<Self, DeckError> {
        let mut file = File::open(path).map_err(|_| DeckError::Unreadable)?;
        if declared_entries(&mut file)? > MAX_ZIP_ENTRIES as u64 {
            return Err(DeckError::TooLarge);
        }
        file.seek(SeekFrom::Start(0))
            .map_err(|_| DeckError::Unreadable)?;
        let archive = ZipArchive::new(BufReader::new(file)).map_err(|_| DeckError::Unreadable)?;
        if archive.len() > MAX_ZIP_ENTRIES {
            return Err(DeckError::TooLarge);
        }
        Ok(Self {
            archive,
            remaining: MAX_DECK_BYTES,
        })
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.archive.index_for_name(name).is_some()
    }

    /// A part that must be there, at most `MAX_PART_BYTES` unpacked.
    pub(crate) fn read(&mut self, name: &str) -> Result<Vec<u8>, DeckError> {
        self.read_within(name, MAX_PART_BYTES)?
            .ok_or(DeckError::Unreadable)
    }

    /// `None` when the part is missing or unreadable; over `limit` it is too large.
    fn read_within(&mut self, name: &str, limit: u64) -> Result<Option<Vec<u8>>, DeckError> {
        let Ok(mut part) = self.archive.by_name(name) else {
            return Ok(None);
        };
        let cap = limit.min(self.remaining);
        let mut bytes = Vec::new();
        let read = (&mut part).take(cap + 1).read_to_end(&mut bytes);
        let len = bytes.len() as u64;
        if len > cap {
            return Err(DeckError::TooLarge);
        }
        self.remaining -= len;
        Ok(read.ok().map(|_| bytes))
    }

    /// An optional part at most `limit` unpacked; a larger one is left out.
    pub(crate) fn read_optional(
        &mut self,
        name: &str,
        limit: u64,
    ) -> Result<Option<Vec<u8>>, DeckError> {
        let declared = self
            .archive
            .by_name(name)
            .map(|part| part.size())
            .unwrap_or(0);
        if declared > limit {
            return Ok(None);
        }
        if limit < self.remaining {
            return match self.read_within(name, limit) {
                Err(DeckError::TooLarge) => Ok(None),
                other => other,
            };
        }
        self.read_within(name, limit)
    }
}

/// The largest entry count any end-of-central-directory record in the tail declares, read before
/// the archive's directory is parsed.
fn declared_entries(file: &mut File) -> Result<u64, DeckError> {
    let len = file
        .seek(SeekFrom::End(0))
        .map_err(|_| DeckError::Unreadable)?;
    let window = len.min((EOCD_LEN + MAX_COMMENT + ZIP64_LOCATOR_LEN) as u64);
    let tail = read_at(file, len - window, window as usize)?;
    let mut found = None;
    for at in (0..=tail.len().saturating_sub(EOCD_LEN)).rev() {
        if tail.len() < EOCD_LEN || tail[at..at + 4] != EOCD {
            continue;
        }
        let record = &tail[at..at + EOCD_LEN];
        let mut count = u64::from(u16::from_le_bytes([record[10], record[11]]));
        let offset = u32::from_le_bytes([record[16], record[17], record[18], record[19]]);
        if (count == u64::from(u16::MAX) || offset == u32::MAX) && at >= ZIP64_LOCATOR_LEN {
            let locator = &tail[at - ZIP64_LOCATOR_LEN..at];
            if locator[..4] == ZIP64_LOCATOR {
                let mut start = [0; 8];
                start.copy_from_slice(&locator[8..16]);
                if let Ok(record) = read_at(file, u64::from_le_bytes(start), 40)
                    && record[..4] == ZIP64_EOCD_SIG
                {
                    let mut total = [0; 8];
                    total.copy_from_slice(&record[32..40]);
                    let total = u64::from_le_bytes(total);
                    count = if count == u64::from(u16::MAX) {
                        total
                    } else {
                        count.max(total)
                    };
                }
            }
        }
        found = Some(found.map_or(count, |seen: u64| seen.max(count)));
    }
    found.ok_or(DeckError::Unreadable)
}

fn read_at(file: &mut File, start: u64, len: usize) -> Result<Vec<u8>, DeckError> {
    file.seek(SeekFrom::Start(start))
        .map_err(|_| DeckError::Unreadable)?;
    let mut bytes = vec![0; len];
    file.read_exact(&mut bytes)
        .map_err(|_| DeckError::Unreadable)?;
    Ok(bytes)
}
