use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use peroun_tables::{Format, SHARED_STRINGS_MAX, SHEET_MAX_CELLS, Table, TableError};
use rust_xlsxwriter::Workbook;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

const SHEET_TOO_LARGE: &str = "This sheet is too large to show here";
const FILE_TOO_LARGE: &str = "This file is too large to show here";
const PAGE_BYTES: usize = 64 * 1024 * 1024;
const MAIN_NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const DOC_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn zip(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, data) in parts {
        writer.start_file(*name, options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// A workbook of one sheet "Fake" holding `cells` as inline strings, and `shared` as its
/// shared-strings part.
fn workbook(dimension: Option<&str>, cells: &[&str], shared: Option<&str>) -> Vec<u8> {
    let rels = format!(
        r#"<Relationships xmlns="{REL_NS}"><Relationship Id="rId1" Type="{DOC_REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
    );
    let book = format!(
        r#"<workbook xmlns="{MAIN_NS}" xmlns:r="{DOC_REL}"><sheets><sheet name="Fake" sheetId="1" r:id="rId1"/></sheets></workbook>"#
    );
    let book_rels = format!(
        r#"<Relationships xmlns="{REL_NS}"><Relationship Id="rId1" Type="{DOC_REL}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{DOC_REL}/sharedStrings" Target="sharedStrings.xml"/></Relationships>"#
    );
    let dimension = dimension
        .map(|d| format!(r#"<dimension ref="{d}"/>"#))
        .unwrap_or_default();
    let cells: String = cells
        .iter()
        .map(|at| {
            let row: String = at.chars().filter(char::is_ascii_digit).collect();
            format!(r#"<row r="{row}"><c r="{at}" t="inlineStr"><is><t>fake</t></is></c></row>"#)
        })
        .collect();
    let sheet = format!(
        r#"<worksheet xmlns="{MAIN_NS}">{dimension}<sheetData>{cells}</sheetData></worksheet>"#
    );
    let mut parts: Vec<(&str, &[u8])> = vec![
        ("_rels/.rels", rels.as_bytes()),
        ("xl/workbook.xml", book.as_bytes()),
        ("xl/_rels/workbook.xml.rels", book_rels.as_bytes()),
        ("xl/worksheets/sheet1.xml", sheet.as_bytes()),
    ];
    if let Some(shared) = shared {
        parts.push(("xl/sharedStrings.xml", shared.as_bytes()));
    }
    zip(&parts)
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn refused(result: Result<Table, TableError>) -> TableError {
    match result {
        Ok(_) => panic!("the file opened"),
        Err(error) => error,
    }
}

#[test]
fn a_sheet_spanning_past_the_cell_bound_is_refused_whatever_its_dimension() {
    let dir = tempfile::tempdir().unwrap();
    for (name, dimension) in [("none.xlsx", None), ("lying.xlsx", Some("A1"))] {
        let bytes = workbook(dimension, &["A1", "XFD1048576"], None);
        assert!(bytes.len() < 4096);
        let error = refused(Table::open(&write(dir.path(), name, &bytes)));
        assert_eq!(error, TableError::TooLarge(SHEET_TOO_LARGE), "{name}");
    }
    let bytes = workbook(None, &["A1", "J3"], None);
    let path = write(dir.path(), "small.xlsx", &bytes);
    assert!(matches!(
        refused(Table::open_with_limits(&path, 29)),
        TableError::TooLarge(_)
    ));
    assert_eq!(Table::open_with_limits(&path, 30).unwrap().info().rows, 3);
}

#[test]
fn a_wide_sheet_answers_pages_within_the_page_budget() {
    let rows = 600_u64;
    assert!(rows * 16_384 <= SHEET_MAX_CELLS);
    let dir = tempfile::tempdir().unwrap();
    let path = write(
        dir.path(),
        "wide.xlsx",
        &workbook(None, &["A1", "XFD600"], None),
    );
    let mut table = Table::open(&path).unwrap();
    assert_eq!(table.info().rows, rows);
    let page = table.rows(0, 500).unwrap();
    assert!(!page.is_empty());
    assert!(page.len() * 16_384 * size_of::<Option<String>>() <= PAGE_BYTES);
    let mut seen = 0;
    while seen < rows {
        let page = table.rows(seen, 500).unwrap();
        assert!(!page.is_empty());
        seen += page.len() as u64;
    }
    assert_eq!(table.find("fake", None, true).unwrap(), Some((599, 16_383)));
    table.sort(Some(0), false).unwrap();
    let sorted = table.rows(0, 500).unwrap();
    assert!(!sorted.is_empty());
    assert!(sorted.len() * 16_384 * size_of::<Option<String>>() <= PAGE_BYTES);
    assert_eq!(table.rows(599, 500).unwrap().len(), 1);
}

fn items(n: u64) -> String {
    let mut xml = format!(r#"<sst xmlns="{MAIN_NS}">"#);
    for _ in 0..n {
        xml.push_str("<si/>");
    }
    xml.push_str("</sst>");
    xml
}

#[test]
fn shared_strings_past_the_item_bound_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let many = workbook(None, &["A1"], Some(&items(SHARED_STRINGS_MAX + 1)));
    assert!(many.len() < 1024 * 1024, "{} bytes", many.len());
    let path = write(dir.path(), "many.xlsx", &many);
    assert_eq!(
        refused(Table::open(&path)),
        TableError::TooLarge(FILE_TOO_LARGE)
    );
    let few = workbook(None, &["A1"], Some(&items(1_000)));
    assert!(Table::open(&write(dir.path(), "few.xlsx", &few)).is_ok());
}

#[test]
fn a_workbook_is_read_by_its_parts_whatever_its_name() {
    let dir = tempfile::tempdir().unwrap();
    let mut book = Workbook::new();
    book.add_worksheet().write_string(0, 0, "fake").unwrap();
    let bytes = book.save_to_buffer().unwrap();
    for name in ["report.xls", "data.zip", "plain.xlsx"] {
        let table = Table::open(&write(dir.path(), name, &bytes)).unwrap();
        assert_eq!(table.info().format, Format::Xlsx, "{name}");
    }
    let table = Table::open(&write(dir.path(), "macro.xlsm", &bytes)).unwrap();
    assert_eq!(table.info().format, Format::Xlsm);

    let binary = zip(&[
        ("xl/workbook.bin", b"fake"),
        ("docProps/app.xml", b"<fake/>"),
    ]);
    let ods = zip(&[
        (
            "mimetype",
            b"application/vnd.oasis.opendocument.spreadsheet",
        ),
        ("content.xml", b"<fake/>"),
    ]);
    for (name, bytes) in [
        ("binary.xlsb", &binary),
        ("binary.xlsx", &binary),
        ("sheet.ods", &ods),
        ("sheet.zip", &ods),
    ] {
        let error = refused(Table::open(&write(dir.path(), name, bytes)));
        assert_eq!(error, TableError::Unsupported, "{name}");
    }
}
