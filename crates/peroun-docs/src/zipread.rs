use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use zip::ZipArchive;

use crate::slides::{DeckError, MAX_DECK_BYTES, MAX_PART_BYTES, MAX_ZIP_ENTRIES};

const EOCD: [u8; 4] = *b"PK\x05\x06";
const EOCD_LEN: usize = 22;
/// Covers every place a reader looks for the record: the record, a full comment and some slack.
const TAIL: u64 = 1 << 17;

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
/// the archive's directory is parsed. A record that may lead to ZIP64 data is refused: a deck
/// within the entry and file bounds never needs it, and its count is not known here.
fn declared_entries(file: &mut File) -> Result<u64, DeckError> {
    let len = file
        .seek(SeekFrom::End(0))
        .map_err(|_| DeckError::Unreadable)?;
    let window = len.min(TAIL);
    let tail = read_at(file, len - window, window as usize)?;
    entries_in_tail(&tail)
}

fn entries_in_tail(tail: &[u8]) -> Result<u64, DeckError> {
    let mut found: Option<u64> = None;
    for at in (0..=tail.len().saturating_sub(EOCD_LEN)).rev() {
        if tail.len() < at + EOCD_LEN || tail[at..at + 4] != EOCD {
            continue;
        }
        let record = &tail[at..at + EOCD_LEN];
        let field16 = |i: usize| u16::from_le_bytes([record[i], record[i + 1]]);
        let field32 =
            |i: usize| u32::from_le_bytes([record[i], record[i + 1], record[i + 2], record[i + 3]]);
        if at + EOCD_LEN + usize::from(field16(20)) > tail.len() {
            continue;
        }
        let count = field16(10);
        if count == u16::MAX || field32(12) == u32::MAX || field32(16) == u32::MAX {
            return Err(DeckError::TooLarge);
        }
        found = Some(found.map_or(u64::from(count), |seen| seen.max(u64::from(count))));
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

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    fn eocd(count: u16, size: u32, offset: u32, comment: u16) -> Vec<u8> {
        let mut record = EOCD.to_vec();
        record.extend([0; 4]);
        record.extend(count.to_le_bytes());
        record.extend(count.to_le_bytes());
        record.extend(size.to_le_bytes());
        record.extend(offset.to_le_bytes());
        record.extend(comment.to_le_bytes());
        record
    }

    fn zip64_tail(declared: u64) -> Vec<u8> {
        let mut bytes = b"PK\x06\x06".to_vec();
        bytes.extend(44u64.to_le_bytes());
        bytes.extend([0; 20]);
        bytes.extend(declared.to_le_bytes());
        bytes.extend([0; 16]);
        bytes.extend(b"PK\x06\x07");
        bytes.extend([0; 4]);
        bytes.extend(0u64.to_le_bytes());
        bytes.extend(1u32.to_le_bytes());
        bytes
    }

    #[test]
    fn zip64_hints_are_refused_before_the_directory_is_parsed() {
        for (size, offset) in [(u32::MAX, 0), (0, u32::MAX)] {
            let mut tail = zip64_tail(10_001);
            tail.extend(eocd(5, size, offset, 0));
            assert_eq!(entries_in_tail(&tail), Err(DeckError::TooLarge));
        }
        let mut tail = zip64_tail(3);
        tail.extend(eocd(u16::MAX, 0, 0, 0));
        assert_eq!(entries_in_tail(&tail), Err(DeckError::TooLarge));

        let mut file = tempfile::NamedTempFile::new().unwrap();
        let mut tail = zip64_tail(10_001);
        tail.extend(eocd(5, u32::MAX, 0, 0));
        file.write_all(&tail).unwrap();
        assert!(matches!(
            Package::open(file.path()),
            Err(DeckError::TooLarge)
        ));
    }

    #[test]
    fn a_match_whose_comment_runs_past_the_end_is_not_a_record() {
        let mut tail = eocd(60_000, 0, 0, 1_000);
        tail.extend([0; 40]);
        tail.extend(eocd(3, 0, 0, 0));
        assert_eq!(entries_in_tail(&tail), Ok(3));

        let mut tail = eocd(9, 0, 0, 4);
        tail.extend(b"note");
        assert_eq!(entries_in_tail(&tail), Ok(9));
        assert_eq!(entries_in_tail(b"no record"), Err(DeckError::Unreadable));
    }
}
