#![cfg(feature = "parquet")]

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use peroun_tables::{Row, Table, TableError};

const MIB: usize = 1 << 20;
const UNCOMPRESSED: i64 = 0;
const SNAPPY: i64 = 1;
const GZIP: i64 = 2;
const LZ4: i64 = 5;
const ZSTD: i64 = 6;
const LZ4_RAW: i64 = 7;

const I32: u8 = 5;
const I64: u8 = 6;
const BINARY: u8 = 8;
const LIST: u8 = 9;
const SET: u8 = 10;
const MAP: u8 = 11;
const STRUCT: u8 = 12;
const UUID: u8 = 13;

const RLE_DICTIONARY: i64 = 8;

fn varint(mut value: u64, out: &mut Vec<u8>) {
    while value >= 0x80 {
        out.push((value as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

/// A compact-protocol integer field `delta` ids after the last one.
fn int(out: &mut Vec<u8>, delta: u8, kind: u8, value: i64) {
    out.push((delta << 4) | kind);
    varint(((value << 1) ^ (value >> 63)) as u64, out);
}

/// A field header in the long form: the type, then the id itself.
fn long_field(out: &mut Vec<u8>, id: i16, kind: u8) {
    out.push(kind);
    let id = i64::from(id);
    varint(((id << 1) ^ (id >> 63)) as u64, out);
}

/// An unknown field, id 200, of `kind` with `body` after its header.
fn unknown(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    long_field(&mut out, 200, kind);
    out.extend_from_slice(body);
    out
}

struct V2 {
    levels: (i64, i64),
    compressed: Option<bool>,
}

/// A data page header, v1 unless `v2` is set.
struct Page {
    declared: i64,
    values: i64,
    encoding: i64,
    v2: Option<V2>,
}

impl Page {
    fn header(&self, compressed: usize) -> Vec<u8> {
        let mut out = Vec::new();
        int(&mut out, 1, I32, if self.v2.is_some() { 3 } else { 0 });
        int(&mut out, 1, I32, self.declared);
        int(&mut out, 1, I32, compressed as i64);
        match &self.v2 {
            None => {
                out.push(0x2c);
                for value in [self.values, self.encoding, 3, 3] {
                    int(&mut out, 1, I32, value);
                }
            }
            Some(v2) => {
                out.push(0x5c);
                let (def, rep) = v2.levels;
                for value in [self.values, 0, self.values, self.encoding, def, rep] {
                    int(&mut out, 1, I32, value);
                }
                if let Some(flag) = v2.compressed {
                    out.push(if flag { 0x11 } else { 0x12 });
                }
            }
        }
        out.extend([0x00, 0x00]);
        out
    }
}

fn v1(declared: usize) -> Page {
    Page {
        declared: declared as i64,
        values: (declared / 8) as i64,
        encoding: 0,
        v2: None,
    }
}

fn dictionary_header(values: i64, size: usize) -> Vec<u8> {
    let mut out = Vec::new();
    int(&mut out, 1, I32, 2);
    int(&mut out, 1, I32, size as i64);
    int(&mut out, 1, I32, size as i64);
    out.push(0x4c);
    int(&mut out, 1, I32, values);
    int(&mut out, 1, I32, 0);
    out.extend([0x00, 0x00]);
    out
}

/// The footer of one required INT64 column `n` in one row group whose chunk starts at byte 4.
#[derive(Default)]
struct Footer<'a> {
    codec: i64,
    values: i64,
    chunk: i64,
    /// The data page's offset when a dictionary page starts the chunk.
    dictionary: Option<i64>,
    /// Fields between the version and the schema, which then takes the long form.
    before_schema: &'a [u8],
    statistics: Option<&'a [u8]>,
    /// The footer's last bytes in place of its stop.
    tail: Option<&'a [u8]>,
}

fn footer(f: &Footer<'_>) -> Vec<u8> {
    let mut meta = Vec::new();
    int(&mut meta, 1, I32, 1);
    if f.before_schema.is_empty() {
        meta.push(0x19);
    } else {
        meta.extend_from_slice(f.before_schema);
        long_field(&mut meta, 2, LIST);
    }
    meta.extend([0x2c, 0x48, 1, b't']);
    int(&mut meta, 1, I32, 1);
    meta.extend([0x00, 0x15, 0x04, 0x25, 0x00, 0x18, 1, b'n', 0x00]);
    int(&mut meta, 1, I64, f.values);
    meta.extend([0x19, 0x1c, 0x19, 0x1c]);
    int(&mut meta, 2, I64, 4);
    meta.extend([0x1c, 0x15, 0x04, 0x19]);
    if f.dictionary.is_some() {
        meta.extend([0x35, 0x00, 0x06, 0x10]);
    } else {
        meta.extend([0x25, 0x00, 0x06]);
    }
    meta.extend([0x19, 0x18, 1, b'n']);
    int(&mut meta, 1, I32, f.codec);
    int(&mut meta, 1, I64, f.values);
    int(&mut meta, 1, I64, f.chunk);
    int(&mut meta, 1, I64, f.chunk);
    int(&mut meta, 2, I64, f.dictionary.unwrap_or(4));
    let mut last = 9;
    if f.dictionary.is_some() {
        int(&mut meta, 2, I64, 4);
        last = 11;
    }
    if let Some(statistics) = f.statistics {
        meta.push(((12 - last) << 4) | STRUCT);
        meta.extend_from_slice(statistics);
        meta.push(0x00);
    }
    meta.extend([0x00, 0x00]);
    int(&mut meta, 1, I64, f.chunk);
    int(&mut meta, 1, I64, f.values);
    meta.push(0x00);
    match f.tail {
        None => meta.push(0x00),
        Some(tail) => meta.extend_from_slice(tail),
    }
    meta
}

fn assemble(chunk: &[u8], f: Footer<'_>) -> Vec<u8> {
    let meta = footer(&Footer {
        chunk: chunk.len() as i64,
        ..f
    });
    let mut bytes = b"PAR1".to_vec();
    bytes.extend_from_slice(chunk);
    bytes.extend_from_slice(&meta);
    bytes.extend((meta.len() as u32).to_le_bytes());
    bytes.extend(b"PAR1");
    bytes
}

/// A file of one page with `body`, its header from `page`.
fn paged(codec: i64, page: &Page, body: &[u8]) -> Vec<u8> {
    let mut chunk = page.header(body.len());
    chunk.extend_from_slice(body);
    assemble(
        &chunk,
        Footer {
            codec,
            values: page.values,
            ..Footer::default()
        },
    )
}

const NUMBERS: [i64; 2] = [7, 9];

fn numbers_page() -> Vec<u8> {
    let body: Vec<u8> = NUMBERS.iter().flat_map(|n| n.to_le_bytes()).collect();
    let page = Page {
        declared: body.len() as i64,
        values: NUMBERS.len() as i64,
        encoding: 0,
        v2: None,
    };
    let mut chunk = page.header(body.len());
    chunk.extend(body);
    chunk
}

/// The two numbers, plain and uncompressed, under a footer changed by `f`.
fn numbers(f: Footer<'_>) -> Vec<u8> {
    assemble(
        &numbers_page(),
        Footer {
            codec: UNCOMPRESSED,
            values: NUMBERS.len() as i64,
            ..f
        },
    )
}

/// A dictionary page declaring `declared` values over the two numbers, then one data page of
/// one value pointing at the first.
fn dictionary(declared: i64) -> Vec<u8> {
    let body: Vec<u8> = NUMBERS.iter().flat_map(|n| n.to_le_bytes()).collect();
    let mut chunk = dictionary_header(declared, body.len());
    chunk.extend(body);
    let data = chunk.len() as i64 + 4;
    let indices = [0x01, 0x02, 0x00];
    let page = Page {
        declared: indices.len() as i64,
        values: 1,
        encoding: RLE_DICTIONARY,
        v2: None,
    };
    chunk.extend(page.header(indices.len()));
    chunk.extend(indices);
    assemble(
        &chunk,
        Footer {
            codec: UNCOMPRESSED,
            values: 1,
            dictionary: Some(data),
            ..Footer::default()
        },
    )
}

fn zeros(total: usize, out: &mut impl Write) {
    let chunk = vec![0_u8; MIB];
    let mut left = total;
    while left > 0 {
        let n = left.min(MIB);
        out.write_all(&chunk[..n]).unwrap();
        left -= n;
    }
}

fn zstd_zeros(total: usize) -> Vec<u8> {
    let mut encoder = zstd::stream::write::Encoder::new(Vec::new(), 1).unwrap();
    zeros(total, &mut encoder);
    encoder.finish().unwrap()
}

/// Gzip members of at most 4 MiB of zeros each: the reader reads every member, and one member
/// compressed once is quick to repeat.
fn gzip_zeros(total: usize) -> Vec<u8> {
    let member = total.min(4 * MIB);
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    zeros(member, &mut encoder);
    let one = encoder.finish().unwrap();
    assert_eq!(total % member, 0);
    one.repeat(total / member)
}

/// A raw snappy stream of `total` zero bytes: one literal, then copies of 64 at offset 1.
fn snappy_zeros(total: usize) -> Vec<u8> {
    let mut out = Vec::new();
    varint(total as u64, &mut out);
    out.extend([0x00, 0x00]);
    let mut left = total - 1;
    while left > 0 {
        let n = left.min(64);
        out.extend([(((n - 1) as u8) << 2) | 2, 1, 0]);
        left -= n;
    }
    out
}

/// A raw LZ4 block of `total` zero bytes: one literal, one long match at offset 1, five literals.
fn lz4_block_zeros(total: usize) -> Vec<u8> {
    let mut out = vec![0x1f, 0x00, 0x01, 0x00];
    let mut extra = total - 1 - 5 - 4 - 15;
    while extra >= 255 {
        out.push(255);
        extra -= 255;
    }
    out.push(extra as u8);
    out.extend([0x50, 0, 0, 0, 0, 0]);
    out
}

type Body = fn(usize) -> Vec<u8>;

/// The Hadoop framing the LZ4 codec reads: sizes in big endian, then a raw block.
fn lz4_hadoop_zeros(total: usize) -> Vec<u8> {
    let block = lz4_block_zeros(total);
    let mut out = (total as u32).to_be_bytes().to_vec();
    out.extend((block.len() as u32).to_be_bytes());
    out.extend(block);
    out
}

/// An LZ4 frame of 64 KiB blocks; its content checksum is left wrong.
fn lz4_frame_zeros(total: usize) -> Vec<u8> {
    let block = lz4_block_zeros(64 * 1024);
    let mut out = vec![0x04, 0x22, 0x4d, 0x18, 0x64, 0x40, 0xa7];
    for _ in 0..total / (64 * 1024) {
        out.extend((block.len() as u32).to_le_bytes());
        out.extend_from_slice(&block);
    }
    out.extend([0; 8]);
    out
}

/// One required column of `kind` written with DELTA_BINARY_PACKED, holding 1, 2 and 3.
fn delta_numbers(kind: &str) -> Vec<u8> {
    use parquet::basic::{Compression, Encoding};
    use parquet::data_type::{Int32Type, Int64Type};
    use parquet::file::properties::WriterProperties;
    use parquet::file::writer::SerializedFileWriter;
    use parquet::schema::parser::parse_message_type;

    let schema = format!("message t {{ REQUIRED {kind} n; }}");
    let schema = Arc::new(parse_message_type(&schema).unwrap());
    let props = WriterProperties::builder()
        .set_compression(Compression::UNCOMPRESSED)
        .set_dictionary_enabled(false)
        .set_encoding(Encoding::DELTA_BINARY_PACKED)
        .build();
    let mut out = Vec::new();
    let mut writer = SerializedFileWriter::new(&mut out, schema, Arc::new(props)).unwrap();
    let mut group = writer.next_row_group().unwrap();
    let mut column = group.next_column().unwrap().unwrap();
    if kind == "INT32" {
        column
            .typed::<Int32Type>()
            .write_batch(&[1, 2, 3], None, None)
    } else {
        column
            .typed::<Int64Type>()
            .write_batch(&[1, 2, 3], None, None)
    }
    .unwrap();
    column.close().unwrap();
    group.close().unwrap();
    writer.close().unwrap();
    out
}

/// `bytes` with the delta run header (blocks of 128 or 256, four mini blocks, three values
/// from 1) declaring `count` values instead.
fn declare_count(mut bytes: Vec<u8>, count: u8) -> Vec<u8> {
    let at = (0..bytes.len() - 5)
        .find(|&at| {
            bytes[at] == 0x80
                && matches!(bytes[at + 1], 1 | 2)
                && bytes[at + 2..at + 5] == [4, 3, 2]
        })
        .expect("a delta run header");
    bytes[at + 3] = count;
    bytes
}

const EVERY_TYPE: &str = "message t {
  REQUIRED BOOLEAN b;
  REQUIRED INT32 i32;
  REQUIRED INT64 i64;
  REQUIRED INT96 i96;
  REQUIRED FLOAT f;
  REQUIRED DOUBLE d;
  REQUIRED BYTE_ARRAY raw;
  REQUIRED FIXED_LEN_BYTE_ARRAY (4) fixed;
  REQUIRED BYTE_ARRAY s (STRING);
  REQUIRED INT32 day (DATE);
  REQUIRED INT64 ms (TIMESTAMP(MILLIS,true));
  REQUIRED INT64 us (TIMESTAMP(MICROS,true));
  REQUIRED INT64 ns (TIMESTAMP(NANOS,true));
  REQUIRED INT32 tms (TIME(MILLIS,true));
  REQUIRED INT64 tus (TIME(MICROS,true));
  REQUIRED INT64 tns (TIME(NANOS,true));
  REQUIRED INT32 dec (DECIMAL(9,2));
  REQUIRED INT32 small (INTEGER(8,true));
  REQUIRED INT32 wide (INTEGER(16,false));
  REQUIRED BYTE_ARRAY doc (JSON);
  REQUIRED BYTE_ARRAY colour (ENUM);
  REQUIRED FIXED_LEN_BYTE_ARRAY (16) id (UUID);
}";

const NOON_MS: i64 = 1_704_112_496_000;
const TIME_MS: i64 = 45_296_000;

enum Values {
    Bool(Vec<bool>),
    I32(Vec<i32>),
    I64(Vec<i64>),
    I96(Vec<parquet::data_type::Int96>),
    F32(Vec<f32>),
    F64(Vec<f64>),
    Bytes(Vec<Vec<u8>>),
    Fixed(Vec<Vec<u8>>),
}

fn every_type_values() -> Vec<Values> {
    use Values::*;
    let text = |v: [&str; 3]| Bytes(v.iter().map(|s| s.as_bytes().to_vec()).collect());
    let days = 19_723;
    let i96 = (0..3)
        .map(|n| parquet::data_type::Int96::from(vec![n, 0, 2_460_311]))
        .collect();
    vec![
        Bool(vec![true, false, true]),
        I32(vec![42, -1, 0]),
        I64(vec![-7, 1 << 40, 0]),
        I96(i96),
        F32(vec![1.5, -0.5, 0.0]),
        F64(vec![0.25, -3.75, 0.0]),
        Bytes(vec![vec![0xde, 0xad], vec![0xbe, 0xef], vec![]]),
        Fixed(vec![vec![1, 2, 3, 4], vec![5, 6, 7, 8], vec![0; 4]]),
        text(["alpha", "beta", "gamma"]),
        I32(vec![days, 0, days + 31]),
        I64(vec![NOON_MS, 0, NOON_MS + 1]),
        I64(vec![NOON_MS * 1_000, 0, NOON_MS * 1_000 + 1]),
        I64(vec![NOON_MS * 1_000_000, 0, NOON_MS * 1_000_000 + 1]),
        I32(vec![TIME_MS as i32, 0, 1]),
        I64(vec![TIME_MS * 1_000, 0, 1]),
        I64(vec![TIME_MS * 1_000_000, 0, 1]),
        I32(vec![12_345, -100, 0]),
        I32(vec![-5, 127, 0]),
        I32(vec![65_000, 1, 0]),
        text([r#"{"a":1}"#, "[]", "null"]),
        text(["RED", "GREEN", "BLUE"]),
        Fixed(vec![vec![0x11; 16], vec![0x22; 16], vec![0; 16]]),
    ]
}

/// A file of every type, written by the reader's own writer with `codec`.
fn every_type(codec: parquet::basic::Compression) -> Vec<u8> {
    use parquet::data_type::{
        BoolType, ByteArray, ByteArrayType, DoubleType, FixedLenByteArray, FixedLenByteArrayType,
        FloatType, Int32Type, Int64Type, Int96Type,
    };
    use parquet::file::properties::WriterProperties;
    use parquet::file::writer::SerializedFileWriter;
    use parquet::schema::parser::parse_message_type;

    let schema = Arc::new(parse_message_type(EVERY_TYPE).unwrap());
    let props = Arc::new(WriterProperties::builder().set_compression(codec).build());
    let mut out = Vec::new();
    let mut writer = SerializedFileWriter::new(&mut out, schema, props).unwrap();
    let mut group = writer.next_row_group().unwrap();
    for values in every_type_values() {
        let mut column = group
            .next_column()
            .unwrap()
            .expect("a column per value list");
        match values {
            Values::Bool(v) => column.typed::<BoolType>().write_batch(&v, None, None),
            Values::I32(v) => column.typed::<Int32Type>().write_batch(&v, None, None),
            Values::I64(v) => column.typed::<Int64Type>().write_batch(&v, None, None),
            Values::I96(v) => column.typed::<Int96Type>().write_batch(&v, None, None),
            Values::F32(v) => column.typed::<FloatType>().write_batch(&v, None, None),
            Values::F64(v) => column.typed::<DoubleType>().write_batch(&v, None, None),
            Values::Bytes(v) => {
                let v: Vec<ByteArray> = v.into_iter().map(ByteArray::from).collect();
                column.typed::<ByteArrayType>().write_batch(&v, None, None)
            }
            Values::Fixed(v) => {
                let v: Vec<FixedLenByteArray> = v
                    .into_iter()
                    .map(|b| FixedLenByteArray::from(ByteArray::from(b)))
                    .collect();
                column
                    .typed::<FixedLenByteArrayType>()
                    .write_batch(&v, None, None)
            }
        }
        .unwrap();
        column.close().unwrap();
    }
    assert!(group.next_column().unwrap().is_none());
    group.close().unwrap();
    writer.close().unwrap();
    out
}

/// SplitMix64: the same mutants on every run and every system.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Where the footer starts, from the length before the closing magic.
fn footer_start(bytes: &[u8]) -> usize {
    let n = bytes.len();
    let len = u32::from_le_bytes(bytes[n - 8..n - 4].try_into().unwrap()) as usize;
    n - 8 - len
}

/// One mutant of `honest`: a flipped, inserted or cut stretch in its footer or its first
/// page, the footer's length kept right half the time. Answers the mutant and what was done.
fn mutate(honest: &[u8], rng: &mut Rng) -> (Vec<u8>, String) {
    let start = footer_start(honest);
    let in_footer = rng.below(2) == 0;
    let (from, to) = if in_footer {
        (start, honest.len() - 4)
    } else {
        (4, start.min(4 + 256))
    };
    let at = from + rng.below(to - from);
    let mut bytes = honest.to_vec();
    let done = match rng.below(3) {
        0 => {
            let n = 1 + rng.below(4);
            for byte in &mut bytes[at..(at + n).min(to)] {
                *byte ^= 1 << rng.below(8);
            }
            format!("flip {n} at {at}")
        }
        1 => {
            let n = 1 + rng.below(8);
            let inserted: Vec<u8> = (0..n).map(|_| rng.next() as u8).collect();
            bytes.splice(at..at, inserted);
            format!("insert {n} at {at}")
        }
        _ => {
            let n = (1 + rng.below(16)).min(to - at);
            bytes.drain(at..at + n);
            format!("cut {n} at {at}")
        }
    };
    let grew = bytes.len() as i64 - honest.len() as i64;
    if in_footer && grew != 0 && rng.below(2) == 0 && bytes.len() >= 12 {
        let len = (honest.len() - 8 - start) as i64 + grew;
        let n = bytes.len();
        bytes[n - 8..n - 4].copy_from_slice(&(len.max(0) as u32).to_le_bytes());
    }
    (bytes, done)
}

fn write(dir: &tempfile::TempDir, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

/// The process's peak resident memory in bytes.
#[cfg(unix)]
fn peak() -> u64 {
    use nix::sys::resource::{UsageWho, getrusage};
    let rss = getrusage(UsageWho::RUSAGE_SELF).unwrap().max_rss() as u64;
    if cfg!(target_os = "macos") {
        rss
    } else {
        rss * 1024
    }
}

#[cfg(not(unix))]
fn peak() -> u64 {
    0
}

/// A peak only measures one test when the runner gives each test its own process.
fn bounded(rise: u64) {
    if std::env::var_os("NEXTEST").is_some() {
        assert!(rise < RISE_MAX, "peak rose {rise} bytes");
    }
}

const RISE_MAX: u64 = 64 * MIB as u64;

fn too_large() -> Result<Vec<Row>, TableError> {
    Err(TableError::TooLarge("This file is too large to show here"))
}

fn refused() -> Result<Vec<Row>, TableError> {
    Err(TableError::Unreadable)
}

/// Reads the first `n` rows of `bytes`, answering them and how far peak memory rose.
fn rows(bytes: Vec<u8>, n: usize) -> (Result<Vec<Row>, TableError>, u64) {
    let before = peak();
    let dir = tempfile::tempdir().unwrap();
    let path = write(&dir, "file.parquet", &bytes);
    drop(bytes);
    let read = Table::open(&path).and_then(|mut table| table.rows(0, n));
    (read, peak().saturating_sub(before))
}

fn first(bytes: Vec<u8>) -> Result<Vec<Row>, TableError> {
    let (read, rise) = rows(bytes, 1);
    bounded(rise);
    read
}

fn s(v: &str) -> Option<String> {
    Some(v.to_string())
}

/// The honest numbers file's first row.
fn seven() -> Result<Vec<Row>, TableError> {
    Ok(vec![vec![s("7")]])
}

#[test]
fn a_skipped_bool_list_takes_a_byte_per_element() {
    let five = unknown(LIST, &[0x51, 1, 2, 1, 2, 1]);
    let file = numbers(Footer {
        before_schema: &five,
        ..Footer::default()
    });
    assert_eq!(first(file), seven());

    let mut long = vec![0xf1, 20];
    long.extend([1_u8; 20]);
    let twenty = unknown(LIST, &long);
    let file = numbers(Footer {
        before_schema: &twenty,
        ..Footer::default()
    });
    assert_eq!(first(file), seven(), "a size in its own varint");

    let short = unknown(LIST, &[0x51, 1, 2, 1, 0x00]);
    let file = numbers(Footer {
        tail: Some(&short),
        ..Footer::default()
    });
    assert_eq!(first(file), refused(), "four bytes left for five bools");
}

#[test]
fn a_bool_list_cannot_hide_a_length() {
    let mut hidden = vec![0x61, 0x18];
    varint((1 << 31) - 2, &mut hidden);
    let hidden = unknown(LIST, &hidden);
    let (read, rise) = rows(
        numbers(Footer {
            tail: Some(&hidden),
            ..Footer::default()
        }),
        1,
    );
    assert_eq!(read, refused());
    bounded(rise);

    let mut wide = vec![0x61, 0x18];
    varint((1 << 32) + 1, &mut wide);
    let wide = unknown(LIST, &wide);
    let (read, rise) = rows(
        numbers(Footer {
            tail: Some(&wide),
            ..Footer::default()
        }),
        1,
    );
    assert_eq!(read, refused());
    bounded(rise);
}

#[test]
fn an_unknown_map_or_uuid_field_is_refused() {
    let mut huge = Vec::new();
    varint(1 << 31, &mut huge);
    huge.extend([0x55, 2, 4]);
    let fields = [
        (
            "a map of three",
            unknown(MAP, &[0x03, 0x55, 2, 4, 6, 8, 10, 12]),
        ),
        ("a map of 2^31", unknown(MAP, &huge)),
        ("an empty map", unknown(MAP, &[0x00])),
        ("a set", unknown(SET, &[0x35, 2, 4, 6])),
        ("a set of bools", unknown(SET, &[0x31, 1, 2, 1])),
        ("a uuid", unknown(UUID, &[0xab; 16])),
    ];
    for (name, field) in fields {
        for at_end in [false, true] {
            let file = if at_end {
                let mut tail = field.clone();
                tail.push(0x00);
                numbers(Footer {
                    tail: Some(&tail),
                    ..Footer::default()
                })
            } else {
                numbers(Footer {
                    before_schema: &field,
                    ..Footer::default()
                })
            };
            let (read, rise) = rows(file, 1);
            assert_eq!(read, refused(), "{name}, at the end: {at_end}");
            bounded(rise);
        }
    }
}

#[test]
fn statistics_nan_count_is_an_i64() {
    for statistics in [&[0x96, 0x00][..], &[0x36, 0x00, 0x66, 0x04], &[0x96, 0x02]] {
        let file = numbers(Footer {
            statistics: Some(statistics),
            ..Footer::default()
        });
        assert_eq!(first(file), seven(), "{statistics:02x?}");
    }
    for statistics in [
        &[0x98, 0x00][..],
        &[0x95, 0x00],
        &[0x99, 0x00],
        &[0x96, 0x01],
    ] {
        let file = numbers(Footer {
            statistics: Some(statistics),
            ..Footer::default()
        });
        assert_eq!(first(file), refused(), "{statistics:02x?}");
    }
}

#[test]
fn a_list_size_past_the_reader_check_is_refused() {
    let lists = [(1_u64 << 31, 0x55), ((1 << 32) + 2, 0x55), (1 << 31, 0x51)];
    for (size, kind) in lists {
        let mut field = unknown(LIST, &[0xf0 | (kind & 0x0f)]);
        varint(size, &mut field);
        field.extend([2, 4]);
        let (read, rise) = rows(
            numbers(Footer {
                before_schema: &field,
                ..Footer::default()
            }),
            1,
        );
        assert_eq!(read, refused(), "a list of {size}");
        bounded(rise);
    }

    let mut binary = unknown(BINARY, &[]);
    varint((1 << 32) + 1, &mut binary);
    binary.push(b'x');
    let (read, rise) = rows(
        numbers(Footer {
            before_schema: &binary,
            ..Footer::default()
        }),
        1,
    );
    assert_eq!(read, refused(), "a binary of 2^32 + 1");
    bounded(rise);
}

fn v2_page(declared: usize, levels: (i64, i64), compressed: bool) -> Page {
    Page {
        declared: declared as i64,
        values: 8,
        encoding: 0,
        v2: Some(V2 {
            levels,
            compressed: Some(compressed),
        }),
    }
}

#[test]
fn a_v2_page_with_levels_longer_than_the_page_is_refused() {
    let honest = paged(UNCOMPRESSED, &v2_page(64, (0, 0), false), &[0; 64]);
    assert_eq!(first(honest), Ok(vec![vec![s("0")]]));

    let max = i64::from(i32::MAX);
    let cases = [
        ("past the bytes", 128, (65, 0)),
        ("repetition past the bytes", 128, (0, 65)),
        ("both past the bytes", 128, (40, 40)),
        ("past the declared size", 64, (65, 0)),
        ("a sum past i32", 128, (max, max)),
        ("a negative length", 128, (-1, 0)),
    ];
    for (name, declared, levels) in cases {
        let page = v2_page(declared, levels, false);
        let (read, rise) = rows(paged(UNCOMPRESSED, &page, &[0; 64]), 1);
        assert_eq!(read, refused(), "{name}");
        bounded(rise);
    }

    let body = zstd_zeros(64);
    let page = v2_page(8 * 1024, (body.len() as i64 + 1, 0), true);
    let (read, rise) = rows(paged(ZSTD, &page, &body), 1);
    assert_eq!(read, refused(), "compressed, levels past the bytes");
    bounded(rise);
}

#[test]
fn a_dictionary_page_past_the_value_cap_is_refused() {
    assert_eq!(first(dictionary(2)), seven());
    for declared in [1 << 30, i64::from(i32::MAX)] {
        let (read, rise) = rows(dictionary(declared), 1);
        assert!(
            matches!(
                read,
                Err(TableError::Unreadable) | Err(TableError::TooLarge(_))
            ),
            "{declared} values: {read:?}"
        );
        bounded(rise);
    }
    for declared in [-1, i64::from(i32::MIN)] {
        let (read, rise) = rows(dictionary(declared), 1);
        assert_eq!(read, refused(), "{declared} values");
        bounded(rise);
    }
}

#[test]
fn a_delta_binary_packed_count_past_the_page_is_refused() {
    let expected: Vec<Row> = ["1", "2", "3"].iter().map(|n| vec![s(n)]).collect();
    for kind in ["INT32", "INT64"] {
        let (read, _) = rows(delta_numbers(kind), 10);
        assert_eq!(read, Ok(expected.clone()), "{kind}");
        for count in [4, 100, 127] {
            let (read, rise) = rows(declare_count(delta_numbers(kind), count), 10);
            assert_eq!(read, refused(), "{kind} declaring {count}");
            bounded(rise);
        }
    }
}

#[test]
fn every_codec_bomb_is_bounded_on_60() {
    let small = 8 * 1024;
    let honest: [(i64, Body); 5] = [
        (ZSTD, zstd_zeros),
        (GZIP, gzip_zeros),
        (SNAPPY, snappy_zeros),
        (LZ4, lz4_hadoop_zeros),
        (LZ4_RAW, lz4_block_zeros),
    ];
    for (codec, body) in honest {
        let read = first(paged(codec, &v1(small), &body(small)));
        assert_eq!(read, Ok(vec![vec![s("0")]]), "codec {codec}");
    }

    let v2 = |declared| Page {
        v2: Some(V2 {
            levels: (0, 0),
            compressed: None,
        }),
        ..v1(declared)
    };
    let bombs: [(&str, i64, Page, Body, usize, bool); 9] = [
        ("zstd", ZSTD, v1(128 * MIB), zstd_zeros, 512 * MIB, true),
        ("zstd v2", ZSTD, v2(16 * MIB), zstd_zeros, 512 * MIB, true),
        ("gzip", GZIP, v1(16 * MIB), gzip_zeros, 512 * MIB, true),
        ("gzip v2", GZIP, v2(16 * MIB), gzip_zeros, 512 * MIB, true),
        ("snappy", SNAPPY, v1(MIB), snappy_zeros, 64 * MIB, false),
        (
            "lz4 raw",
            LZ4_RAW,
            v1(MIB),
            lz4_block_zeros,
            512 * MIB,
            false,
        ),
        (
            "lz4 hadoop",
            LZ4,
            v1(MIB),
            lz4_hadoop_zeros,
            512 * MIB,
            false,
        ),
        ("lz4 frame", LZ4, v1(MIB), lz4_frame_zeros, 512 * MIB, false),
        (
            "past the cap",
            ZSTD,
            v1(300 * MIB),
            zstd_zeros,
            512 * MIB,
            false,
        ),
    ];
    for (name, codec, page, body, total, large) in bombs {
        let (read, rise) = rows(paged(codec, &page, &body(total)), 1);
        eprintln!("{name}: peak rose {} MiB", rise / MIB as u64);
        let expected = if large { too_large() } else { refused() };
        assert_eq!(read, expected, "{name}");
        bounded(rise);
    }
}

fn text_of(row: &Row, column: usize) -> &str {
    row[column]
        .as_deref()
        .unwrap_or_else(|| panic!("column {column} is empty"))
}

#[test]
fn honest_files_of_every_type_read() {
    use parquet::basic::{Compression, GzipLevel, ZstdLevel};
    let codecs = [
        Compression::UNCOMPRESSED,
        Compression::SNAPPY,
        Compression::GZIP(GzipLevel::default()),
        Compression::ZSTD(ZstdLevel::default()),
        Compression::LZ4_RAW,
    ];
    for codec in codecs {
        let (read, _) = rows(every_type(codec), 10);
        let rows = read.unwrap_or_else(|e| panic!("{codec}: {e:?}"));
        assert_eq!(rows.len(), 3, "{codec}");
        let (first, second) = (&rows[0], &rows[1]);
        assert_eq!(first.len(), 22, "{codec}");
        assert!(text_of(first, 0).eq_ignore_ascii_case("true"), "{codec}");
        assert!(text_of(second, 0).eq_ignore_ascii_case("false"), "{codec}");
        let exact = [
            (1, "42", "-1"),
            (2, "-7", "1099511627776"),
            (4, "1.5", "-0.5"),
            (5, "0.25", "-3.75"),
            (8, "alpha", "beta"),
            (9, "2024-01-01", "1970-01-01"),
            (17, "-5", "127"),
            (18, "65000", "1"),
            (20, "RED", "GREEN"),
        ];
        for (column, one, two) in exact {
            assert_eq!(first[column], s(one), "{codec} column {column}");
            assert_eq!(second[column], s(two), "{codec} column {column}");
        }
        assert!(!text_of(first, 3).is_empty(), "{codec} int96");
        assert!(text_of(first, 6).eq_ignore_ascii_case("0xdead"), "{codec}");
        assert!(
            text_of(first, 7).eq_ignore_ascii_case("0x01020304"),
            "{codec}"
        );
        for column in [10, 11, 12] {
            assert_eq!(first[column], s("2024-01-01 12:34:56"), "{codec} {column}");
            assert_eq!(second[column], s("1970-01-01 00:00:00"), "{codec} {column}");
            let third = text_of(&rows[2], column);
            assert!(third.starts_with("2024-01-01 12:34:56."), "{codec} {third}");
        }
        for column in [13, 14, 15] {
            let (one, two) = (text_of(first, column), text_of(second, column));
            assert!(one.contains("12:34:56"), "{codec} {column}: {one}");
            assert!(two.contains("00:00:00"), "{codec} {column}: {two}");
        }
        let decimal = |row: &Row| text_of(row, 16).parse::<f64>().unwrap();
        assert_eq!((decimal(first), decimal(second)), (123.45, -1.0), "{codec}");
        assert!(text_of(first, 19).contains(r#""a""#), "{codec}");
        assert!(!text_of(first, 21).is_empty(), "{codec} uuid");
    }
}

#[test]
fn mutants_are_refused_or_read_bounded() {
    use parquet::basic::{Compression, ZstdLevel};
    let honest = [
        numbers(Footer::default()),
        dictionary(2),
        delta_numbers("INT64"),
        every_type(Compression::UNCOMPRESSED),
        every_type(Compression::SNAPPY),
        every_type(Compression::ZSTD(ZstdLevel::default())),
    ];
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mutant.parquet");
    let before = peak();
    let mut rng = Rng(13);
    let mut outcomes = [0_usize; 2];
    for n in 0..2_000 {
        let source = rng.below(honest.len());
        let (bytes, done) = mutate(&honest[source], &mut rng);
        std::fs::write(&path, &bytes).unwrap();
        let read =
            std::panic::catch_unwind(|| Table::open(&path).and_then(|mut table| table.rows(0, 10)));
        match read {
            Ok(read) => outcomes[usize::from(read.is_ok())] += 1,
            Err(_) => panic!("mutant {n} of file {source} ({done}) panicked"),
        }
    }
    let rise = peak().saturating_sub(before);
    eprintln!(
        "mutants: {outcomes:?} refused and read, peak rose {} MiB",
        rise / MIB as u64
    );
    assert_eq!(outcomes.iter().sum::<usize>(), 2_000);
    bounded(rise);
}
