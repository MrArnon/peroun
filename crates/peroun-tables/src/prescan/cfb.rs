//! The compound file around a legacy workbook: its geometry, sector chains and directory.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

use crate::PrescanLimits;
use crate::model::{SHEET_TOO_LARGE, TableError};

const SIGNATURE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const HEADER_DIFAT: usize = 109;
const MINI_SIZE: u64 = 64;
const END: u32 = 0xFFFF_FFFE;
const NONE: u32 = 0xFFFF_FFFF;
const ENTRY: u64 = 128;
const STREAM: u8 = 2;
const NAMES: [&str; 2] = ["Workbook", "Book"];

fn unreadable() -> TableError {
    TableError::Unreadable
}

fn too_large() -> TableError {
    TableError::TooLarge(SHEET_TOO_LARGE)
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn read_at(file: &mut File, at: u64, buf: &mut [u8]) -> Result<(), TableError> {
    file.seek(SeekFrom::Start(at)).map_err(|_| unreadable())?;
    file.read_exact(buf).map_err(|_| unreadable())
}

/// Which of `count` items a walk has passed, so a repeat is refused.
struct Seen(Vec<u64>);

impl Seen {
    fn new(count: u64) -> Self {
        Seen(vec![0; usize::try_from(count.div_ceil(64)).unwrap_or(0)])
    }

    fn first_time(&mut self, item: u32) -> bool {
        let (word, bit) = (item as usize / 64, item % 64);
        match self.0.get_mut(word) {
            Some(w) if *w & (1 << bit) == 0 => {
                *w |= 1 << bit;
                true
            }
            _ => false,
        }
    }
}

/// A stream's bytes as runs of the file, `(offset, length)` in order.
pub(super) struct Stream {
    runs: Vec<(u64, u64)>,
    len: u64,
}

impl Stream {
    pub(super) fn len(&self) -> u64 {
        self.len
    }

    pub(super) fn reader<'a>(&'a self, file: &'a mut File) -> impl Read + 'a {
        Runs {
            file,
            runs: &self.runs,
            at: 0,
            done: 0,
            placed: false,
        }
    }
}

fn push_run(runs: &mut Vec<(u64, u64)>, offset: u64, len: u64) {
    match runs.last_mut() {
        Some((start, run)) if *start + *run == offset => *run += len,
        _ => runs.push((offset, len)),
    }
}

struct Runs<'a> {
    file: &'a mut File,
    runs: &'a [(u64, u64)],
    at: usize,
    done: u64,
    placed: bool,
}

impl Read for Runs<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let Some(&(offset, len)) = self.runs.get(self.at) else {
            return Ok(0);
        };
        if !self.placed {
            self.file.seek(SeekFrom::Start(offset + self.done))?;
            self.placed = true;
        }
        let room = usize::try_from(len - self.done).unwrap_or(usize::MAX);
        let take = buf.len().min(room);
        let n = self.file.read(&mut buf[..take])?;
        if n == 0 && !buf.is_empty() {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.done += n as u64;
        if self.done == len {
            (self.at, self.done, self.placed) = (self.at + 1, 0, false);
        }
        Ok(n)
    }
}

struct Compound<'a> {
    file: &'a mut File,
    size: u64,
    sectors: u64,
    fat: Vec<u32>,
}

impl Compound<'_> {
    fn offset(&self, sector: u32) -> u64 {
        (u64::from(sector) + 1) * self.size
    }

    /// The chain from `start` in `table`, each link below `count` and none twice.
    fn walk(table: &[u32], count: u64, start: u32) -> Result<Vec<u32>, TableError> {
        let mut seen = Seen::new(count);
        let mut out = Vec::new();
        let mut at = start;
        while at != END {
            if u64::from(at) >= count || !seen.first_time(at) {
                return Err(unreadable());
            }
            out.push(at);
            at = *table.get(at as usize).ok_or_else(unreadable)?;
        }
        Ok(out)
    }

    fn chain(&self, start: u32) -> Result<Vec<u32>, TableError> {
        Self::walk(&self.fat, self.sectors, start)
    }

    fn sector_words(&mut self, sector: u32) -> Result<Vec<u32>, TableError> {
        let mut buf = vec![0; self.size as usize];
        read_at(self.file, self.offset(sector), &mut buf)?;
        Ok(buf
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .collect())
    }
}

/// The FAT's sectors: the header's first 109, then the DIFAT chain's.
fn fat_sectors(c: &mut Compound<'_>, header: &[u8], fats: usize) -> Result<Vec<u32>, TableError> {
    let mut ids: Vec<u32> = (0..HEADER_DIFAT.min(fats))
        .map(|i| u32_at(header, 76 + i * 4))
        .collect();
    let mut seen = Seen::new(c.sectors);
    let mut next = u32_at(header, 68);
    while ids.len() < fats {
        if u64::from(next) >= c.sectors || !seen.first_time(next) {
            return Err(unreadable());
        }
        let mut words = c.sector_words(next)?;
        next = words.pop().ok_or_else(unreadable)?;
        let wanted = fats - ids.len();
        ids.extend(words.into_iter().take(wanted));
    }
    Ok(ids)
}

struct Entry {
    kind: u8,
    left: u32,
    right: u32,
    child: u32,
    start: u32,
    size: u64,
    name: String,
}

/// Version 3 files (512-byte sectors) keep only the low 32 bits of the size.
fn declared_size(raw: &[u8; ENTRY as usize], sector_size: u64) -> u64 {
    let low = u64::from(u32_at(raw, 120));
    if sector_size == 512 {
        low
    } else {
        low | u64::from(u32_at(raw, 124)) << 32
    }
}

fn entry(c: &mut Compound<'_>, dir: &[u32], id: u32) -> Result<Entry, TableError> {
    let per = c.size / ENTRY;
    let sector = *dir
        .get(usize::try_from(u64::from(id) / per).map_err(|_| unreadable())?)
        .ok_or_else(unreadable)?;
    let mut raw = [0u8; ENTRY as usize];
    let at = c.offset(sector) + u64::from(id) % per * ENTRY;
    read_at(c.file, at, &mut raw)?;
    let name_len = usize::from(u16_at(&raw, 64));
    if name_len > 64 || name_len % 2 == 1 {
        return Err(unreadable());
    }
    let units: Vec<u16> = (0..(name_len / 2).saturating_sub(1))
        .map(|i| u16_at(&raw, i * 2))
        .collect();
    Ok(Entry {
        kind: raw[66],
        left: u32_at(&raw, 68),
        right: u32_at(&raw, 72),
        child: u32_at(&raw, 76),
        start: u32_at(&raw, 116),
        size: declared_size(&raw, c.size),
        name: String::from_utf16_lossy(&units),
    })
}

/// Every entry under the root, each once; answers the root and its first stream named
/// `Workbook`, else `Book`.
fn find_workbook(c: &mut Compound<'_>, dir: &[u32]) -> Result<(Entry, Option<Entry>), TableError> {
    let root = entry(c, dir, 0)?;
    let count = dir.len() as u64 * (c.size / ENTRY);
    let mut seen = Seen::new(count);
    seen.first_time(0);
    let mut found: [Option<Entry>; 2] = [None, None];
    let mut stack = vec![(root.child, true)];
    while let Some((id, top)) = stack.pop() {
        if id == NONE {
            continue;
        }
        if u64::from(id) >= count || !seen.first_time(id) {
            return Err(unreadable());
        }
        let e = entry(c, dir, id)?;
        stack.extend([(e.left, top), (e.right, top), (e.child, false)]);
        let named = NAMES.iter().position(|n| n.eq_ignore_ascii_case(&e.name));
        if let Some(at) = named.filter(|_| top && e.kind == STREAM) {
            found[at].get_or_insert(e);
        }
    }
    let [workbook, book] = found;
    Ok((root, workbook.or(book)))
}

/// The workbook stream, once the header's geometry, the sector counts, every chain used and
/// the directory hold.
pub(super) fn workbook(file: &mut File, limits: &PrescanLimits) -> Result<Stream, TableError> {
    let mut header = [0u8; 512];
    read_at(file, 0, &mut header)?;
    let shift = u16_at(&header, 30);
    if header[..8] != SIGNATURE || !matches!(shift, 9 | 12) || u16_at(&header, 32) != 6 {
        return Err(unreadable());
    }
    let size = 1u64 << shift;
    let len = file.metadata().map_err(|_| unreadable())?.len();
    let sectors = len.checked_sub(size).ok_or_else(unreadable)?.div_ceil(size);
    let fats = u64::from(u32_at(&header, 44));
    if sectors > limits.cfb_sectors || fats.saturating_mul(size / 4) > limits.cfb_sectors {
        return Err(too_large());
    }
    let mut c = Compound {
        file,
        size,
        sectors,
        fat: Vec::new(),
    };
    for sector in fat_sectors(&mut c, &header, fats as usize)? {
        if u64::from(sector) >= sectors {
            return Err(unreadable());
        }
        let words = c.sector_words(sector)?;
        c.fat.extend(words);
    }
    let dir = c.chain(u32_at(&header, 48))?;
    let (root, found) = find_workbook(&mut c, &dir)?;
    let stream = found.ok_or(TableError::Unsupported)?;
    if stream.size > limits.cfb_stream {
        return Err(too_large());
    }
    let mut runs = Vec::new();
    if stream.size < u64::from(u32_at(&header, 56)) {
        mini_runs(&mut c, &header, &root, &stream, &mut runs)?;
    } else {
        let chain = c.chain(stream.start)?;
        let mut left = stream.size;
        for sector in chain {
            let take = left.min(size);
            if take > 0 {
                push_run(&mut runs, c.offset(sector), take);
            }
            left -= take;
        }
        if left > 0 {
            return Err(unreadable());
        }
    }
    Ok(Stream {
        runs,
        len: stream.size,
    })
}

/// A small stream's runs: its 64-byte sectors, linked by the mini FAT, inside the root's stream.
fn mini_runs(
    c: &mut Compound<'_>,
    header: &[u8],
    root: &Entry,
    stream: &Entry,
    runs: &mut Vec<(u64, u64)>,
) -> Result<(), TableError> {
    let container = c.chain(root.start)?;
    let held = (container.len() as u64 * c.size).min(root.size);
    let minifat = c.chain(u32_at(header, 60))?;
    let per = c.size / 4;
    let mut seen = Seen::new(held.div_ceil(MINI_SIZE));
    let (mut at, mut left) = (stream.start, stream.size);
    while left > 0 {
        let byte = u64::from(at) * MINI_SIZE;
        let take = left.min(MINI_SIZE);
        if at == END || byte + take > held || !seen.first_time(at) {
            return Err(unreadable());
        }
        let sector = container[(byte / c.size) as usize];
        push_run(runs, c.offset(sector) + byte % c.size, take);
        left -= take;
        let link = *minifat
            .get((u64::from(at) / per) as usize)
            .ok_or_else(unreadable)?;
        let mut word = [0u8; 4];
        read_at(c.file, c.offset(link) + u64::from(at) % per * 4, &mut word)?;
        at = u32::from_le_bytes(word);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_3_sizes_ignore_the_high_word() {
        let mut raw = [0u8; ENTRY as usize];
        raw[120..124].copy_from_slice(&4096u32.to_le_bytes());
        raw[124..128].copy_from_slice(&0xDEAD_BEEFu32.to_le_bytes());
        assert_eq!(declared_size(&raw, 512), 4096);
        assert_eq!(declared_size(&raw, 4096), 0xDEAD_BEEF_0000_1000);
    }
}
