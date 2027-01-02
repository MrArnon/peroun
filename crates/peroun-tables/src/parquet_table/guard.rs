//! Checks on the Thrift structures of a Parquet file before the reader decodes them: the reader
//! reserves memory for every declared length, so each length is held to the bytes that follow.
//! The reader decodes a known field by its schema type, whatever type the bytes declare, so the
//! walk follows the same schema and refuses a known field whose declared type differs.

use std::io::{Read, Seek, SeekFrom};

use parquet::basic::Compression;

use super::inflate;
use crate::model::TableError;

pub(crate) const FOOTER_MAX_BYTES: u64 = 16 * 1024 * 1024;
pub(crate) const PAGE_MAX_BYTES: i64 = 256 * 1024 * 1024;
const LIST_MAX: u64 = 1 << 20;
const DICTIONARY_MAX_VALUES: i64 = 1 << 22;
/// The decoded size a column chunk's dictionary may reach.
const DICTIONARY_MAX_BYTES: u64 = PAGE_MAX_BYTES as u64;
const DEPTH_MAX: u8 = 32;
const HEADER_FIRST_READ: u64 = 1024;
const HEADER_MAX_BYTES: u64 = 16 * 1024 * 1024;

/// A field type as the reader decodes it.
#[derive(Clone, Copy)]
enum Ty {
    Bool,
    I8,
    I16,
    I32,
    /// An `i32` the reader sizes a vector from.
    Count,
    I64,
    Double,
    Binary,
    List(&'static Ty),
    Struct(&'static [(i16, Ty)]),
}

impl Ty {
    fn declared_as(self, kind: u8) -> bool {
        matches!(
            (self, kind),
            (Bool, 1 | 2)
                | (I8, 3)
                | (I16, 4)
                | (I32 | Count, 5)
                | (I64, 6)
                | (Double, 7)
                | (Binary, 8)
                | (Ty::List(_), 9)
                | (Ty::Struct(_), 12)
        )
    }
}

use Ty::{Binary, Bool, Count, Double, I8, I16, I32, I64};

const EMPTY: Ty = Ty::Struct(&[]);
const TIME_UNIT: Ty = Ty::Struct(&[(1, EMPTY), (2, EMPTY), (3, EMPTY)]);
const TIME: Ty = Ty::Struct(&[(1, Bool), (2, TIME_UNIT)]);
const LOGICAL_TYPE: Ty = Ty::Struct(&[
    (1, EMPTY),
    (2, EMPTY),
    (3, EMPTY),
    (4, EMPTY),
    (5, Ty::Struct(&[(1, I32), (2, I32)])),
    (6, EMPTY),
    (7, TIME),
    (8, TIME),
    (10, Ty::Struct(&[(1, I8), (2, Bool)])),
    (11, EMPTY),
    (12, EMPTY),
    (13, EMPTY),
    (14, EMPTY),
    (15, EMPTY),
    (16, Ty::Struct(&[(1, I8)])),
    (17, Ty::Struct(&[(1, Binary)])),
    (18, Ty::Struct(&[(1, Binary), (2, I32)])),
    (19, EMPTY),
]);
const SCHEMA_ELEMENT: Ty = Ty::Struct(&[
    (1, I32),
    (2, I32),
    (3, I32),
    (4, Binary),
    (5, Count),
    (6, I32),
    (7, I32),
    (8, I32),
    (9, I32),
    (10, LOGICAL_TYPE),
]);
const STATISTICS: Ty = Ty::Struct(&[
    (1, Binary),
    (2, Binary),
    (3, I64),
    (4, I64),
    (5, Binary),
    (6, Binary),
    (7, Bool),
    (8, Bool),
    (9, I64),
]);
const BOUNDING_BOX: Ty = Ty::Struct(&[
    (1, Double),
    (2, Double),
    (3, Double),
    (4, Double),
    (5, Double),
    (6, Double),
    (7, Double),
    (8, Double),
]);
const COLUMN_METADATA: Ty = Ty::Struct(&[
    (1, I32),
    (2, Ty::List(&I32)),
    (4, I32),
    (5, I64),
    (6, I64),
    (7, I64),
    (9, I64),
    (10, I64),
    (11, I64),
    (12, STATISTICS),
    (13, Ty::List(&Ty::Struct(&[(1, I32), (2, I32), (3, I32)]))),
    (14, I64),
    (15, I32),
    (
        16,
        Ty::Struct(&[(1, I64), (2, Ty::List(&I64)), (3, Ty::List(&I64))]),
    ),
    (17, Ty::Struct(&[(1, BOUNDING_BOX), (2, Ty::List(&I32))])),
]);
const COLUMN_CHUNK: Ty = Ty::Struct(&[
    (1, Binary),
    (2, I64),
    (3, COLUMN_METADATA),
    (4, I64),
    (5, I32),
    (6, I64),
    (7, I32),
]);
const ROW_GROUP: Ty = Ty::Struct(&[
    (1, Ty::List(&COLUMN_CHUNK)),
    (2, I64),
    (3, I64),
    (4, Ty::List(&Ty::Struct(&[(1, I32), (2, Bool), (3, Bool)]))),
    (5, I64),
    (7, I16),
]);
const COLUMN_ORDER: Ty = Ty::Struct(&[(1, EMPTY), (2, EMPTY), (3, EMPTY)]);
const FILE_METADATA: &[(i16, Ty)] = &[
    (1, I32),
    (2, Ty::List(&SCHEMA_ELEMENT)),
    (3, I64),
    (4, Ty::List(&ROW_GROUP)),
    (5, Ty::List(&Ty::Struct(&[(1, Binary), (2, Binary)]))),
    (6, Binary),
    (7, Ty::List(&COLUMN_ORDER)),
];

const PAGE_HEADER: &[(i16, Ty)] = &[
    (1, I32),
    (2, I32),
    (3, I32),
    (4, I32),
    (
        5,
        Ty::Struct(&[(1, I32), (2, I32), (3, I32), (4, I32), (5, STATISTICS)]),
    ),
    (6, EMPTY),
    (7, Ty::Struct(&[(1, I32), (2, I32), (3, Bool)])),
    (
        8,
        Ty::Struct(&[
            (1, I32),
            (2, I32),
            (3, I32),
            (4, I32),
            (5, I32),
            (6, I32),
            (7, Bool),
            (8, STATISTICS),
        ]),
    ),
];

#[derive(Debug, PartialEq, Eq)]
enum Bad {
    /// The window ended inside the structure; a larger one may hold it.
    Short,
    Hostile,
}

/// A field's integer, or a bool as 0 or 1, with its id and the id of the top-level struct field
/// holding it; a top-level struct field itself reports 0 as it begins. The structs of a top-level
/// list report as top-level struct fields, one after another.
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
            if shift == 63 && byte > 1 {
                return Err(Bad::Hostile);
            }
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

    fn binary(&mut self) -> Result<(), Bad> {
        let len = self.varint()?;
        let len = self.size(len)?;
        self.skip(len)
    }

    /// A list header: the declared element type and count.
    fn list_header(&mut self, depth: u8) -> Result<(u8, usize), Bad> {
        if depth > DEPTH_MAX {
            return Err(Bad::Hostile);
        }
        let header = self.byte()?;
        if header == 0 {
            return Ok((0, 0));
        }
        let count = match header >> 4 {
            15 => self.varint()?,
            count => u64::from(count),
        };
        if count > LIST_MAX {
            return Err(Bad::Hostile);
        }
        Ok((header & 0x0f, self.size(count)?))
    }

    /// A field the reader does not decode, skipped as the reader skips it: by its declared type,
    /// where a bool field takes no bytes and a bool list element one. Map, set and uuid fields
    /// are refused, though the reader would skip them.
    fn unknown(&mut self, kind: u8, depth: u8) -> Result<(), Bad> {
        match kind {
            1 | 2 => Ok(()),
            3 => self.skip(1),
            4..=6 => self.varint().map(drop),
            7 => self.skip(8),
            8 => self.binary(),
            9 => {
                let (element, count) = self.list_header(depth + 1)?;
                if matches!(element, 1 | 2) {
                    return self.skip(count);
                }
                for _ in 0..count {
                    self.unknown(element, depth + 1)?;
                }
                Ok(())
            }
            12 => self.fields(&[], depth + 1, None, &mut |_, _, _| {}),
            _ => Err(Bad::Hostile),
        }
    }

    /// A field or list element the reader decodes as `ty`. A field's integer goes to `ints` with
    /// its field id and, inside a top-level struct field, that field's id.
    fn known(
        &mut self,
        ty: Ty,
        kind: u8,
        depth: u8,
        field: Option<(Option<i16>, i16)>,
        ints: &mut Ints<'_>,
    ) -> Result<(), Bad> {
        if !ty.declared_as(kind) {
            return Err(Bad::Hostile);
        }
        match ty {
            Bool => match field {
                Some((parent, id)) => {
                    ints(parent, id, i64::from(kind == 1));
                    Ok(())
                }
                None => self.skip(1),
            },
            I8 => self.skip(1),
            Double => self.skip(8),
            Binary => self.binary(),
            I16 | I32 | Count | I64 => {
                let value = zigzag(self.varint()?);
                let fits = match ty {
                    I16 => i16::try_from(value).is_ok(),
                    I32 => i32::try_from(value).is_ok(),
                    Count => u64::try_from(value).is_ok_and(|n| n <= LIST_MAX),
                    _ => true,
                };
                if !fits {
                    return Err(Bad::Hostile);
                }
                if let Some((parent, id)) = field {
                    ints(parent, id, value);
                }
                Ok(())
            }
            Ty::List(element) => {
                let (declared, count) = self.list_header(depth + 1)?;
                if count > 0 && !element.declared_as(declared) {
                    return Err(Bad::Hostile);
                }
                for _ in 0..count {
                    match (field, element) {
                        (Some((None, _)), Ty::Struct(_)) => {
                            self.known(*element, declared, depth + 1, field, ints)?;
                        }
                        _ => self.known(*element, declared, depth + 1, None, &mut |_, _, _| {})?,
                    }
                }
                Ok(())
            }
            Ty::Struct(known) => match field {
                Some((None, id)) => {
                    ints(None, id, 0);
                    self.fields(known, depth + 1, Some(id), ints)
                }
                _ => self.fields(known, depth + 1, None, &mut |_, _, _| {}),
            },
        }
    }

    /// The fields of one struct up to its stop byte, which is any byte whose type is 0.
    fn fields(
        &mut self,
        known: &'static [(i16, Ty)],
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
            let kind = header & 0x0f;
            if kind == 0 {
                return Ok(());
            }
            let id = match header >> 4 {
                0 => i16::try_from(zigzag(self.varint()?)).map_err(|_| Bad::Hostile)?,
                delta => last.checked_add(i16::from(delta)).ok_or(Bad::Hostile)?,
            };
            match known.iter().find(|&&(k, _)| k == id) {
                Some(&(_, ty)) => self.known(ty, kind, depth, Some((parent, id)), ints)?,
                None => self.unknown(kind, depth)?,
            }
            last = id;
        }
    }

    fn top(&mut self, known: &'static [(i16, Ty)], ints: &mut Ints<'_>) -> Result<(), Bad> {
        self.fields(known, 0, None, ints)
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

/// A footer that passed `check_footer`: its bytes, which the reader then decodes.
pub(crate) struct Footer {
    pub(crate) bytes: Vec<u8>,
}

/// Refuses a footer larger than `FOOTER_MAX_BYTES` or than the file, or one declaring more
/// than it holds.
pub(crate) fn check_footer<F: Read + Seek>(file: &mut F, len: u64) -> Result<Footer, TableError> {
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
    let mut nesting = Nesting::default();
    Walk::new(&bytes, footer)
        .top(FILE_METADATA, &mut |parent, id, value| {
            nesting.take(parent, id, value)
        })
        .map_err(unreadable)?;
    if !nesting.finish() {
        return Err(TableError::Unreadable);
    }
    Ok(Footer { bytes })
}

/// How deep the schema nests its groups: the reader converts it recursively, so a deep one
/// would overflow the stack. Elements of a repeated schema list continue the count, which can
/// only refuse more than the reader's first list alone.
#[derive(Default)]
struct Nesting {
    /// The children still to come of each open group, the root first.
    open: Vec<i64>,
    /// The children of the element being read, once one has begun.
    current: Option<i64>,
    deep: bool,
}

impl Nesting {
    fn take(&mut self, parent: Option<i16>, id: i16, value: i64) {
        match (parent, id) {
            (None, 2) => {
                self.close();
                self.current = Some(0);
            }
            (Some(2), 5) => self.current = Some(value),
            _ => {}
        }
    }

    fn close(&mut self) {
        let Some(children) = self.current.take() else {
            return;
        };
        if let Some(left) = self.open.last_mut() {
            *left -= 1;
        }
        if children > 0 {
            self.open.push(children);
            self.deep |= self.open.len() > usize::from(DEPTH_MAX);
        }
        while self.open.last().is_some_and(|&left| left <= 0) {
            self.open.pop();
        }
    }

    /// Whether the schema stays within `DEPTH_MAX` groups.
    fn finish(&mut self) -> bool {
        self.close();
        !self.deep
    }
}

const BIT_PACKED: i64 = 4;
const DELTA_BINARY_PACKED: i64 = 5;
const DELTA_LENGTH_BYTE_ARRAY: i64 = 6;
const DELTA_BYTE_ARRAY: i64 = 7;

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
    encoding: Option<i64>,
    /// Set when a v1 data page declares a level bit-packed: the reader slices those levels by
    /// the page's count without checking the page holds them.
    bit_packed_levels: bool,
    kind: Option<i64>,
    /// Set by a v2 data page header, whose levels are stored uncompressed before the body.
    v2: bool,
    is_compressed: Option<i64>,
}

impl PageHeader {
    /// Mirrors the reader, where a repeated field replaces the earlier one.
    fn take(&mut self, parent: Option<i16>, id: i16, value: i64) {
        let slot = match (parent, id) {
            (None, 7) => {
                self.dictionary_values = None;
                return;
            }
            (None, 8) => {
                self.v2 = true;
                self.levels = [None, None];
                self.is_compressed = None;
                return;
            }
            (Some(5), 3 | 4) => {
                self.bit_packed_levels |= value == BIT_PACKED;
                return;
            }
            (None, 1) => &mut self.kind,
            (Some(8), 7) => &mut self.is_compressed,
            (None, 2) => &mut self.uncompressed,
            (None, 3) => &mut self.compressed,
            (Some(5) | Some(8), 1) => &mut self.values,
            (Some(5), 2) | (Some(8), 4) => &mut self.encoding,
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
        let levels = definition.checked_add(repetition)?;
        if definition < 0 || repetition < 0 || levels > compressed.min(uncompressed) {
            return None;
        }
        Some(compressed)
    }

    fn decode(&self) -> bool {
        self.bit_packed_levels
            || matches!(
                self.encoding,
                Some(DELTA_BINARY_PACKED | DELTA_LENGTH_BYTE_ARRAY | DELTA_BYTE_ARRAY)
            )
    }
}

fn page_header<F: Read + Seek>(file: &mut F, at: u64, room: u64) -> Result<PageHeader, TableError> {
    let mut window = room.min(HEADER_FIRST_READ);
    loop {
        let bytes = read_at(file, at, window)?;
        let mut header = PageHeader::default();
        let mut walk = Walk::new(&bytes, room.min(HEADER_MAX_BYTES));
        match walk.top(PAGE_HEADER, &mut |parent, id, value| {
            header.take(parent, id, value)
        }) {
            Ok(()) => {
                header.len = walk.at as u64;
                return Ok(header);
            }
            Err(Bad::Short) => window = (window * 8).min(room).min(HEADER_MAX_BYTES),
            Err(Bad::Hostile) => return Err(TableError::Unreadable),
        }
    }
}

/// What the reader holds of one column chunk while it reads it.
#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct Pages {
    /// Whether a page's body declares what the header cannot bound: delta runs declare counts,
    /// and bit-packed v1 levels take a length from the page's count. `delta` checks those pages
    /// once they are decompressed.
    pub(crate) decode: bool,
    /// The values its data pages declare, levels included.
    pub(crate) values: u64,
    /// The largest uncompressed data page and dictionary page; the reader keeps one of each.
    pub(crate) largest: u64,
    pub(crate) dictionary: u64,
}

/// How a column's values lie in a plain dictionary page.
#[derive(Clone, Copy)]
pub(crate) enum Entry {
    /// Each value is this many bytes.
    Fixed(u64),
    /// Each value is its length in four bytes, then its bytes.
    Bytes,
}

/// Walks the page headers of the column chunk at `start`, `size` bytes long, refusing a page
/// larger than `PAGE_MAX_BYTES` or than the chunk, or declaring more values than it can hold,
/// and a dictionary whose values of `entry` decode past `DICTIONARY_MAX_BYTES`.
/// A page of `codec` whose output would pass its declared size is refused as too large.
pub(crate) fn check_pages<F: Read + Seek>(
    file: &mut F,
    start: u64,
    size: u64,
    codec: Compression,
    entry: Entry,
) -> Result<Pages, TableError> {
    const DICTIONARY_PAGE: i64 = 2;
    const INDEX_PAGE: i64 = 1;
    let end = start.checked_add(size).ok_or(TableError::Unreadable)?;
    let mut at = start;
    let mut pages = Pages::default();
    while at < end {
        let header = page_header(file, at, end - at)?;
        let compressed = header.compressed_size().ok_or(TableError::Unreadable)?;
        pages.decode |= header.decode();
        let uncompressed = header.uncompressed.unwrap_or(0) as u64;
        let body = at.checked_add(header.len).ok_or(TableError::Unreadable)?;
        at = body
            .checked_add(compressed as u64)
            .filter(|&at| at <= end)
            .ok_or(TableError::Unreadable)?;
        if inflate::unbounded(codec) {
            check_body(file, &header, body, codec)?;
        }
        match header.kind {
            Some(DICTIONARY_PAGE) => {
                let decoded = decoded_size(file, &header, body, codec, entry)?;
                pages.dictionary = pages.dictionary.max(uncompressed).max(decoded);
            }
            Some(INDEX_PAGE) => {}
            _ => {
                pages.largest = pages.largest.max(uncompressed);
                pages.values = pages
                    .values
                    .saturating_add(header.values.unwrap_or(0) as u64);
            }
        }
    }
    Ok(pages)
}

/// What a dictionary page's values take once decoded, refused past `DICTIONARY_MAX_BYTES`
/// before the reader decodes them. Byte arrays are summed from the lengths in the page where it
/// can be read as a stream; elsewhere the reader refuses a length past the page, whose size
/// then bounds them.
fn decoded_size<F: Read + Seek>(
    file: &mut F,
    header: &PageHeader,
    body: u64,
    codec: Compression,
    entry: Entry,
) -> Result<u64, TableError> {
    let values = u64::try_from(header.dictionary_values.unwrap_or(0)).unwrap_or(u64::MAX);
    let decoded = match entry {
        Entry::Fixed(width) => values.saturating_mul(width),
        Entry::Bytes => byte_array_size(file, header, body, codec, values)?,
    };
    if decoded > DICTIONARY_MAX_BYTES {
        return Err(TableError::Unreadable);
    }
    Ok(decoded)
}

fn byte_array_size<F: Read + Seek>(
    file: &mut F,
    header: &PageHeader,
    body: u64,
    codec: Compression,
    values: u64,
) -> Result<u64, TableError> {
    let bad = |_| TableError::Unreadable;
    let uncompressed = header.uncompressed.unwrap_or(0) as u64;
    file.seek(SeekFrom::Start(body)).map_err(bad)?;
    let raw = file.take(header.compressed.unwrap_or(0) as u64);
    let Some(page) = inflate::reader(codec, raw)? else {
        return Ok(uncompressed);
    };
    let mut page = std::io::BufReader::new(page.take(uncompressed));
    let mut total = 0_u64;
    for _ in 0..values {
        let mut length = [0; 4];
        page.read_exact(&mut length).map_err(bad)?;
        let length = u64::from(u32::from_le_bytes(length));
        total = total.saturating_add(length);
        if total > DICTIONARY_MAX_BYTES {
            break;
        }
        let skipped = std::io::copy(&mut (&mut page).take(length), &mut std::io::sink());
        if skipped.map_err(bad)? != length {
            return Err(TableError::Unreadable);
        }
    }
    Ok(total)
}

/// Decompresses one page body as the reader does: an index page is skipped unread, and a v2
/// page keeps its levels as they are and may be stored uncompressed.
fn check_body<F: Read + Seek>(
    file: &mut F,
    header: &PageHeader,
    body: u64,
    codec: Compression,
) -> Result<(), TableError> {
    const INDEX_PAGE: i64 = 1;
    if header.kind == Some(INDEX_PAGE) || (header.v2 && header.is_compressed == Some(0)) {
        return Ok(());
    }
    let offset = if header.v2 {
        let [definition, repetition] = header.levels.map(|n| n.unwrap_or(0));
        definition + repetition
    } else {
        0
    };
    let (uncompressed, compressed) = (
        header.uncompressed.unwrap_or(0),
        header.compressed.unwrap_or(0),
    );
    if offset > compressed || offset > uncompressed {
        return Err(TableError::Unreadable);
    }
    let declared = (uncompressed - offset) as u64;
    if declared == 0 {
        return Ok(());
    }
    file.seek(SeekFrom::Start(body + offset as u64))
        .map_err(|_| TableError::Unreadable)?;
    inflate::check(codec, file.take((compressed - offset) as u64), declared)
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
        check_pages(
            &mut Cursor::new(bytes),
            0,
            size,
            Compression::UNCOMPRESSED,
            Entry::Fixed(1),
        )
        .map(drop)
    }

    /// One dictionary page of `declared` values with `body`, stored as `codec` gives it.
    fn dictionary_page(
        entry: Entry,
        codec: Compression,
        declared: i64,
        body: &[u8],
    ) -> Result<Pages, TableError> {
        let stored = match codec {
            Compression::GZIP(_) => {
                use std::io::Write;
                let mut out = flate2::write::GzEncoder::new(Vec::new(), Default::default());
                out.write_all(body).unwrap();
                out.finish().unwrap()
            }
            _ => body.to_vec(),
        };
        let mut bytes = header_with(
            &[0x15, 0x04],
            body.len() as i64,
            stored.len() as i64,
            &nested(DICTIONARY, &[declared, 0]),
        );
        bytes.extend_from_slice(&stored);
        let size = bytes.len() as u64;
        check_pages(&mut Cursor::new(bytes), 0, size, codec, entry)
    }

    fn lengths(entries: &[(u32, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        for (length, bytes) in entries {
            out.extend(length.to_le_bytes());
            out.extend_from_slice(bytes);
        }
        out
    }

    #[test]
    fn a_fixed_dictionary_is_held_to_its_decoded_size() {
        let plain = Compression::UNCOMPRESSED;
        let wide = Entry::Fixed(64 << 20);
        assert_eq!(
            dictionary_page(wide, plain, 16, &[0; 64]),
            Err(TableError::Unreadable)
        );
        let pages = dictionary_page(Entry::Fixed(4), plain, 16, &[0; 64]).unwrap();
        assert_eq!(pages.dictionary, 64);
    }

    #[test]
    fn byte_array_lengths_are_read_from_the_page() {
        let gzip = Compression::GZIP(Default::default());
        for codec in [Compression::UNCOMPRESSED, gzip] {
            let body = lengths(&[(2, b"ab"), (1, b"c")]);
            let pages = dictionary_page(Entry::Bytes, codec, 2, &body).unwrap();
            assert_eq!(pages.dictionary, body.len() as u64);
            let body = lengths(&[(1 << 30, b"abc")]);
            assert_eq!(
                dictionary_page(Entry::Bytes, codec, 1, &body),
                Err(TableError::Unreadable)
            );
            let body = lengths(&[(2, b"ab")]);
            assert_eq!(
                dictionary_page(Entry::Bytes, codec, 2, &body),
                Err(TableError::Unreadable),
                "a count past the entries"
            );
        }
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
    fn bit_packed_v1_levels_mark_the_chunk_for_decoding() {
        let decode = |ints: &[i64]| {
            let mut bytes = header_with(PAGE_TYPE, 10, 4, &nested(DATA_V1, ints));
            let size = bytes.len() as u64 + 4;
            bytes.extend([1, 2, 3, 4]);
            check_pages(
                &mut Cursor::new(bytes),
                0,
                size,
                Compression::UNCOMPRESSED,
                Entry::Fixed(1),
            )
            .map(|pages| pages.decode)
        };
        assert_eq!(decode(&[3, 0, 3, 3]), Ok(false));
        assert_eq!(decode(&[3, 0, 4, 3]), Ok(true));
        assert_eq!(decode(&[3, 0, 3, 4]), Ok(true));
    }

    #[test]
    fn deeper_structs_are_not_read_as_page_fields() {
        // Field 5 (statistics) of the data page header, holding a null count of -1.
        let mut statistics = vec![(DATA_V1 << 4) | 0x0c, 0x15];
        varint(zz(1), &mut statistics);
        statistics.extend([0x4c, 0x36, 0x01, 0x00, 0x00]);
        assert_eq!(check(10, &statistics), Ok(()));
    }

    /// A binary as field 9, which the reader skips, after field 3.
    fn binary_field(len: u64, body: usize) -> Vec<u8> {
        let mut out = vec![0x68];
        varint(len, &mut out);
        out.extend(std::iter::repeat_n(b'x', body));
        out
    }

    #[test]
    fn a_page_within_bounds_passes() {
        let mut bytes = header(PAGE_TYPE, 10, 4);
        let size = bytes.len() as u64 + 4;
        bytes.extend([1, 2, 3, 4]);
        assert_eq!(
            check_pages(
                &mut Cursor::new(bytes),
                0,
                size,
                Compression::UNCOMPRESSED,
                Entry::Fixed(1)
            )
            .map(|pages| pages.decode),
            Ok(false)
        );
    }

    #[test]
    fn a_huge_uncompressed_page_is_refused() {
        let mut bytes = header(PAGE_TYPE, i64::from(i32::MAX), 4);
        let size = bytes.len() as u64 + 4;
        bytes.extend([1, 2, 3, 4]);
        assert_eq!(
            check_pages(
                &mut Cursor::new(bytes),
                0,
                size,
                Compression::UNCOMPRESSED,
                Entry::Fixed(1)
            ),
            Err(TableError::Unreadable)
        );
    }

    #[test]
    fn a_page_past_its_chunk_is_refused() {
        let bytes = header(PAGE_TYPE, 10, 1_000);
        let size = bytes.len() as u64;
        assert_eq!(
            check_pages(
                &mut Cursor::new(bytes),
                0,
                size,
                Compression::UNCOMPRESSED,
                Entry::Fixed(1)
            ),
            Err(TableError::Unreadable)
        );
    }

    #[test]
    fn a_binary_longer_than_the_chunk_is_refused() {
        let bytes = header_with(PAGE_TYPE, 10, 0, &binary_field(1 << 40, 0));
        let size = bytes.len() as u64;
        assert_eq!(
            check_pages(
                &mut Cursor::new(bytes),
                0,
                size,
                Compression::UNCOMPRESSED,
                Entry::Fixed(1)
            ),
            Err(TableError::Unreadable)
        );
    }

    #[test]
    fn a_long_header_grows_the_window() {
        let bytes = header_with(PAGE_TYPE, 10, 0, &binary_field(5_000, 5_000));
        let size = bytes.len() as u64;
        assert_eq!(
            check_pages(
                &mut Cursor::new(bytes),
                0,
                size,
                Compression::UNCOMPRESSED,
                Entry::Fixed(1)
            )
            .map(|pages| pages.decode),
            Ok(false)
        );
    }

    fn footer(bytes: &[u8]) -> Result<(), Bad> {
        Walk::new(bytes, bytes.len() as u64).top(FILE_METADATA, &mut |_, _, _| {})
    }

    #[test]
    fn a_known_field_declared_as_another_type_is_refused() {
        let schema_as_i32 = [0x15, 0x02, 0x15, 0xFC, 0xFF, 0xFF, 0xFF, 0xFF, 0x07, 0x00];
        assert_eq!(footer(&schema_as_i32), Err(Bad::Hostile));
        let schema_of_i32s = [0x15, 0x02, 0x19, 0x15, 0x02, 0x00];
        assert_eq!(footer(&schema_of_i32s), Err(Bad::Hostile));
        let schema_of_structs = [0x15, 0x02, 0x19, 0x1C, 0x48, 0x01, b'm', 0x00, 0x00];
        assert_eq!(footer(&schema_of_structs), Ok(()));
    }

    #[test]
    fn a_child_count_past_the_list_cap_is_refused() {
        let element = |children: u64| {
            let mut out = vec![0x15, 0x02, 0x19, 0x1C, 0x48, 0x01, b'm', 0x15];
            varint(zz(children as i64), &mut out);
            out.extend([0x00, 0x00]);
            out
        };
        assert_eq!(footer(&element(1)), Ok(()));
        assert_eq!(footer(&element(LIST_MAX + 1)), Err(Bad::Hostile));
        assert_eq!(footer(&element(i32::MAX as u64)), Err(Bad::Hostile));
    }

    #[test]
    fn a_dictionary_header_declared_as_a_bool_is_refused() {
        let mut more = vec![0x41, 0x1c];
        varint(zz(33_554_435), &mut more);
        more.extend([0x15, 0x00, 0x00]);
        assert_eq!(check(10, &more), Err(TableError::Unreadable));
    }

    #[test]
    fn an_i32_outside_its_range_is_refused() {
        assert_eq!(
            check(10, &nested(DATA_V1, &[(1 << 32) + 5])),
            Err(TableError::Unreadable)
        );
    }

    #[test]
    fn skipped_fields_are_read_as_the_reader_skips_them() {
        let bools = [0x19, 0x31, 0x00, 0x01, 0x01, 0x00, 0x01];
        let mut walk = Walk::new(&bools, 7);
        assert_eq!(walk.top(&[], &mut |_, _, _| {}), Ok(()));
        assert_eq!(walk.at, 6);
        let mut walk = Walk::new(&[0x10], 1);
        assert_eq!(walk.top(&[], &mut |_, _, _| {}), Ok(()));
        let set = [0x1a, 0x00, 0x00];
        assert_eq!(
            Walk::new(&set, 3).top(&[], &mut |_, _, _| {}),
            Err(Bad::Hostile)
        );
    }

    /// A schema element: a group of `children` or, with none, a leaf.
    fn element(children: i64, out: &mut Vec<u8>) {
        if children == 0 {
            out.extend([0x15, 0x04, 0x38, 0x01, b'v', 0x00]);
        } else {
            out.extend([0x48, 0x01, b'g', 0x15]);
            varint(zz(children), out);
            out.push(0x00);
        }
    }

    fn check_schema(elements: &[i64]) -> Result<(), TableError> {
        let mut out = vec![0x15, 0x02, 0x19, 0xFC];
        varint(elements.len() as u64, &mut out);
        for &children in elements {
            element(children, &mut out);
        }
        out.push(0x00);
        let mut bytes = b"PAR1".to_vec();
        bytes.extend(&out);
        bytes.extend((out.len() as u32).to_le_bytes());
        bytes.extend(b"PAR1");
        let len = bytes.len() as u64;
        check_footer(&mut Cursor::new(bytes), len).map(drop)
    }

    #[test]
    fn a_schema_nested_past_the_depth_cap_is_refused() {
        let chain = |groups: usize| [vec![1; groups], vec![0]].concat();
        assert_eq!(check_schema(&chain(usize::from(DEPTH_MAX))), Ok(()));
        assert_eq!(
            check_schema(&chain(usize::from(DEPTH_MAX) + 1)),
            Err(TableError::Unreadable)
        );
        assert_eq!(check_schema(&chain(500)), Err(TableError::Unreadable));
        let wide = [vec![40], vec![0; 40]].concat();
        assert_eq!(check_schema(&wide), Ok(()));
        let siblings = [vec![2], vec![1; 20], vec![0], vec![1; 20], vec![0]].concat();
        assert_eq!(check_schema(&siblings), Ok(()));
    }

    #[test]
    fn deep_nesting_is_refused() {
        let mut bytes = vec![0x1c; 40];
        bytes.extend(vec![0x00; 41]);
        let len = bytes.len() as u64;
        assert_eq!(
            Walk::new(&bytes, len).top(&[], &mut |_, _, _| {}),
            Err(Bad::Hostile)
        );
    }
}
