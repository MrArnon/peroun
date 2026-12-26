#![cfg(feature = "parquet")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parquet::basic::{Compression, GzipLevel, ZstdLevel};
use parquet::data_type::{BoolType, ByteArray, ByteArrayType, DoubleType, Int32Type, Int64Type};
use parquet::file::properties::WriterProperties;
use parquet::file::writer::SerializedFileWriter;
use parquet::schema::parser::parse_message_type;
use peroun_tables::{ColumnType, Format, Row, Table, TableError};

enum Leaf {
    I64(Vec<i64>),
    I32(Vec<i32>),
    F64(Vec<f64>),
    Bool(Vec<bool>),
    Bytes(Vec<Vec<u8>>),
}

struct Col {
    leaf: Leaf,
    def: Option<Vec<i16>>,
    rep: Option<Vec<i16>>,
}

fn col(leaf: Leaf) -> Col {
    Col {
        leaf,
        def: None,
        rep: None,
    }
}

fn levels(leaf: Leaf, def: &[i16], rep: Option<&[i16]>) -> Col {
    Col {
        leaf,
        def: Some(def.to_vec()),
        rep: rep.map(<[i16]>::to_vec),
    }
}

fn text(values: &[&str]) -> Leaf {
    Leaf::Bytes(values.iter().map(|s| s.as_bytes().to_vec()).collect())
}

fn write(path: &Path, schema: &str, codec: Compression, groups: Vec<Vec<Col>>) {
    let schema = Arc::new(parse_message_type(schema).unwrap());
    let props = Arc::new(WriterProperties::builder().set_compression(codec).build());
    let mut writer = SerializedFileWriter::new(File::create(path).unwrap(), schema, props).unwrap();
    for group in groups {
        let mut rg = writer.next_row_group().unwrap();
        for c in group {
            let mut cw = rg.next_column().unwrap().expect("one column per leaf");
            let (def, rep) = (c.def.as_deref(), c.rep.as_deref());
            match c.leaf {
                Leaf::I64(v) => cw.typed::<Int64Type>().write_batch(&v, def, rep),
                Leaf::I32(v) => cw.typed::<Int32Type>().write_batch(&v, def, rep),
                Leaf::F64(v) => cw.typed::<DoubleType>().write_batch(&v, def, rep),
                Leaf::Bool(v) => cw.typed::<BoolType>().write_batch(&v, def, rep),
                Leaf::Bytes(v) => {
                    let v: Vec<ByteArray> = v.into_iter().map(ByteArray::from).collect();
                    cw.typed::<ByteArrayType>().write_batch(&v, def, rep)
                }
            }
            .unwrap();
            cw.close().unwrap();
        }
        rg.close().unwrap();
    }
    writer.close().unwrap();
}

fn open(path: &Path) -> Table {
    match Table::open(path) {
        Ok(t) => t,
        Err(e) => panic!("{} did not open: {e:?}", path.display()),
    }
}

fn s(v: &str) -> Option<String> {
    Some(v.to_string())
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers")
        .join(name)
}

const TYPED: &str = "message t {
  REQUIRED INT64 id;
  REQUIRED DOUBLE score;
  OPTIONAL BYTE_ARRAY name (UTF8);
  REQUIRED BOOLEAN ok;
  REQUIRED INT32 day (DATE);
  REQUIRED INT64 at (TIMESTAMP(MICROS,true));
  OPTIONAL BYTE_ARRAY raw;
}";

#[test]
fn parquet_schema_and_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("typed.parquet");
    let noon = 1_704_112_496_000_000_i64;
    write(
        &path,
        TYPED,
        Compression::UNCOMPRESSED,
        vec![vec![
            col(Leaf::I64(vec![42, -7, 0])),
            col(Leaf::F64(vec![1.5, 0.25, -3.75])),
            levels(text(&["alpha", "gamma"]), &[1, 0, 1], None),
            col(Leaf::Bool(vec![true, false, true])),
            col(Leaf::I32(vec![19_723, 0, 19_754])),
            col(Leaf::I64(vec![noon, 0, noon + 500_000])),
            levels(
                Leaf::Bytes(vec![vec![0xde, 0xad, 0xbe, 0xef], vec![0xab; 70]]),
                &[1, 1, 0],
                None,
            ),
        ]],
    );

    let mut t = open(&path);
    let info = t.info();
    assert_eq!(info.format, Format::Parquet);
    assert_eq!(info.rows, 3, "rows come from the metadata");
    assert!(!info.counting, "a parquet table never counts");
    let names: Vec<&str> = info.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["id", "score", "name", "ok", "day", "at", "raw"]);
    let kinds: Vec<ColumnType> = info.columns.iter().map(|c| c.kind).collect();
    use ColumnType::*;
    assert_eq!(kinds, [Number, Number, Text, Bool, Date, Date, Text]);

    let rows = t.rows(0, 10).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0][..3], [s("42"), s("1.5"), s("alpha")]);
    assert_eq!(rows[1][..3], [s("-7"), s("0.25"), None]);
    assert_eq!(rows[2][..3], [s("0"), s("-3.75"), s("gamma")]);
    for (row, want) in rows.iter().zip(["true", "false", "true"]) {
        let got = row[3].as_deref().expect("a boolean");
        assert!(got.eq_ignore_ascii_case(want), "boolean {got}");
    }
    assert_eq!(rows[0][4], s("2024-01-01"));
    assert_eq!(rows[1][4], s("1970-01-01"));
    assert_eq!(rows[2][4], s("2024-02-01"));
    assert_eq!(rows[0][5], s("2024-01-01 12:34:56"));
    assert_eq!(rows[1][5], s("1970-01-01 00:00:00"));
    let fraction = rows[2][5].as_deref().unwrap();
    assert!(
        fraction.starts_with("2024-01-01 12:34:56.5"),
        "fractions shown: {fraction}"
    );

    let raw: Vec<Option<String>> = rows
        .iter()
        .map(|r| r[6].as_ref().map(|v| v.to_ascii_lowercase()))
        .collect();
    assert_eq!(raw[0], s("0xdeadbeef"));
    assert_eq!(raw[1], Some(format!("0x{}…", "ab".repeat(64))));
    assert_eq!(raw[2], None);

    let misnamed = dir.path().join("looks-like.csv");
    std::fs::copy(&path, &misnamed).unwrap();
    let mut t = open(&misnamed);
    assert_eq!(t.info().format, Format::Parquet, "found by its magic");
    assert_eq!(t.rows(0, 1).unwrap()[0][0], s("42"));
}

const PLAIN: &str = "message t {
  REQUIRED INT64 id;
  OPTIONAL BYTE_ARRAY name (UTF8);
  REQUIRED DOUBLE score;
}";

fn plain_group(from: i64, n: i64) -> Vec<Col> {
    let ids: Vec<i64> = (from..from + n).collect();
    let names: Vec<String> = ids
        .iter()
        .filter(|i| *i % 3 != 0)
        .map(|i| format!("row {i}"))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let def: Vec<i16> = ids.iter().map(|i| i16::from(*i % 3 != 0)).collect();
    vec![
        col(Leaf::I64(ids.clone())),
        levels(text(&names), &def, None),
        col(Leaf::F64(ids.iter().map(|i| *i as f64 / 4.0).collect())),
    ]
}

fn all_rows(path: &Path) -> Vec<Row> {
    let mut t = open(path);
    let n = t.info().rows;
    let mut out = Vec::new();
    while (out.len() as u64) < n {
        let page = t.rows(out.len() as u64, 500).unwrap();
        assert!(!page.is_empty(), "{} ended early", path.display());
        out.extend(page);
    }
    out
}

#[test]
fn parquet_codecs() {
    let dir = tempfile::tempdir().unwrap();
    let codecs = [
        ("uncompressed", Compression::UNCOMPRESSED),
        ("snappy", Compression::SNAPPY),
        ("zstd", Compression::ZSTD(ZstdLevel::default())),
        ("gzip", Compression::GZIP(GzipLevel::default())),
        ("lz4", Compression::LZ4_RAW),
    ];
    let mut read = Vec::new();
    for (name, codec) in codecs {
        let path = dir.path().join(format!("{name}.parquet"));
        write(
            &path,
            PLAIN,
            codec,
            vec![plain_group(0, 40), plain_group(40, 20)],
        );
        read.push((name, all_rows(&path)));
    }
    let (_, first) = &read[0];
    assert_eq!(first.len(), 60);
    assert_eq!(first[1], vec![s("1"), s("row 1"), s("0.25")]);
    assert_eq!(first[3][1], None);
    for (name, rows) in &read[1..] {
        assert_eq!(rows, first, "{name} reads like the uncompressed file");
    }

    let fixtures: Vec<Vec<Row>> = ["snappy", "zstd", "gzip", "lz4"]
        .iter()
        .map(|c| all_rows(&fixture(&format!("epsilon-{c}.parquet"))))
        .collect();
    assert_eq!(fixtures[0].len(), 30);
    for rows in &fixtures[1..] {
        assert_eq!(rows, &fixtures[0]);
    }
}

#[test]
fn brotli_is_refused() {
    match Table::open(&fixture("epsilon-brotli.parquet")) {
        Ok(_) => panic!("a brotli file opened"),
        Err(e) => {
            assert_eq!(e, TableError::UnsupportedCodec);
            assert_eq!(e.message(), "This compression is not supported here");
        }
    }
}

#[test]
fn nested_values_as_json() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested.parquet");
    let schema = "message t {
      REQUIRED INT64 id;
      OPTIONAL group nums (LIST) { REPEATED group list { OPTIONAL INT64 element; } }
      OPTIONAL group pair { OPTIONAL INT64 a; OPTIONAL BYTE_ARRAY b (UTF8); }
    }";
    write(
        &path,
        schema,
        Compression::SNAPPY,
        vec![vec![
            col(Leaf::I64(vec![1, 2])),
            levels(Leaf::I64(vec![1, 2, 3]), &[3, 3, 3], Some(&[0, 1, 0])),
            levels(Leaf::I64(vec![1, 2]), &[2, 2], None),
            levels(text(&["x", "y"]), &[2, 2], None),
        ]],
    );

    let mut t = open(&path);
    let kinds: Vec<ColumnType> = t.info().columns.iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        [ColumnType::Number, ColumnType::Mixed, ColumnType::Mixed]
    );
    let rows = t.rows(0, 10).unwrap();
    assert_eq!(rows[0], vec![s("1"), s("[1,2]"), s(r#"{"a":1,"b":"x"}"#)]);
    assert_eq!(rows[1], vec![s("2"), s("[3]"), s(r#"{"a":2,"b":"y"}"#)]);
}

#[test]
fn parquet_pages_across_row_groups() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("groups.parquet");
    write(
        &path,
        PLAIN,
        Compression::SNAPPY,
        vec![
            plain_group(0, 1_000),
            plain_group(1_000, 1_000),
            plain_group(2_000, 1_000),
        ],
    );

    let mut t = open(&path);
    assert_eq!(t.info().rows, 3_000);
    let ids = |rows: Vec<Row>| -> Vec<String> {
        rows.into_iter().map(|r| r[0].clone().unwrap()).collect()
    };
    assert_eq!(ids(t.rows(999, 3).unwrap()), ["999", "1000", "1001"]);
    assert_eq!(ids(t.rows(1_999, 2).unwrap()), ["1999", "2000"]);
    assert_eq!(ids(t.rows(0, 2).unwrap()), ["0", "1"]);
    assert_eq!(ids(t.rows(2_998, 10).unwrap()), ["2998", "2999"]);
    assert!(t.rows(3_000, 10).unwrap().is_empty());
    let row = &t.rows(1_001, 1).unwrap()[0];
    assert_eq!(row, &vec![s("1001"), s("row 1001"), s("250.25")]);
}
