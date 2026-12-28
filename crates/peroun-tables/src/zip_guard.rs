use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};

use zip::{ZipArchive, ZipReadOptions};

use crate::grant::Grant;
use crate::model::{FILE_TOO_LARGE, TableError};
use crate::{ZIP_MAX_ENTRIES, ZIP_MAX_RATIO, ZIP_MAX_UNPACKED, ZIP_RATIO_FLOOR};

const EOCD: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
const EOCD_LEN: usize = 22;
const ZIP64_LOCATOR: u32 = 0x0706_4b50;
const ZIP64_EOCD: u32 = 0x0606_4b50;

const TOO_LARGE: TableError = TableError::TooLarge(FILE_TOO_LARGE);

fn u16_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from(u16::from_le_bytes(
        bytes.get(at..at + 2)?.try_into().ok()?,
    )))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from(u32::from_le_bytes(
        bytes.get(at..at + 4)?.try_into().ok()?,
    )))
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}

fn read_at(file: &mut File, at: u64, len: usize) -> Option<Vec<u8>> {
    let mut bytes = vec![0; len];
    file.seek(SeekFrom::Start(at)).ok()?;
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

/// The entry count the end of central directory record declares, read before the directory.
fn declared_entries(file: &mut File) -> Option<u64> {
    let len = file.metadata().ok()?.len();
    let tail_len = len.min((EOCD_LEN + u16::MAX as usize) as u64);
    let tail_start = len - tail_len;
    let tail = read_at(file, tail_start, usize::try_from(tail_len).ok()?)?;
    let at = (0..=tail.len().checked_sub(EOCD_LEN)?)
        .rev()
        .find(|&at| tail[at..at + 4] == EOCD)?;
    let entries = u16_at(&tail, at + 10)?;
    if entries != u64::from(u16::MAX) {
        return Some(entries);
    }
    let locator = at.checked_sub(20)?;
    if u32_at(&tail, locator)? != u64::from(ZIP64_LOCATOR) {
        return Some(entries);
    }
    let record = read_at(file, u64_at(&tail, locator + 8)?, 56)?;
    if u32_at(&record, 0)? != u64::from(ZIP64_EOCD) {
        return None;
    }
    u64_at(&record, 32)
}

/// Refuses an archive by its directory, then streams every part through a counting reader
/// that stops at the part's declared size + 1 and at the running total. Answers the archive.
pub(crate) fn check(grant: &Grant) -> Result<ZipArchive<BufReader<File>>, TableError> {
    check_file(grant.open()?)
}

/// `check` on a handle already opened.
pub(crate) fn check_file(mut file: File) -> Result<ZipArchive<BufReader<File>>, TableError> {
    let entries = declared_entries(&mut file).ok_or(TableError::Unreadable)?;
    if entries > ZIP_MAX_ENTRIES as u64 {
        return Err(TOO_LARGE);
    }
    file.seek(SeekFrom::Start(0))
        .map_err(|_| TableError::Unreadable)?;
    let mut archive = ZipArchive::new(BufReader::new(file)).map_err(|_| TableError::Unreadable)?;
    if archive.len() > ZIP_MAX_ENTRIES {
        return Err(TOO_LARGE);
    }
    let mut sizes = Vec::with_capacity(archive.len());
    let mut total: u64 = 0;
    for index in 0..archive.len() {
        let entry = archive
            .by_index_data(index)
            .map_err(|_| TableError::Unreadable)?;
        let (size, packed) = (entry.size(), entry.compressed_size());
        total = total.saturating_add(size);
        let dense = size > ZIP_RATIO_FLOOR && size > packed.max(1).saturating_mul(ZIP_MAX_RATIO);
        if total > ZIP_MAX_UNPACKED || dense {
            return Err(TOO_LARGE);
        }
        sizes.push((entry.is_dir(), size));
    }

    let mut buffer = vec![0u8; 64 * 1024];
    let mut read_total: u64 = 0;
    for (index, (is_dir, size)) in sizes.into_iter().enumerate() {
        if is_dir {
            continue;
        }
        let options = ZipReadOptions::new().ignore_crc32(true);
        let mut part = archive
            .by_index_with_options(index, options)
            .map_err(|_| TableError::Unreadable)?;
        let mut read: u64 = 0;
        loop {
            // Never ask past the declared size, so only a part that inflates beyond it can fail
            // once that size is reached.
            let room = usize::try_from(size - read.min(size))
                .unwrap_or(usize::MAX)
                .clamp(1, buffer.len());
            let n = match part.read(&mut buffer[..room]) {
                Ok(n) => n,
                Err(_) if read >= size => return Err(TOO_LARGE),
                Err(_) => return Err(TableError::Unreadable),
            };
            if n == 0 {
                break;
            }
            read += n as u64;
            read_total += n as u64;
            if read > size || read_total > ZIP_MAX_UNPACKED {
                return Err(TOO_LARGE);
            }
        }
    }
    Ok(archive)
}
