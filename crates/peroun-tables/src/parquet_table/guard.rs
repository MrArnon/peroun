//! Checks on the Thrift structures of a Parquet file before the reader decodes them: the reader
//! reserves memory for every declared length, so each length is held to the bytes that follow.

use std::io::{Read, Seek, SeekFrom};

use crate::model::TableError;

pub(crate) const FOOTER_MAX_BYTES: u64 = 16 * 1024 * 1024;
pub(crate) const PAGE_MAX_BYTES: i64 = 256 * 1024 * 1024;
const LIST_MAX: u64 = 1 << 20;
const DEPTH_MAX: u8 = 32;
const HEADER_FIRST_READ: u64 = 1024;
const HEADER_MAX_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
enum Bad {
    /// The window ended inside the structure; a larger one may hold it.
    Short,
    Hostile,
}

/// A walk over one compact-protocol struct in `bytes`, the first part of `room` bytes.
struct Walk<'a> {
    bytes: &'a [u8],
    room: u64,
    at: usize,
}

fn zigzag(value: u64) -> i64 {
    ((value >> 1) as i64) ^ -((value & 1) as i64)
}

impl<'a> Walk<'a> {
    fn new(bytes: &'a [u8], room: u64) -> Self {
        Self { bytes, room, at: 0 }
    }

    fn byte(&mut self) -> Result<u8, Bad> {
        let byte = *self.bytes.get(self.at).ok_or_else(|| self.end())?;
        self.at += 1;
        Ok(byte)
    }

    fn end(&self) -> Bad {
        if (self.bytes.len() as u64) < self.room {
            Bad::Short
        } else {
            Bad::Hostile
        }
    }

    fn varint(&mut self) -> Result<u64, Bad> {
        let mut value = 0_u64;
        for shift in (0..70).step_by(7) {
            let byte = self.byte()?;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(Bad::Hostile)
    }

    /// A declared length, refused when more than the bytes left could hold.
    fn size(&mut self, declared: u64) -> Result<usize, Bad> {
        let left = self.room.saturating_sub(self.at as u64);
        if declared > left {
            return Err(Bad::Hostile);
        }
        usize::try_from(declared).map_err(|_| Bad::Hostile)
    }

    fn skip(&mut self, n: usize) -> Result<(), Bad> {
        let end = self.at.checked_add(n).ok_or(Bad::Hostile)?;
        if end > self.bytes.len() {
            return Err(self.end());
        }
        self.at = end;
        Ok(())
    }

    fn value(&mut self, kind: u8, depth: u8, ints: &mut dyn FnMut(i16, i64)) -> Result<(), Bad> {
        self.element(kind, depth, None, ints)
    }

    /// One value of `kind`; a struct field's integer goes to `ints` with its field id.
    fn element(
        &mut self,
        kind: u8,
        depth: u8,
        field: Option<i16>,
        ints: &mut dyn FnMut(i16, i64),
    ) -> Result<(), Bad> {
        match kind {
            1 | 2 if field.is_some() => Ok(()),
            1..=3 => self.skip(1),
            4..=6 => {
                let value = zigzag(self.varint()?);
                if let Some(id) = field {
                    ints(id, value);
                }
                Ok(())
            }
            7 => self.skip(8),
            8 => {
                let len = self.varint()?;
                let len = self.size(len)?;
                self.skip(len)
            }
            9 | 10 => self.list(depth + 1),
            12 => self.fields(depth + 1, &mut |_, _| {}),
            _ => Err(Bad::Hostile),
        }
    }

    fn list(&mut self, depth: u8) -> Result<(), Bad> {
        if depth > DEPTH_MAX {
            return Err(Bad::Hostile);
        }
        let header = self.byte()?;
        if header == 0 {
            return Ok(());
        }
        let kind = header & 0x0f;
        let count = match header >> 4 {
            15 => self.varint()?,
            count => u64::from(count),
        };
        if count > LIST_MAX {
            return Err(Bad::Hostile);
        }
        for _ in 0..self.size(count)? {
            self.value(kind, depth, &mut |_, _| {})?;
        }
        Ok(())
    }

    fn fields(&mut self, depth: u8, ints: &mut dyn FnMut(i16, i64)) -> Result<(), Bad> {
        if depth > DEPTH_MAX {
            return Err(Bad::Hostile);
        }
        let mut last = 0_i16;
        loop {
            let header = self.byte()?;
            if header == 0 {
                return Ok(());
            }
            let id = match header >> 4 {
                0 => i16::try_from(zigzag(self.varint()?)).map_err(|_| Bad::Hostile)?,
                delta => last.checked_add(i16::from(delta)).ok_or(Bad::Hostile)?,
            };
            self.element(header & 0x0f, depth, Some(id), ints)?;
            last = id;
        }
    }
}

fn unreadable(_: Bad) -> TableError {
    TableError::Unreadable
}

fn read_at<F: Read + Seek>(file: &mut F, at: u64, len: u64) -> Result<Vec<u8>, TableError> {
    file.seek(SeekFrom::Start(at))
        .map_err(|_| TableError::Unreadable)?;
    let mut bytes = Vec::new();
    file.take(len)
        .read_to_end(&mut bytes)
        .map_err(|_| TableError::Unreadable)?;
    if bytes.len() as u64 != len {
        return Err(TableError::Unreadable);
    }
    Ok(bytes)
}

/// Refuses a footer larger than `FOOTER_MAX_BYTES` or than the file, or one declaring more
/// than it holds.
pub(crate) fn check_footer<F: Read + Seek>(file: &mut F, len: u64) -> Result<(), TableError> {
    let tail_at = len
        .checked_sub(8)
        .filter(|&at| at >= 4)
        .ok_or(TableError::Unreadable)?;
    let tail = read_at(file, tail_at, 8)?;
    if tail[4..] != *b"PAR1" {
        return Err(TableError::Unreadable);
    }
    let footer = u64::from(u32::from_le_bytes([tail[0], tail[1], tail[2], tail[3]]));
    if footer > FOOTER_MAX_BYTES || footer > tail_at - 4 {
        return Err(TableError::Unreadable);
    }
    let bytes = read_at(file, tail_at - footer, footer)?;
    Walk::new(&bytes, footer)
        .fields(0, &mut |_, _| {})
        .map_err(unreadable)
}

/// The length of the page header at `at` and its page sizes, uncompressed and compressed.
fn page_header<F: Read + Seek>(
    file: &mut F,
    at: u64,
    room: u64,
) -> Result<(u64, i64, i64), TableError> {
    let mut window = room.min(HEADER_FIRST_READ);
    loop {
        let bytes = read_at(file, at, window)?;
        let (mut uncompressed, mut compressed) = (None, None);
        let mut walk = Walk::new(&bytes, room.min(HEADER_MAX_BYTES));
        match walk.fields(0, &mut |id, value| match id {
            2 => uncompressed = Some(value),
            3 => compressed = Some(value),
            _ => {}
        }) {
            Ok(()) => {
                let (Some(uncompressed), Some(compressed)) = (uncompressed, compressed) else {
                    return Err(TableError::Unreadable);
                };
                return Ok((walk.at as u64, uncompressed, compressed));
            }
            Err(Bad::Short) => window = (window * 8).min(room).min(HEADER_MAX_BYTES),
            Err(Bad::Hostile) => return Err(TableError::Unreadable),
        }
    }
}

/// Walks the page headers of the column chunk at `start`, `size` bytes long, refusing a page
/// larger than `PAGE_MAX_BYTES` or than the chunk.
pub(crate) fn check_pages<F: Read + Seek>(
    file: &mut F,
    start: u64,
    size: u64,
) -> Result<(), TableError> {
    let end = start.checked_add(size).ok_or(TableError::Unreadable)?;
    let mut at = start;
    while at < end {
        let (header, uncompressed, compressed) = page_header(file, at, end - at)?;
        let fits = |n: i64| (0..=PAGE_MAX_BYTES).contains(&n);
        if !fits(uncompressed) || !fits(compressed) {
            return Err(TableError::Unreadable);
        }
        at = at
            .checked_add(header)
            .and_then(|at| at.checked_add(compressed as u64))
            .filter(|&at| at <= end)
            .ok_or(TableError::Unreadable)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn varint(mut value: u64, out: &mut Vec<u8>) {
        while value >= 0x80 {
            out.push((value as u8) | 0x80);
            value >>= 7;
        }
        out.push(value as u8);
    }

    const PAGE_TYPE: &[u8] = &[0x15, 0x00];

    fn zz(value: i64) -> u64 {
        ((value << 1) ^ (value >> 63)) as u64
    }

    /// A page header: `first` as field 1, then the two sizes as fields 2 and 3.
    fn header(first: &[u8], uncompressed: i64, compressed: i64) -> Vec<u8> {
        let mut out = first.to_vec();
        out.push(0x15);
        varint(zz(uncompressed), &mut out);
        out.push(0x15);
        varint(zz(compressed), &mut out);
        out.push(0x00);
        out
    }

    fn binary_field(len: u64, body: usize) -> Vec<u8> {
        let mut out = vec![0x18];
        varint(len, &mut out);
        out.extend(std::iter::repeat_n(b'x', body));
        out
    }

    #[test]
    fn a_page_within_bounds_passes() {
        let mut bytes = header(PAGE_TYPE, 10, 4);
        let size = bytes.len() as u64 + 4;
        bytes.extend([1, 2, 3, 4]);
        assert_eq!(check_pages(&mut Cursor::new(bytes), 0, size), Ok(()));
    }

    #[test]
    fn a_huge_uncompressed_page_is_refused() {
        let mut bytes = header(PAGE_TYPE, i64::from(i32::MAX), 4);
        let size = bytes.len() as u64 + 4;
        bytes.extend([1, 2, 3, 4]);
        assert_eq!(
            check_pages(&mut Cursor::new(bytes), 0, size),
            Err(TableError::Unreadable)
        );
    }

    #[test]
    fn a_page_past_its_chunk_is_refused() {
        let bytes = header(PAGE_TYPE, 10, 1_000);
        let size = bytes.len() as u64;
        assert_eq!(
            check_pages(&mut Cursor::new(bytes), 0, size),
            Err(TableError::Unreadable)
        );
    }

    #[test]
    fn a_binary_longer_than_the_chunk_is_refused() {
        let bytes = header(&binary_field(1 << 40, 0), 10, 0);
        let size = bytes.len() as u64;
        assert_eq!(
            check_pages(&mut Cursor::new(bytes), 0, size),
            Err(TableError::Unreadable)
        );
    }

    #[test]
    fn a_long_header_grows_the_window() {
        let bytes = header(&binary_field(5_000, 5_000), 10, 0);
        let size = bytes.len() as u64;
        assert_eq!(check_pages(&mut Cursor::new(bytes), 0, size), Ok(()));
    }

    #[test]
    fn deep_nesting_is_refused() {
        let mut bytes = vec![0x1c; 40];
        bytes.extend(vec![0x00; 41]);
        let len = bytes.len() as u64;
        assert_eq!(
            Walk::new(&bytes, len).fields(0, &mut |_, _| {}),
            Err(Bad::Hostile)
        );
    }
}
