#![cfg(feature = "parquet")]

use std::path::PathBuf;

use peroun_tables::{Row, Table, TableError};

const MIB: usize = 1 << 20;
const I32: u8 = 5;
const I64: u8 = 6;
const RLE_DICTIONARY: i64 = 8;

/// Physical types, as their compact-protocol bytes.
const INT64: u8 = 0x04;
const BYTE_ARRAY: u8 = 0x0c;
const FIXED_LEN_BYTE_ARRAY: u8 = 0x0e;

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

/// One required column `n`: its physical type and, for fixed-length byte arrays, its width.
#[derive(Clone, Copy)]
struct Column {
    physical: u8,
    width: Option<i64>,
}

const NUMBERS: Column = Column {
    physical: INT64,
    width: None,
};

const BYTES: Column = Column {
    physical: BYTE_ARRAY,
    width: None,
};

fn fixed(width: usize) -> Column {
    Column {
        physical: FIXED_LEN_BYTE_ARRAY,
        width: Some(width as i64),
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

/// A v1 data page header of `values` dictionary indices in `size` bytes.
fn data_header(values: i64, size: usize) -> Vec<u8> {
    let mut out = Vec::new();
    int(&mut out, 1, I32, 0);
    int(&mut out, 1, I32, size as i64);
    int(&mut out, 1, I32, size as i64);
    out.push(0x2c);
    for value in [values, RLE_DICTIONARY, 3, 3] {
        int(&mut out, 1, I32, value);
    }
    out.extend([0x00, 0x00]);
    out
}

/// The footer of `column` in one uncompressed row group whose chunk of `chunk` bytes starts at
/// byte 4 with a dictionary page, its data page at `data`.
fn footer(column: Column, values: i64, chunk: i64, data: i64) -> Vec<u8> {
    let mut meta = Vec::new();
    int(&mut meta, 1, I32, 1);
    meta.extend([0x19, 0x2c, 0x48, 1, b't']);
    int(&mut meta, 1, I32, 1);
    meta.extend([0x00, 0x15, column.physical]);
    match column.width {
        Some(width) => {
            int(&mut meta, 1, I32, width);
            int(&mut meta, 1, I32, 0);
        }
        None => int(&mut meta, 2, I32, 0),
    }
    meta.extend([0x18, 1, b'n', 0x00]);
    int(&mut meta, 1, I64, values);
    meta.extend([0x19, 0x1c, 0x19, 0x1c]);
    int(&mut meta, 2, I64, 4);
    meta.extend([0x1c, 0x15, column.physical, 0x19]);
    meta.extend([0x35, 0x00, 0x06, 0x10]);
    meta.extend([0x19, 0x18, 1, b'n']);
    int(&mut meta, 1, I32, 0);
    int(&mut meta, 1, I64, values);
    int(&mut meta, 1, I64, chunk);
    int(&mut meta, 1, I64, chunk);
    int(&mut meta, 2, I64, data);
    int(&mut meta, 2, I64, 4);
    meta.extend([0x00, 0x00]);
    int(&mut meta, 1, I64, chunk);
    int(&mut meta, 1, I64, values);
    meta.extend([0x00, 0x00]);
    meta
}

/// A file of `column`: a dictionary page declaring `declared` values with `body`, then one data
/// page of one value pointing at the first entry, its indices `bits` wide.
fn dictionary(column: Column, declared: i64, body: &[u8], bits: u8) -> Vec<u8> {
    let mut chunk = dictionary_header(declared, body.len());
    chunk.extend_from_slice(body);
    let data = chunk.len() as i64 + 4;
    let mut indices = vec![bits, 0x02];
    indices.resize(2 + usize::from(bits).div_ceil(8), 0);
    chunk.extend(data_header(1, indices.len()));
    chunk.extend(indices);
    let meta = footer(column, 1, chunk.len() as i64, data);
    let mut bytes = b"PAR1".to_vec();
    bytes.extend_from_slice(&chunk);
    bytes.extend_from_slice(&meta);
    bytes.extend((meta.len() as u32).to_le_bytes());
    bytes.extend(b"PAR1");
    bytes
}

/// A plain byte array dictionary body: each entry's length, then its bytes.
fn entries(lengths_and_bytes: &[(u32, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (length, bytes) in lengths_and_bytes {
        out.extend(length.to_le_bytes());
        out.extend_from_slice(bytes);
    }
    out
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

fn refused() -> Result<Vec<Row>, TableError> {
    Err(TableError::Unreadable)
}

/// Reads the first row of `bytes`, answering it and how far peak memory rose.
fn first(bytes: Vec<u8>) -> (Result<Vec<Row>, TableError>, u64) {
    let before = peak();
    let dir = tempfile::tempdir().unwrap();
    let path = write(&dir, "file.parquet", &bytes);
    drop(bytes);
    let read = Table::open(&path).and_then(|mut table| table.rows(0, 1));
    (read, peak().saturating_sub(before))
}

fn only(read: Result<Vec<Row>, TableError>) -> String {
    let rows = read.unwrap_or_else(|e| panic!("refused: {e:?}"));
    assert_eq!(rows.len(), 1);
    rows[0][0].clone().expect("an empty cell")
}

#[test]
fn a_fixed_width_dictionary_past_the_cap_is_refused() {
    for (width, declared) in [(64 * MIB, 16), (MIB, 1_024)] {
        let body = vec![0x5a; 64];
        let (read, rise) = first(dictionary(fixed(width), declared, &body, 1));
        assert_eq!(read, refused(), "{declared} values {width} bytes wide");
        bounded(rise);
    }

    // A count past the value cap may be refused by it first.
    let body: Vec<u8> = [7_i64, 9].iter().flat_map(|n| n.to_le_bytes()).collect();
    let (read, rise) = first(dictionary(NUMBERS, 1 << 26, &body, 1));
    assert!(
        matches!(
            read,
            Err(TableError::Unreadable) | Err(TableError::TooLarge(_))
        ),
        "{read:?}"
    );
    bounded(rise);
}

#[test]
fn a_byte_array_dictionary_past_the_cap_is_refused() {
    let cases: [(i64, Vec<u8>); 2] = [
        (3, entries(&[(1 << 30, &b"abc"[..])])),
        (2, entries(&[(4, &b"abcd"[..]), (0x7fff_ffff, &b"ef"[..])])),
    ];
    for (declared, body) in cases {
        let (read, rise) = first(dictionary(BYTES, declared, &body, 1));
        assert_eq!(read, refused(), "{declared} values");
        bounded(rise);
    }
}

#[test]
fn a_dictionary_within_the_cap_reads() {
    let body: Vec<u8> = [7_i64, 9].iter().flat_map(|n| n.to_le_bytes()).collect();
    let (read, _) = first(dictionary(NUMBERS, 2, &body, 1));
    assert_eq!(only(read), "7");

    let body: Vec<u8> = (0..100_000_i64)
        .flat_map(|n| (n * 3 + 11).to_le_bytes())
        .collect();
    let (read, rise) = first(dictionary(NUMBERS, 100_000, &body, 17));
    assert_eq!(only(read), "11");
    bounded(rise);

    let body = entries(&[(2, &[0x01, 0x02][..]), (1, &[0x03][..]), (0, &b""[..])]);
    let (read, _) = first(dictionary(BYTES, 3, &body, 2));
    let text = only(read);
    assert!(text.eq_ignore_ascii_case("0x0102"), "{text}");

    let body = [1, 2, 3, 4, 5, 6, 7, 8];
    let (read, _) = first(dictionary(fixed(4), 2, &body, 1));
    let text = only(read);
    assert!(text.eq_ignore_ascii_case("0x01020304"), "{text}");
}
