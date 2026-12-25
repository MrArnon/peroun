use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use peroun_tables::{ColumnType, Format, Row, Table, column_name, sniff_delimiter};

const BIG_ROWS: u64 = 1_000_000;

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn row(values: &[&str]) -> Row {
    values
        .iter()
        .map(|v| (!v.is_empty()).then(|| (*v).to_string()))
        .collect()
}

fn names(table: &Table) -> Vec<String> {
    table.info().columns.into_iter().map(|c| c.name).collect()
}

fn open_counted(path: &Path) -> Table {
    let table = Table::open(path).unwrap();
    table.wait_counted();
    table
}

fn big_value(i: u64, breaks: bool) -> String {
    if breaks && i % 7 == 3 {
        format!("fake\nline {i}")
    } else {
        format!("fake-{i}")
    }
}

fn big_file(dir: &Path, breaks: bool) -> PathBuf {
    let path = dir.join("big.csv");
    let mut out = BufWriter::new(File::create(&path).unwrap());
    out.write_all(b"id,value\n").unwrap();
    for i in 0..BIG_ROWS {
        let value = big_value(i, breaks);
        if value.contains('\n') {
            writeln!(out, "{i},\"{value}\"").unwrap();
        } else {
            writeln!(out, "{i},{value}").unwrap();
        }
    }
    out.flush().unwrap();
    path
}

fn big_row(i: u64, breaks: bool) -> Row {
    vec![Some(i.to_string()), Some(big_value(i, breaks))]
}

#[test]
fn sniffs_comma_tab_semicolon_and_pipe() {
    assert_eq!(sniff_delimiter(b"a,b,c\n1,2,3\n4,5,6\n", false), ',');
    assert_eq!(sniff_delimiter(b"a\tb\tc\n1\t2\t3\n4\t5\t6\n", false), '\t');
    assert_eq!(sniff_delimiter(b"a;b;c\n1;2;3\n4;5;6\n", false), ';');
    assert_eq!(sniff_delimiter(b"a|b|c\n1|2|3\n4|5|6\n", false), '|');
    let quoted = b"\"x,y,z\";b\n\"1,2,3\";4\n\"p,q,r\";5\n";
    assert_eq!(sniff_delimiter(quoted, false), ';');
    let quoted = b"\"x;y\"|b\n\"1;2\"|4\n\"p;q\"|5\n";
    assert_eq!(sniff_delimiter(quoted, false), '|');

    let dir = tempfile::tempdir().unwrap();
    let semi = open_counted(&write(dir.path(), "semi.csv", b"a;b\nc;d\n"));
    assert_eq!(semi.info().delimiter, Some(';'));
    assert_eq!(semi.info().format, Format::Csv);
    let tabs = open_counted(&write(dir.path(), "tabs.csv", b"a\tb\nc\td\n"));
    assert_eq!(tabs.info().delimiter, Some('\t'));
    assert_eq!(tabs.info().format, Format::Tsv);
}

#[test]
fn extension_breaks_ties() {
    let sample = b"alpha\nbeta\ngamma\n";
    assert_eq!(sniff_delimiter(sample, true), '\t');
    assert_eq!(sniff_delimiter(sample, false), ',');

    let dir = tempfile::tempdir().unwrap();
    let tsv = open_counted(&write(dir.path(), "alpha.tsv", sample));
    assert_eq!(tsv.info().delimiter, Some('\t'));
    assert_eq!(tsv.info().format, Format::Tsv);
    let csv = open_counted(&write(dir.path(), "alpha.csv", sample));
    assert_eq!(csv.info().delimiter, Some(','));
    assert_eq!(csv.info().format, Format::Csv);
    let tab = open_counted(&write(dir.path(), "alpha.tab", sample));
    assert_eq!(tab.info().delimiter, Some('\t'));
}

#[test]
fn quoted_fields_hold_delimiters_and_breaks() {
    let dir = tempfile::tempdir().unwrap();
    let text = "id,text\n1,\"a,b\"\n2,\"say \"\"hi\"\"\"\n3,\"line one\r\nline two\"\n4,plain\n";
    let mut table = open_counted(&write(dir.path(), "quoted.csv", text.as_bytes()));
    assert!(table.info().header);
    assert_eq!(names(&table), ["id", "text"]);
    assert_eq!(table.info().rows, 4);
    assert_eq!(
        table.rows(0, 10).unwrap(),
        vec![
            row(&["1", "a,b"]),
            row(&["2", "say \"hi\""]),
            row(&["3", "line one\r\nline two"]),
            row(&["4", "plain"]),
        ]
    );
}

#[test]
fn encodings() {
    let text = "name\ncafé\n";
    let mut utf8_bom = vec![0xEF, 0xBB, 0xBF];
    utf8_bom.extend_from_slice(text.as_bytes());
    let mut utf16_le = vec![0xFF, 0xFE];
    let mut utf16_be = vec![0xFE, 0xFF];
    for unit in text.encode_utf16() {
        utf16_le.extend_from_slice(&unit.to_le_bytes());
        utf16_be.extend_from_slice(&unit.to_be_bytes());
    }
    let cases: [(&str, &[u8], &str); 5] = [
        ("plain.csv", text.as_bytes(), "UTF-8"),
        ("bom.csv", &utf8_bom, "UTF-8"),
        ("le.csv", &utf16_le, "UTF-16"),
        ("be.csv", &utf16_be, "UTF-16"),
        ("legacy.csv", b"name\ncaf\xe9\n", "Windows-1252"),
    ];
    let dir = tempfile::tempdir().unwrap();
    for (name, bytes, encoding) in cases {
        let mut table = open_counted(&write(dir.path(), name, bytes));
        assert_eq!(table.info().encoding, Some(encoding), "{name}");
        assert_eq!(names(&table), ["name"], "{name}");
        assert_eq!(table.rows(0, 10).unwrap(), vec![row(&["café"])], "{name}");
    }
}

#[test]
fn ragged_rows_are_padded() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = open_counted(&write(dir.path(), "ragged.csv", b"1,2,3\n4\n5,6,7,8,9\n"));
    assert!(!table.info().header);
    assert_eq!(names(&table), ["A", "B", "C", "D", "E"]);
    assert_eq!(table.info().rows, 3);
    assert_eq!(
        table.rows(0, 10).unwrap(),
        vec![
            row(&["1", "2", "3", "", ""]),
            row(&["4", "", "", "", ""]),
            row(&["5", "6", "7", "8", "9"]),
        ]
    );
}

#[test]
fn header_guess() {
    let dir = tempfile::tempdir().unwrap();
    let cases: [(&str, &[u8], bool); 5] = [
        ("named.csv", b"name,age\n1,2\n3,4\n", true),
        ("numbers.csv", b"1,2\n3,4\n5,6\n", false),
        ("twins.csv", b"a,a\n1,2\n3,4\n", false),
        ("gap.csv", b",b\n1,2\n3,4\n", false),
        ("truth.csv", b"true,b\n1,2\n3,4\n", false),
    ];
    for (name, bytes, header) in cases {
        let table = open_counted(&write(dir.path(), name, bytes));
        assert_eq!(table.info().header, header, "{name}");
        assert_eq!(table.info().rows, if header { 2 } else { 3 }, "{name}");
    }
    let named = open_counted(&write(dir.path(), "named.csv", b"name,age\n1,2\n3,4\n"));
    assert_eq!(names(&named), ["name", "age"]);

    let typed = b"name,day,ok,n\nalpha,2026-12-26,true,1.5\nbeta,2026-12-27,FALSE,-2e3\n\
                  gamma,2026-12-28,True,\n";
    let table = open_counted(&write(dir.path(), "typed.csv", typed));
    let kinds: Vec<ColumnType> = table.info().columns.iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        [
            ColumnType::Text,
            ColumnType::Date,
            ColumnType::Bool,
            ColumnType::Number
        ]
    );
}

#[test]
fn header_switch() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = open_counted(&write(dir.path(), "named.csv", b"name,age\n1,2\n3,4\n"));
    assert!(table.info().header);

    table.set_header(false).unwrap();
    table.wait_counted();
    assert!(!table.info().header);
    assert_eq!(names(&table), ["A", "B"]);
    assert_eq!(table.info().rows, 3);
    assert_eq!(
        table.rows(0, 10).unwrap(),
        vec![row(&["name", "age"]), row(&["1", "2"]), row(&["3", "4"])]
    );

    table.set_header(true).unwrap();
    table.wait_counted();
    assert!(table.info().header);
    assert_eq!(names(&table), ["name", "age"]);
    assert_eq!(table.info().rows, 2);
    assert_eq!(
        table.rows(0, 10).unwrap(),
        vec![row(&["1", "2"]), row(&["3", "4"])]
    );

    assert_eq!(column_name(0), "A");
    assert_eq!(column_name(25), "Z");
    assert_eq!(column_name(26), "AA");
    assert_eq!(column_name(27), "AB");
    assert_eq!(column_name(53), "BB");
    assert_eq!(column_name(701), "ZZ");
    assert_eq!(column_name(702), "AAA");
}

#[test]
fn pages_while_counting() {
    let dir = tempfile::tempdir().unwrap();
    let path = big_file(dir.path(), false);
    let started = Instant::now();
    let mut table = Table::open(&path).unwrap();
    assert!(table.info().counting);
    assert!(started.elapsed() < Duration::from_secs(5));
    let first: Vec<Row> = (0..10).map(|i| big_row(i, false)).collect();
    assert_eq!(table.rows(0, 10).unwrap(), first);
    let middle: Vec<Row> = (500_000..500_003).map(|i| big_row(i, false)).collect();
    assert_eq!(table.rows(500_000, 3).unwrap(), middle);

    table.wait_counted();
    let info = table.info();
    assert!(!info.counting);
    assert_eq!(info.rows, BIG_ROWS);
    assert_eq!(names(&table), ["id", "value"]);
}

#[test]
fn random_pages_after_counting() {
    let dir = tempfile::tempdir().unwrap();
    let path = big_file(dir.path(), true);
    let mut table = open_counted(&path);
    assert_eq!(table.info().rows, BIG_ROWS);

    let mut offsets = vec![0, 1, 255, 256, 257, 511, 512, 65_535, 999_744, 999_999];
    let mut state: u64 = 0x5EED_FA6E;
    for _ in 0..40 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        offsets.push((state >> 33) % BIG_ROWS);
    }
    for offset in offsets {
        let want: Vec<Row> = (offset..(offset + 3).min(BIG_ROWS))
            .map(|i| big_row(i, true))
            .collect();
        assert_eq!(table.rows(offset, 3).unwrap(), want, "offset {offset}");
    }

    assert!(table.rows(BIG_ROWS, 10).unwrap().is_empty());
    assert!(table.rows(BIG_ROWS + 5, 10).unwrap().is_empty());
    let tail = table.rows(999_995, 10).unwrap();
    assert_eq!(
        tail,
        (999_995..BIG_ROWS)
            .map(|i| big_row(i, true))
            .collect::<Vec<_>>()
    );

    let page = table.rows(1_000, 2_000).unwrap();
    assert_eq!(page.len(), 500);
    assert_eq!(page[0], big_row(1_000, true));
    assert_eq!(page[499], big_row(1_499, true));
}

#[test]
fn crlf_rows() {
    let dir = tempfile::tempdir().unwrap();
    let lf = b"a,b\n1,2\n3,\"x\ny\"\n5,6";
    let crlf = b"a,b\r\n1,2\r\n3,\"x\ny\"\r\n5,6";
    let mut lf_table = open_counted(&write(dir.path(), "lf.csv", lf));
    let mut crlf_table = open_counted(&write(dir.path(), "crlf.csv", crlf));
    let want = vec![row(&["1", "2"]), row(&["3", "x\ny"]), row(&["5", "6"])];
    assert_eq!(lf_table.rows(0, 10).unwrap(), want);
    assert_eq!(crlf_table.rows(0, 10).unwrap(), want);
    assert_eq!(names(&lf_table), names(&crlf_table));
    assert_eq!(lf_table.info().rows, 3);
    assert_eq!(crlf_table.info().rows, 3);
}

#[test]
fn empty_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = Table::open(&write(dir.path(), "empty.csv", b"")).unwrap();
    table.wait_counted();
    let info = table.info();
    assert!(info.columns.is_empty());
    assert_eq!(info.rows, 0);
    assert!(!info.counting);
    assert!(table.rows(0, 10).unwrap().is_empty());
}
