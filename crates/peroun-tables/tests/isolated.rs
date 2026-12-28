#![cfg(feature = "reader")]

use std::fs;
use std::path::{Path, PathBuf};

use peroun_tables::{ColumnType, Format, IsolatedFormat, Row, Table, TableError};

const HEADER: [&str; 4] = ["name", "amount", "day", "flag"];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers-4b/tables")
        .join(name)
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

fn alpha() -> Vec<Row> {
    vec![
        row(&["fake-one", "12.5", "2026-01-02", "TRUE"]),
        row(&["fake-two", "-3", "2026-02-03", "FALSE"]),
        row(&["fake-three", "1000000", "2026-03-04", "TRUE"]),
    ]
}

fn open(dir: &Path, name: &str, format: IsolatedFormat) -> Result<Table, TableError> {
    let path = dir.join(name);
    fs::copy(fixture(name), &path).unwrap();
    Table::open_isolated(&path, dir, format)
}

fn reads_like_a_workbook(name: &str, format: IsolatedFormat, expected: Format, extra: &[Row]) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = fs::canonicalize(tmp.path()).unwrap();
    let mut table = open(&dir, name, format).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let info = table.info();
    assert_eq!(info.format, expected, "{name}");
    assert!(info.isolated, "{name}");
    assert_eq!(info.sheets, ["alpha", "beta"], "{name}");
    assert_eq!(info.sheet, 0, "{name}");
    assert!(info.header, "{name}: the first row is the header");
    assert_eq!(names(&table), HEADER, "{name}");
    let mut rows = alpha();
    rows.extend_from_slice(extra);
    assert_eq!(info.rows, rows.len() as u64, "{name}");
    assert_eq!(table.rows(0, 10).unwrap(), rows, "{name}");
    assert_eq!(table.info().columns[2].kind, ColumnType::Date, "{name}");
    assert_eq!(table.info().columns[3].kind, ColumnType::Bool, "{name}");

    table.select_sheet(1).unwrap();
    assert_eq!(table.info().sheet, 1, "{name}");
    assert_eq!(names(&table), ["only", "text"], "{name}");
    assert_eq!(table.rows(0, 10).unwrap(), vec![row(&["x", "y"])], "{name}");

    table.select_sheet(0).unwrap();
    table.set_header(false).unwrap();
    assert!(!table.info().header, "{name}");
    assert_eq!(table.info().rows, rows.len() as u64 + 1, "{name}");
    assert_eq!(
        table.rows(0, 2).unwrap(),
        vec![row(&HEADER), rows[0].clone()],
        "{name}"
    );
    assert!(table.info().isolated, "{name}");
}

#[test]
fn xls_xlsb_ods_open_isolated() {
    reads_like_a_workbook("phi.xls", IsolatedFormat::Xls, Format::Xls, &[]);
    let error_row = row(&["error row", "#DIV/0!", "", ""]);
    reads_like_a_workbook("phi.xlsb", IsolatedFormat::Xlsb, Format::Xlsb, &[error_row]);
    reads_like_a_workbook("phi.ods", IsolatedFormat::Ods, Format::Ods, &[]);

    let tmp = tempfile::tempdir().unwrap();
    let dir = fs::canonicalize(tmp.path()).unwrap();
    let wrong = open(&dir, "phi.ods", IsolatedFormat::Xls).map(drop);
    assert!(wrong.is_err(), "an .ods read as .xls opens");
}
