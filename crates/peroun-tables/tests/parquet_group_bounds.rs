#![cfg(feature = "parquet")]

use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parquet::data_type::Int32Type;
use parquet::file::properties::WriterProperties;
use parquet::file::writer::SerializedFileWriter;
use parquet::schema::parser::parse_message_type;
use peroun_tables::{Table, TableError};

const MIB: usize = 1 << 20;
const SNAPPY: i64 = 1;
const TOO_LARGE: TableError = TableError::TooLarge("This file is too large to show here");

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

fn list_of_structs(out: &mut Vec<u8>, len: usize) {
    if len < 15 {
        out.push(((len as u8) << 4) | 0x0c);
    } else {
        out.push(0xfc);
        varint(len as u64, out);
    }
}

/// A v1 data page header of `values` PLAIN values.
fn page_header(uncompressed: usize, compressed: usize, values: i64) -> Vec<u8> {
    let mut out = Vec::new();
    int(&mut out, 1, 5, 0);
    int(&mut out, 1, 5, uncompressed as i64);
    int(&mut out, 1, 5, compressed as i64);
    out.push(0x2c);
    for value in [values, 0, 3, 3] {
        int(&mut out, 1, 5, value);
    }
    out.extend([0x00, 0x00]);
    out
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

/// One row group of `columns` required INT64 columns, each one snappy page of `page` zero
/// bytes that the header declares truthfully.
fn wide_group(columns: usize, page: usize) -> Vec<u8> {
    let values = (page / 8) as i64;
    let body = snappy_zeros(page);
    let mut bytes = b"PAR1".to_vec();
    let mut chunks = Vec::new();
    for _ in 0..columns {
        let at = bytes.len() as i64;
        bytes.extend(page_header(page, body.len(), values));
        bytes.extend_from_slice(&body);
        chunks.push((at, bytes.len() as i64 - at));
    }
    let names: Vec<String> = (0..columns).map(|i| format!("c{i}")).collect();
    let mut meta = Vec::new();
    int(&mut meta, 1, 5, 1);
    meta.push(0x19);
    list_of_structs(&mut meta, columns + 1);
    meta.extend([0x48, 1, b't']);
    int(&mut meta, 1, 5, columns as i64);
    meta.push(0x00);
    for name in &names {
        meta.extend([0x15, 0x04, 0x25, 0x00, 0x18, name.len() as u8]);
        meta.extend(name.as_bytes());
        meta.push(0x00);
    }
    int(&mut meta, 1, 6, values);
    meta.extend([0x19, 0x1c, 0x19]);
    list_of_structs(&mut meta, columns);
    for (name, &(at, len)) in names.iter().zip(&chunks) {
        int(&mut meta, 2, 6, at);
        meta.extend([0x1c, 0x15, 0x04, 0x19, 0x25, 0x00, 0x06, 0x19, 0x18]);
        meta.push(name.len() as u8);
        meta.extend(name.as_bytes());
        int(&mut meta, 1, 5, SNAPPY);
        int(&mut meta, 1, 6, values);
        int(&mut meta, 1, 6, len);
        int(&mut meta, 1, 6, len);
        int(&mut meta, 2, 6, at);
        meta.extend([0x00, 0x00]);
    }
    int(&mut meta, 1, 6, bytes.len() as i64 - 4);
    int(&mut meta, 1, 6, values);
    meta.extend([0x00, 0x00]);
    bytes.extend_from_slice(&meta);
    bytes.extend((meta.len() as u32).to_le_bytes());
    bytes.extend(b"PAR1");
    bytes
}

fn write(dir: &tempfile::TempDir, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn first_row(path: &Path) -> Result<usize, TableError> {
    Table::open(path)
        .and_then(|mut table| table.rows(0, 1))
        .map(|rows| rows.len())
}

#[test]
fn pages_held_at_once_across_columns_are_bounded() {
    let dir = tempfile::tempdir().unwrap();
    let path = write(&dir, "wide.parquet", &wide_group(3, 90 * MIB));
    assert_eq!(first_row(&path), Err(TOO_LARGE));
    let path = write(&dir, "narrow.parquet", &wide_group(3, 64 * 1024));
    assert_eq!(first_row(&path), Ok(1));
}

/// One row of a repeated column holding `values` zeros.
fn repeated_row(path: &Path, values: usize) {
    let schema = Arc::new(parse_message_type("message t { REPEATED INT32 v; }").unwrap());
    let props = Arc::new(WriterProperties::builder().build());
    let mut writer = SerializedFileWriter::new(File::create(path).unwrap(), schema, props).unwrap();
    let mut group = writer.next_row_group().unwrap();
    let mut column = group.next_column().unwrap().unwrap();
    let mut rep = vec![1_i16; values];
    rep[0] = 0;
    column
        .typed::<Int32Type>()
        .write_batch(&vec![0; values], Some(&vec![1; values]), Some(&rep))
        .unwrap();
    column.close().unwrap();
    group.close().unwrap();
    writer.close().unwrap();
}

#[test]
fn a_repeated_chunk_past_the_value_bound_is_refused_before_a_row_is_built() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("long-row.parquet");
    repeated_row(&path, (1 << 22) + 1);
    assert!(std::fs::metadata(&path).unwrap().len() < 64 * 1024);
    assert_eq!(first_row(&path), Err(TOO_LARGE));
    repeated_row(&path, 1_000);
    assert_eq!(first_row(&path), Ok(1));
}

/// One row of `columns` repeated columns, each holding `values` zeros.
fn repeated_columns(path: &Path, columns: usize, values: usize) {
    let fields: String = (0..columns)
        .map(|c| format!("REPEATED INT32 v{c}; "))
        .collect();
    let schema = Arc::new(parse_message_type(&format!("message t {{ {fields}}}")).unwrap());
    let props = Arc::new(WriterProperties::builder().build());
    let mut writer = SerializedFileWriter::new(File::create(path).unwrap(), schema, props).unwrap();
    let mut group = writer.next_row_group().unwrap();
    let (zeros, defined) = (vec![0; values], vec![1_i16; values]);
    let mut rep = vec![1_i16; values];
    rep[0] = 0;
    while let Some(mut column) = group.next_column().unwrap() {
        column
            .typed::<Int32Type>()
            .write_batch(&zeros, Some(&defined), Some(&rep))
            .unwrap();
        column.close().unwrap();
    }
    group.close().unwrap();
    writer.close().unwrap();
}

#[test]
fn repeated_columns_past_the_value_bound_together_are_refused_before_a_row_is_built() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("long-rows.parquet");
    let each = (1 << 22) / 3 + 1;
    repeated_columns(&path, 3, each);
    assert!(std::fs::metadata(&path).unwrap().len() < 64 * 1024);
    assert_eq!(first_row(&path), Err(TOO_LARGE));
    repeated_columns(&path, 3, 1_000);
    assert_eq!(first_row(&path), Ok(1));
}

fn numbers(path: &Path, groups: i32) {
    let schema = Arc::new(parse_message_type("message t { REQUIRED INT32 n; }").unwrap());
    let props = Arc::new(WriterProperties::builder().build());
    let mut writer = SerializedFileWriter::new(File::create(path).unwrap(), schema, props).unwrap();
    for n in 0..groups {
        let mut group = writer.next_row_group().unwrap();
        let mut column = group.next_column().unwrap().unwrap();
        column
            .typed::<Int32Type>()
            .write_batch(&[n], None, None)
            .unwrap();
        column.close().unwrap();
        group.close().unwrap();
    }
    writer.close().unwrap();
}

// The footer's own text is changed in place with the file's length and time kept: a table that
// read it once at open goes on reading every row group with what it decoded then.
#[test]
fn the_footer_is_read_once_per_open_table() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("groups.parquet");
    numbers(&path, 3);
    let mut table = Table::open(&path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let at = bytes
        .windows(10)
        .rposition(|w| w == b"parquet-rs")
        .expect("the writer names itself in the footer");
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    let mut file = OpenOptions::new().write(true).open(&path).unwrap();
    file.seek(SeekFrom::Start(at as u64)).unwrap();
    file.write_all(b"PARQUET-RS").unwrap();
    file.set_modified(modified).unwrap();
    drop(file);
    let rows = table.rows(0, 3).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[2], vec![Some("2".to_string())]);
}
