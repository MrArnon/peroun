//! Checks on the Thrift structures of a Parquet file before the reader decodes them: the reader
//! reserves memory for every declared length, so each length is held to the bytes that follow.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Read, Seek, SeekFrom};

use crate::model::TableError;

pub(crate) const FOOTER_MAX_BYTES: u64 = 16 * 1024 * 1024;
pub(crate) const PAGE_MAX_BYTES: i64 = 256 * 1024 * 1024;
const LIST_MAX: u64 = 1 << 20;
const DICTIONARY_MAX_VALUES: i64 = 1 << 22;
const DEPTH_MAX: u8 = 32;
const HEADER_FIRST_READ: u64 = 1024;
const HEADER_MAX_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
enum Bad {
    /// The window ended inside the structure; a larger one may hold it.
    Short,
    Hostile,
}

type Ints<'b> = dyn FnMut(Option<i16>, i16, i64) + 'b;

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

    /// One value of `kind`. A field's integer goes to `ints` with its field id and, inside a
    /// top-level struct field, that field's id.
    fn element(
        &mut self,
        kind: u8,
        depth: u8,
        field: Option<(Option<i16>, i16)>,
        ints: &mut Ints<'_>,
    ) -> Result<(), Bad> {
        match kind {
            1 | 2 if field.is_some() => Ok(()),
            1..=3 => self.skip(1),
            4..=6 => {
                let value = zigzag(self.varint()?);
                if let Some((parent, id)) = field {
                    ints(parent, id, value);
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
            12 => match field {
                Some((None, id)) => self.struct_fields(depth + 1, Some(id), ints),
                _ => self.struct_fields(depth + 1, None, &mut |_, _, _| {}),
            },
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
            self.element(kind, depth, None, &mut |_, _, _| {})?;
        }
        Ok(())
    }

    fn fields(&mut self, depth: u8, ints: &mut Ints<'_>) -> Result<(), Bad> {
        self.struct_fields(depth, None, ints)
    }

    fn struct_fields(
        &mut self,
        depth: u8,
        parent: Option<i16>,
        ints: &mut Ints<'_>,
    ) -> Result<(), Bad> {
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
            self.element(header & 0x0f, depth, Some((parent, id)), ints)?;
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
/// than it holds; answers a fingerprint of the footer.
pub(crate) fn check_footer<F: Read + Seek>(file: &mut F, len: u64) -> Result<u64, TableError> {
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
        .fields(0, &mut |_, _, _| {})
        .map_err(unreadable)?;
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    Ok(hasher.finish())
}

/// The fields of a page header the reader sizes buffers from.
#[derive(Default)]
struct PageHeader {
    len: u64,
    uncompressed: Option<i64>,
    compressed: Option<i64>,
    dictionary_values: Option<i64>,
    values: Option<i64>,
    nulls: Option<i64>,
    rows: Option<i64>,
    levels: [Option<i64>; 2],
}

impl PageHeader {
    fn take(&mut self, parent: Option<i16>, id: i16, value: i64) {
        let slot = match (parent, id) {
            (None, 2) => &mut self.uncompressed,
            (None, 3) => &mut self.compressed,
            (Some(5) | Some(8), 1) => &mut self.values,
            (Some(7), 1) => &mut self.dictionary_values,
            (Some(8), 2) => &mut self.nulls,
            (Some(8), 3) => &mut self.rows,
            (Some(8), 5) => &mut self.levels[0],
            (Some(8), 6) => &mut self.levels[1],
            _ => return,
        };
        *slot = Some(value);
    }

    /// The page's compressed size, when every bound holds. A dictionary is
    /// filled to its declared count before it is decoded, so the count is held to what the page
    /// could encode (one bit a value at the least) and to `DICTIONARY_MAX_VALUES`. A data page's
    /// count only has to be sane: runs of nulls or repeats encode any count in a few bytes, and
    /// the reader decodes them in batches.
    fn compressed_size(&self) -> Option<i64> {
        let fits = |n: i64| (0..=PAGE_MAX_BYTES).contains(&n);
        let (uncompressed, compressed) = (self.uncompressed?, self.compressed?);
        if !fits(uncompressed) || !fits(compressed) {
            return None;
        }
        if let Some(n) = self.dictionary_values {
            let most = uncompressed.saturating_mul(8).min(DICTIONARY_MAX_VALUES);
            if !(0..=most).contains(&n) {
                return None;
            }
        }
        let values = self.values.unwrap_or(0);
        let within = |n: Option<i64>| n.is_none_or(|n| (0..=values).contains(&n));
        if values < 0 || !within(self.nulls) || !within(self.rows) {
            return None;
        }
        let [definition, repetition] = self.levels.map(|n| n.unwrap_or(0));
        if definition < 0
            || repetition < 0
            || definition + repetition > compressed.min(uncompressed)
        {
            return None;
        }
        Some(compressed)
    }
}

fn page_header<F: Read + Seek>(file: &mut F, at: u64, room: u64) -> Result<PageHeader, TableError> {
    let mut window = room.min(HEADER_FIRST_READ);
    loop {
        let bytes = read_at(file, at, window)?;
        let mut header = PageHeader::default();
        let mut walk = Walk::new(&bytes, room.min(HEADER_MAX_BYTES));
        match walk.fields(0, &mut |parent, id, value| header.take(parent, id, value)) {
            Ok(()) => {
                header.len = walk.at as u64;
                return Ok(header);
            }
            Err(Bad::Short) => window = (window * 8).min(room).min(HEADER_MAX_BYTES),
            Err(Bad::Hostile) => return Err(TableError::Unreadable),
        }
    }
}

/// Walks the page headers of the column chunk at `start`, `size` bytes long, refusing a page
/// larger than `PAGE_MAX_BYTES` or than the chunk, or declaring more values than it can hold.
pub(crate) fn check_pages<F: Read + Seek>(
    file: &mut F,
    start: u64,
    size: u64,
) -> Result<(), TableError> {
    let end = start.checked_add(size).ok_or(TableError::Unreadable)?;
    let mut at = start;
    while at < end {
        let header = page_header(file, at, end - at)?;
        let compressed = header.compressed_size().ok_or(TableError::Unreadable)?;
        at = at
            .checked_add(header.len)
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
        header_with(first, uncompressed, compressed, &[])
    }

    /// `header` with `more` fields after field 3.
    fn header_with(first: &[u8], uncompressed: i64, compressed: i64, more: &[u8]) -> Vec<u8> {
        let mut out = first.to_vec();
        out.push(0x15);
        varint(zz(uncompressed), &mut out);
        out.push(0x15);
        varint(zz(compressed), &mut out);
        out.extend_from_slice(more);
        out.push(0x00);
        out
    }

    /// A struct field `delta` ids after the last one, holding i32 fields 1, 2, … set to `ints`.
    fn nested(delta: u8, ints: &[i64]) -> Vec<u8> {
        let mut out = vec![(delta << 4) | 0x0c];
        for &value in ints {
            out.push(0x15);
            varint(zz(value), &mut out);
        }
        out.push(0x00);
        out
    }

    const DICTIONARY: u8 = 4;
    const DATA_V1: u8 = 2;
    const DATA_V2: u8 = 5;

    fn check(uncompressed: i64, more: &[u8]) -> Result<(), TableError> {
        let mut bytes = header_with(PAGE_TYPE, uncompressed, 4, more);
        let size = bytes.len() as u64 + 4;
        bytes.extend([1, 2, 3, 4]);
        check_pages(&mut Cursor::new(bytes), 0, size)
    }

    #[test]
    fn a_dictionary_within_bounds_passes() {
        assert_eq!(check(16, &nested(DICTIONARY, &[2, 0])), Ok(()));
    }

    #[test]
    fn a_dictionary_larger_than_its_page_is_refused() {
        let huge = i64::from(i32::MAX);
        assert_eq!(
            check(10, &nested(DICTIONARY, &[huge, 0])),
            Err(TableError::Unreadable)
        );
        assert_eq!(
            check(10, &nested(DICTIONARY, &[81, 0])),
            Err(TableError::Unreadable)
        );
        assert_eq!(check(10, &nested(DICTIONARY, &[80, 0])), Ok(()));
    }

    #[test]
    fn a_dictionary_over_the_cap_is_refused() {
        let page = PAGE_MAX_BYTES;
        let over = DICTIONARY_MAX_VALUES + 1;
        assert_eq!(
            check(page, &nested(DICTIONARY, &[over, 0])),
            Err(TableError::Unreadable)
        );
        assert_eq!(
            check(page, &nested(DICTIONARY, &[DICTIONARY_MAX_VALUES, 0])),
            Ok(())
        );
    }

    #[test]
    fn data_page_counts_are_checked() {
        assert_eq!(check(10, &nested(DATA_V1, &[1 << 20])), Ok(()));
        assert_eq!(
            check(10, &nested(DATA_V1, &[-1])),
            Err(TableError::Unreadable)
        );
        assert_eq!(check(10, &nested(DATA_V2, &[8, 2, 8, 0, 2, 1])), Ok(()));
        for bad in [[8, 9, 8, 0, 2, 1], [8, 2, 9, 0, 2, 1], [8, 2, 8, 0, 4, 1]] {
            assert_eq!(
                check(10, &nested(DATA_V2, &bad)),
                Err(TableError::Unreadable)
            );
        }
    }

    #[test]
    fn deeper_structs_are_not_read_as_page_fields() {
        let mut statistics = vec![(DATA_V1 << 4) | 0x0c, 0x15];
        varint(zz(1), &mut statistics);
        statistics.extend(nested(4, &[-1]));
        statistics.push(0x00);
        assert_eq!(check(10, &statistics), Ok(()));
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
            Walk::new(&bytes, len).fields(0, &mut |_, _, _| {}),
            Err(Bad::Hostile)
        );
    }
}
