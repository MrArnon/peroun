#![cfg(feature = "parquet")]

use std::io::Write;
use std::path::PathBuf;

use peroun_tables::{Table, TableError};

const MIB: usize = 1 << 20;
const GZIP: i64 = 2;
const SNAPPY: i64 = 1;
const LZ4: i64 = 5;
const ZSTD: i64 = 6;
const LZ4_RAW: i64 = 7;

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

/// One page of a v1 data page header, or a v2 one when `v2` holds its compressed flag.
struct Page {
    declared: i64,
    values: i64,
    v2: Option<Option<bool>>,
}

impl Page {
    fn header(&self, compressed: usize) -> Vec<u8> {
        let mut out = Vec::new();
        int(&mut out, 1, 5, if self.v2.is_some() { 3 } else { 0 });
        int(&mut out, 1, 5, self.declared);
        int(&mut out, 1, 5, compressed as i64);
        match self.v2 {
            None => {
                out.push(0x2c);
                for (delta, value) in [(1, self.values), (1, 0), (1, 3), (1, 3)] {
                    int(&mut out, delta, 5, value);
                }
            }
            Some(flag) => {
                out.push(0x5c);
                for value in [self.values, 0, self.values, 0, 0, 0] {
                    int(&mut out, 1, 5, value);
                }
                if let Some(flag) = flag {
                    out.push(if flag { 0x11 } else { 0x12 });
                }
            }
        }
        out.extend([0x00, 0x00]);
        out
    }
}

/// A file of one required INT64 column `n` in one row group holding one page with `body`.
fn file(codec: i64, page: &Page, body: &[u8]) -> Vec<u8> {
    let mut bytes = b"PAR1".to_vec();
    bytes.extend(page.header(body.len()));
    bytes.extend_from_slice(body);
    let chunk = bytes.len() as i64 - 4;
    let mut meta = Vec::new();
    int(&mut meta, 1, 5, 1);
    meta.extend([0x19, 0x2c, 0x48, 1, b't']);
    int(&mut meta, 1, 5, 1);
    meta.extend([0x00, 0x15, 0x04, 0x25, 0x00, 0x18, 1, b'n', 0x00]);
    int(&mut meta, 1, 6, page.values);
    meta.extend([0x19, 0x1c, 0x19, 0x1c]);
    int(&mut meta, 2, 6, 4);
    meta.extend([
        0x1c, 0x15, 0x04, 0x19, 0x25, 0x00, 0x06, 0x19, 0x18, 1, b'n',
    ]);
    int(&mut meta, 1, 5, codec);
    int(&mut meta, 1, 6, page.values);
    int(&mut meta, 1, 6, chunk);
    int(&mut meta, 1, 6, chunk);
    int(&mut meta, 2, 6, 4);
    meta.extend([0x00, 0x00]);
    int(&mut meta, 1, 6, chunk);
    int(&mut meta, 1, 6, page.values);
    meta.extend([0x00, 0x00]);
    bytes.extend_from_slice(&meta);
    bytes.extend((meta.len() as u32).to_le_bytes());
    bytes.extend(b"PAR1");
    bytes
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

/// Reads the first row of `bytes`, answering the result and how far peak memory rose since
/// `before`.
fn first_row(bytes: Vec<u8>, before: u64) -> (Result<usize, TableError>, u64) {
    let dir = tempfile::tempdir().unwrap();
    let path = write(&dir, "page.parquet", &bytes);
    drop(bytes);
    let read = Table::open(&path)
        .and_then(|mut table| table.rows(0, 1))
        .map(|rows| rows.len());
    (read, peak().saturating_sub(before))
}

/// A peak only measures one test when the runner gives each test its own process.
fn bounded(rise: u64) {
    if std::env::var_os("NEXTEST").is_some() {
        assert!(rise < RISE_MAX, "peak rose {rise} bytes");
    }
}

const RISE_MAX: u64 = 64 * MIB as u64;

fn too_large() -> Result<usize, TableError> {
    Err(TableError::TooLarge("This file is too large to show here"))
}

fn v1(declared: usize) -> Page {
    Page {
        declared: declared as i64,
        values: (declared / 8) as i64,
        v2: None,
    }
}

#[test]
fn a_zstd_bomb_is_too_large() {
    let before = peak();
    let body = zstd_zeros(512 * MIB);
    let bytes = file(ZSTD, &v1(128 * MIB), &body);
    assert!(bytes.len() < 64 * 1024, "{} bytes", bytes.len());
    let (read, rise) = first_row(bytes, before);
    eprintln!("zstd bomb: peak rose {} MiB", rise / MIB as u64);
    assert_eq!(read, too_large());
    bounded(rise);
}

#[test]
fn a_gzip_bomb_is_too_large() {
    let before = peak();
    let body = gzip_zeros(512 * MIB);
    let (read, rise) = first_row(file(GZIP, &v1(16 * MIB), &body), before);
    eprintln!("gzip bomb: peak rose {} MiB", rise / MIB as u64);
    assert_eq!(read, too_large());
    bounded(rise);
}

#[test]
fn a_v2_zstd_bomb_is_too_large() {
    let before = peak();
    let page = Page {
        v2: Some(None),
        ..v1(16 * MIB)
    };
    let (read, rise) = first_row(file(ZSTD, &page, &zstd_zeros(512 * MIB)), before);
    assert_eq!(read, too_large());
    bounded(rise);
}

#[test]
fn a_v2_page_marked_uncompressed_is_read_as_it_is() {
    let page = Page {
        v2: Some(Some(false)),
        ..v1(8 * 1024)
    };
    let (read, _) = first_row(file(ZSTD, &page, &[0; 8 * 1024]), 0);
    assert_eq!(read, Ok(1));
}

#[test]
fn hand_built_pages_of_every_codec_read() {
    let total = 8 * 1024;
    let bodies = [
        (ZSTD, zstd_zeros(total)),
        (GZIP, gzip_zeros(total)),
        (SNAPPY, snappy_zeros(total)),
        (LZ4, lz4_hadoop_zeros(total)),
        (LZ4_RAW, lz4_block_zeros(total)),
    ];
    for (codec, body) in bodies {
        let (read, _) = first_row(file(codec, &v1(total), &body), 0);
        assert_eq!(read, Ok(1), "codec {codec}");
    }
}

#[test]
fn lying_snappy_and_lz4_headers_are_bounded() {
    let bodies = [
        (SNAPPY, snappy_zeros(64 * MIB)),
        (LZ4, lz4_hadoop_zeros(512 * MIB)),
        (LZ4_RAW, lz4_block_zeros(512 * MIB)),
    ];
    for (codec, body) in bodies {
        let before = peak();
        let (read, rise) = first_row(file(codec, &v1(MIB), &body), before);
        assert_eq!(read, Err(TableError::Unreadable), "codec {codec}");
        bounded(rise);
    }
}

#[test]
fn an_lz4_frame_is_not_read_past_its_page() {
    let before = peak();
    let body = lz4_frame_zeros(512 * MIB);
    let (read, rise) = first_row(file(LZ4, &v1(MIB), &body), before);
    eprintln!("lz4 frame: peak rose {} MiB", rise / MIB as u64);
    assert_eq!(read, Err(TableError::Unreadable));
    bounded(rise);
}

#[test]
fn a_page_declared_past_the_cap_is_refused_before_it_is_decompressed() {
    let before = peak();
    let (read, rise) = first_row(file(ZSTD, &v1(300 * MIB), &zstd_zeros(512 * MIB)), before);
    assert_eq!(read, Err(TableError::Unreadable));
    bounded(rise);
}

fn honest(dir: &tempfile::TempDir, name: &str, codec: parquet::basic::Compression) -> PathBuf {
    use parquet::data_type::{ByteArray, ByteArrayType, Int64Type};
    use parquet::file::properties::WriterProperties;
    use parquet::file::writer::SerializedFileWriter;
    use parquet::schema::parser::parse_message_type;
    use std::sync::Arc;
    let schema = "message t { REQUIRED INT64 n; REQUIRED BYTE_ARRAY s (UTF8); }";
    let schema = Arc::new(parse_message_type(schema).unwrap());
    let props = Arc::new(WriterProperties::builder().set_compression(codec).build());
    let path = dir.path().join(name);
    let mut writer =
        SerializedFileWriter::new(std::fs::File::create(&path).unwrap(), schema, props).unwrap();
    let mut group = writer.next_row_group().unwrap();
    let numbers: Vec<i64> = (0..5_000).collect();
    let mut column = group.next_column().unwrap().unwrap();
    column
        .typed::<Int64Type>()
        .write_batch(&numbers, None, None)
        .unwrap();
    column.close().unwrap();
    let texts: Vec<ByteArray> = numbers
        .iter()
        .map(|n| format!("row {n}").as_str().into())
        .collect();
    let mut column = group.next_column().unwrap().unwrap();
    column
        .typed::<ByteArrayType>()
        .write_batch(&texts, None, None)
        .unwrap();
    column.close().unwrap();
    group.close().unwrap();
    writer.close().unwrap();
    path
}

#[test]
fn honest_zstd_and_gzip_files_still_read() {
    use parquet::basic::{Compression, GzipLevel, ZstdLevel};
    let dir = tempfile::tempdir().unwrap();
    for (name, codec) in [
        ("zstd.parquet", Compression::ZSTD(ZstdLevel::default())),
        ("gzip.parquet", Compression::GZIP(GzipLevel::default())),
    ] {
        let mut table = Table::open(&honest(&dir, name, codec)).unwrap();
        let rows = table.rows(4_998, 5).unwrap();
        let expected = [4_998, 4_999].map(|n| vec![Some(n.to_string()), Some(format!("row {n}"))]);
        assert_eq!(rows, expected, "{name}");
    }
}

#[test]
fn the_reader_is_the_version_the_guard_mirrors() {
    let lock = include_str!("../../../Cargo.lock").replace("\r\n", "\n");
    let versions: Vec<&str> = lock
        .split("[[package]]\n")
        .filter_map(|entry| entry.strip_prefix("name = \"parquet\"\nversion = \""))
        .filter_map(|rest| rest.split('"').next())
        .collect();
    assert_eq!(versions, ["57.3.3"]);
}

#[test]
fn the_reader_is_built_without_encryption() {
    let dir = tempfile::tempdir().unwrap();
    let mut bytes = b"PAR1".to_vec();
    bytes.extend([0; 8]);
    bytes.extend(8_u32.to_le_bytes());
    bytes.extend(b"PARE");
    let file = std::fs::File::open(write(&dir, "encrypted.parquet", &bytes)).unwrap();
    let error = parquet::file::metadata::ParquetMetaDataReader::new()
        .parse_and_finish(&file)
        .unwrap_err();
    assert!(
        error.to_string().contains("encryption feature is disabled"),
        "{error}"
    );
}

#[test]
fn no_workspace_crate_turns_encryption_on() {
    let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml");
    // Features unify across platforms; the host alone keeps `--offline` from needing
    // crates for platforms the cache never fetched.
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let version = std::process::Command::new(rustc)
        .arg("-vV")
        .output()
        .unwrap();
    let version = String::from_utf8_lossy(&version.stdout).into_owned();
    let host = version
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .expect("rustc -vV names the host");
    let out = std::process::Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--offline", "--locked"])
        .args(["--filter-platform", host])
        .args(["--manifest-path", manifest])
        .args(["--features", "peroun-tables/parquet"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let nodes = metadata["resolve"]["nodes"].as_array().unwrap();
    let parquet: Vec<&serde_json::Value> = nodes
        .iter()
        .filter(|node| {
            node["id"]
                .as_str()
                .is_some_and(|id| id.contains("#parquet@"))
        })
        .collect();
    assert_eq!(parquet.len(), 1);
    let features = parquet[0]["features"].as_array().unwrap();
    assert!(!features.iter().any(|f| f == "encryption"), "{features:?}");
}
