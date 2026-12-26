use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use peroun_tables::{
    Format, Row, Table, TableError, ZIP_MAX_ENTRIES, ZIP_MAX_RATIO, ZIP_MAX_UNPACKED,
    ZIP_RATIO_FLOOR,
};
use rust_xlsxwriter::{Format as CellFormat, Formula, Workbook};

const BOUNDED_CHILD: &str = "PEROUN_TABLES_BOUNDED_CHILD";
const SHEET_TOO_LARGE: &str = "This sheet is too large to show here";
const FILE_TOO_LARGE: &str = "This file is too large to show here";
const MIB: u64 = 1024 * 1024;

fn row(values: &[&str]) -> Row {
    values
        .iter()
        .map(|v| (!v.is_empty()).then(|| (*v).to_string()))
        .collect()
}

fn names(table: &Table) -> Vec<String> {
    table.info().columns.into_iter().map(|c| c.name).collect()
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn refused(result: Result<Table, TableError>) -> TableError {
    match result {
        Ok(_) => panic!("the file opened"),
        Err(error) => error,
    }
}

fn too_large(result: Result<Table, TableError>) -> &'static str {
    match refused(result) {
        TableError::TooLarge(message) => message,
        other => panic!("expected TooLarge, got {other:?}"),
    }
}

// On Linux the body runs in a child limited to 1 GiB of address space, so an unbounded
// allocation fails there instead of passing by luck.
fn bounded(name: &str, body: fn()) {
    let started = Instant::now();
    if cfg!(target_os = "linux") && std::env::var_os(BOUNDED_CHILD).is_none() {
        let out = Command::new("sh")
            .arg("-c")
            .arg(r#"ulimit -v 1048576 && exec "$0" "$1" --exact --nocapture --test-threads=1"#)
            .arg(std::env::current_exe().unwrap())
            .arg(name)
            .env(BOUNDED_CHILD, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success(),
            "{name} failed under the limit:\n{stdout}\n{stderr}"
        );
        assert!(
            stdout.contains("1 passed"),
            "{name} did not run:\n{stdout}\n{stderr}"
        );
    } else {
        body();
    }
    let elapsed = started.elapsed();
    assert!(elapsed < Duration::from_secs(10), "{name} took {elapsed:?}");
}

#[test]
fn xlsx_sheets_and_values() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("values.xlsx");
    let mut workbook = Workbook::new();
    let alpha = workbook.add_worksheet();
    alpha.set_name("Alpha").unwrap();
    for (col, name) in ["label", "count", "ratio", "flag"].into_iter().enumerate() {
        alpha.write_string(0, col as u16, name).unwrap();
    }
    alpha.write_string(1, 0, "first").unwrap();
    alpha.write_number(1, 1, 42).unwrap();
    alpha.write_number(1, 2, 0.1).unwrap();
    alpha.write_boolean(1, 3, true).unwrap();
    alpha.write_string(2, 0, "second").unwrap();
    alpha.write_number(2, 1, -7).unwrap();
    alpha.write_number(2, 2, 1234.5).unwrap();
    alpha.write_boolean(2, 3, false).unwrap();
    let beta = workbook.add_worksheet();
    beta.set_name("Beta").unwrap();
    beta.write_string(0, 0, "only").unwrap();
    beta.write_string(1, 0, "beta value").unwrap();
    workbook.save(&path).unwrap();

    let mut table = Table::open(&path).unwrap();
    let info = table.info();
    assert_eq!(info.format, Format::Xlsx);
    assert_eq!(info.sheets, ["Alpha", "Beta"]);
    assert_eq!(info.sheet, 0);
    assert!(info.header);
    assert!(!info.counting);
    assert_eq!(info.rows, 2);
    assert_eq!(names(&table), ["label", "count", "ratio", "flag"]);
    let alpha_rows = vec![
        row(&["first", "42", "0.1", "TRUE"]),
        row(&["second", "-7", "1234.5", "FALSE"]),
    ];
    assert_eq!(table.rows(0, 10).unwrap(), alpha_rows);

    table.select_sheet(1).unwrap();
    assert_eq!(table.info().sheet, 1);
    assert_eq!(names(&table), ["only"]);
    assert_eq!(table.info().rows, 1);
    assert_eq!(table.rows(0, 10).unwrap(), vec![row(&["beta value"])]);

    table.select_sheet(0).unwrap();
    assert_eq!(table.rows(0, 10).unwrap(), alpha_rows);

    let macro_path = dir.path().join("values.xlsm");
    fs::copy(&path, &macro_path).unwrap();
    let mut macro_table = Table::open(&macro_path).unwrap();
    assert_eq!(macro_table.info().format, Format::Xlsm);
    assert_eq!(macro_table.rows(0, 10).unwrap(), alpha_rows);
}

#[test]
fn dates_errors_and_formulas() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dates.xlsx");
    let date = CellFormat::new().set_num_format("yyyy-mm-dd");
    let stamp = CellFormat::new().set_num_format("yyyy-mm-dd hh:mm:ss");
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    for (col, name) in ["day", "stamp", "broken", "missing", "sum"]
        .into_iter()
        .enumerate()
    {
        sheet.write_string(0, col as u16, name).unwrap();
    }
    // 46382 is 2026-12-26 in the 1900 date base; .75 is 18:00.
    sheet
        .write_number_with_format(1, 0, 46_382.0, &date)
        .unwrap();
    sheet
        .write_number_with_format(1, 1, 46_382.75, &stamp)
        .unwrap();
    sheet
        .write_formula(1, 2, Formula::new("=1/0").set_result("#DIV/0!"))
        .unwrap();
    sheet
        .write_formula(1, 3, Formula::new("=NA()").set_result("#N/A"))
        .unwrap();
    sheet
        .write_formula(1, 4, Formula::new("=1+2").set_result("3"))
        .unwrap();
    workbook.save(&path).unwrap();

    let mut table = Table::open(&path).unwrap();
    assert!(table.info().header);
    assert_eq!(
        table.rows(0, 10).unwrap(),
        vec![row(&[
            "2026-12-26",
            "2026-12-26 18:00:00",
            "#DIV/0!",
            "#N/A",
            "3"
        ])]
    );
}

#[test]
fn ods_sheet() {
    let dir = tempfile::tempdir().unwrap();
    let rows = [
        ods_row(&[
            ods_text("name"),
            ods_text("count"),
            ods_text("ratio"),
            ods_text("ok"),
        ]),
        ods_row(&[
            ods_text("alpha"),
            ods_number("3"),
            ods_number("0.25"),
            ods_true(),
        ]),
    ]
    .concat();
    let mut table = Table::open(&write(dir.path(), "plain.ods", &ods(&rows))).unwrap();
    let info = table.info();
    assert_eq!(info.format, Format::Ods);
    assert_eq!(info.sheets, ["Fake"]);
    assert!(info.header);
    assert_eq!(info.rows, 1);
    assert_eq!(names(&table), ["name", "count", "ratio", "ok"]);
    assert_eq!(
        table.rows(0, 10).unwrap(),
        vec![row(&["alpha", "3", "0.25", "TRUE"])]
    );
}

#[test]
fn sheet_cell_bound() {
    bounded("sheet_cell_bound", || {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("corners.xlsx");
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        sheet.write_string(0, 0, "fake").unwrap();
        sheet.write_string(1_048_575, 16_383, "fake").unwrap();
        workbook.save(&path).unwrap();
        assert_eq!(too_large(Table::open(&path)), SHEET_TOO_LARGE);
    });
}

#[test]
fn ods_repeat_bomb_is_refused() {
    bounded("ods_repeat_bomb_is_refused", || {
        let dir = tempfile::tempdir().unwrap();
        let cell = ods_number("1").replace(
            "<table:table-cell ",
            r#"<table:table-cell table:number-columns-repeated="10000" "#,
        );
        let rows = format!(
            r#"<table:table-row table:number-rows-repeated="1000000">{cell}</table:table-row>"#
        );
        let bytes = ods(&rows);
        assert!(bytes.len() < 3 * 1024);
        let path = write(dir.path(), "bomb.ods", &bytes);
        assert!(matches!(
            refused(Table::open(&path)),
            TableError::TooLarge(_)
        ));
    });
}

#[test]
fn ods_trailing_empty_repeats_open() {
    let dir = tempfile::tempdir().unwrap();
    let empty = r#"<table:table-cell table:number-columns-repeated="1022"/>"#;
    let mut rows: String = [("1", "2"), ("3", "4"), ("5", "6")]
        .into_iter()
        .map(|(a, b)| ods_row(&[ods_number(a), ods_number(b), empty.to_string()]))
        .collect();
    rows.push_str(concat!(
        r#"<table:table-row table:number-rows-repeated="1048570">"#,
        r#"<table:table-cell table:number-columns-repeated="1024"/></table:table-row>"#,
    ));
    let mut table = Table::open(&write(dir.path(), "trailing.ods", &ods(&rows))).unwrap();
    let info = table.info();
    assert!(!info.header);
    assert_eq!(info.rows, 3);
    assert_eq!(names(&table), ["A", "B"]);
    assert_eq!(
        table.rows(0, 10).unwrap(),
        vec![row(&["1", "2"]), row(&["3", "4"]), row(&["5", "6"])]
    );
}

// The checksum of the 300 MiB part is left at zero: a reader that stops where it must never
// reaches the end where it is checked.
fn bomb_workbook() -> Vec<u8> {
    let (packed, size) = shared_strings_bomb(300 * MIB);
    assert!(size > ZIP_MAX_UNPACKED);
    assert!(size / packed.len() as u64 > ZIP_MAX_RATIO);
    assert!((packed.len() as u64) < MIB);
    let sheet = sheet_xml(Some("A1:B2"), &base_rows());
    zip(&workbook_parts(
        stored("xl/worksheets/sheet1.xml", sheet.as_bytes()),
        deflated("xl/sharedStrings.xml", packed, 0, size),
    ))
}

fn small_workbook(sheet: &str) -> Vec<Part> {
    workbook_parts(
        stored("xl/worksheets/sheet1.xml", sheet.as_bytes()),
        stored("xl/sharedStrings.xml", shared_strings().as_bytes()),
    )
}

#[test]
fn zip_bombs_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "bomb.xlsx", &bomb_workbook());
    assert_eq!(too_large(Table::open(&path)), FILE_TOO_LARGE);

    let mut parts = small_workbook(&sheet_xml(Some("A1:B2"), &base_rows()));
    let mut n = 0;
    while parts.len() <= ZIP_MAX_ENTRIES {
        parts.push(stored(&format!("xl/media/fake-{n}.bin"), b"x"));
        n += 1;
    }
    assert_eq!(parts.len(), ZIP_MAX_ENTRIES + 1);
    let path = write(dir.path(), "crowded.xlsx", &zip(&parts));
    assert_eq!(too_large(Table::open(&path)), FILE_TOO_LARGE);
}

#[test]
fn lying_zip_headers_are_caught() {
    let dir = tempfile::tempdir().unwrap();
    let mut bytes = bomb_workbook();
    patch_declared_size(&mut bytes, "xl/sharedStrings.xml", 1024);
    let path = write(dir.path(), "lying.xlsx", &bytes);
    assert!(matches!(
        refused(Table::open(&path)),
        TableError::TooLarge(_)
    ));
}

#[test]
fn repetitive_small_parts_pass_the_ratio() {
    let dir = tempfile::tempdir().unwrap();
    let (packed, crc, size) = styled_sheet();
    assert!(size > 8_000_000 && size < ZIP_RATIO_FLOOR);
    assert!(size / packed.len() as u64 > ZIP_MAX_RATIO);
    let parts = workbook_parts(
        deflated("xl/worksheets/sheet1.xml", packed, crc, size),
        stored("xl/sharedStrings.xml", shared_strings().as_bytes()),
    );
    let mut table = Table::open(&write(dir.path(), "styled.xlsx", &zip(&parts))).unwrap();
    let first = table.rows(0, 3).unwrap();
    let values: Vec<_> = first
        .iter()
        .map(|r| r.iter().take(2).cloned().collect::<Vec<_>>())
        .collect();
    assert!(values.contains(&row(&["fake", "7"])), "{values:?}");
}

#[test]
fn sheet_without_dimension_is_counted() {
    let dir = tempfile::tempdir().unwrap();
    let rows: String = (1..=3)
        .map(|r| {
            let cells: String = ('A'..='J')
                .map(|c| format!(r#"<c r="{c}{r}"><v>{r}</v></c>"#))
                .collect();
            format!(r#"<row r="{r}">{cells}</row>"#)
        })
        .collect();
    let path = write(
        dir.path(),
        "undeclared.xlsx",
        &zip(&small_workbook(&sheet_xml(None, &rows))),
    );
    assert!(matches!(
        refused(Table::open_with_limits(&path, 20)),
        TableError::TooLarge(_)
    ));

    let mut table = Table::open_with_limits(&path, 1_000).unwrap();
    assert!(!table.info().header);
    assert_eq!(table.info().rows, 3);
    assert_eq!(table.info().columns.len(), 10);
    assert_eq!(table.rows(2, 1).unwrap(), vec![row(&["3"; 10])]);
    assert!(Table::open(&path).is_ok());
}

#[test]
fn xls_is_unsupported() {
    let dir = tempfile::tempdir().unwrap();
    let mut ole = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    ole.resize(4096, 0);
    ole[0x1C] = 0xFE;
    ole[0x1D] = 0xFF;
    let path = write(dir.path(), "alpha.xls", &ole);
    let error = refused(Table::open(&path));
    assert_eq!(error, TableError::Unsupported);
    assert_eq!(error.message(), "This table format is not supported here");
}

#[test]
fn malformed_files_fail_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let mut workbook = Workbook::new();
    workbook.add_worksheet().write_string(0, 0, "fake").unwrap();
    let whole = workbook.save_to_buffer().unwrap();
    let truncated = &whole[..whole.len() / 2];

    let not_a_workbook = zip(&[stored("notes.txt", b"fake notes, not a workbook")]);

    let mut state: u64 = 0xFA6E_5EED;
    let random: Vec<u8> = (0..4096)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 56) as u8
        })
        .collect();

    let cases: [(&str, &[u8]); 4] = [
        ("truncated.xlsx", truncated),
        ("notes.xlsx", &not_a_workbook),
        ("random.xlsx", &random),
        ("random.ods", &random),
    ];
    for (name, bytes) in cases {
        let error = refused(Table::open(&write(dir.path(), name, bytes)));
        assert_eq!(error, TableError::Unreadable, "{name}");
        assert_eq!(error.message(), "The file could not be read", "{name}");
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 == 1 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    let mut crc = !0u32;
    for &byte in data {
        crc = table[((crc ^ u32::from(byte)) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    fn put(&mut self, value: u64, count: u32) {
        self.acc |= value << self.n;
        self.n += count;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    // Huffman codes go out most significant bit first.
    fn code(&mut self, code: u64, len: u32) {
        for i in (0..len).rev() {
            self.put((code >> i) & 1, 1);
        }
    }

    fn align(&mut self) {
        if self.n > 0 {
            self.put(0, 8 - self.n);
        }
    }

    fn zeros(&mut self, mut n: u32) {
        while n > 0 {
            if n >= 11 {
                let run = n.min(138);
                self.code(0b11, 2);
                self.put(u64::from(run - 11), 7);
                n -= run;
            } else if n >= 3 {
                self.code(0b10, 2);
                self.put(u64::from(n - 3), 3);
                n = 0;
            } else {
                self.code(0b00, 2);
                n -= 1;
            }
        }
    }
}

const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

// A raw deflate stream built from stored blocks and runs of 258-byte matches.
#[derive(Default)]
struct Deflate {
    bits: Bits,
    len: u64,
}

impl Deflate {
    fn stored(&mut self, data: &[u8]) {
        for chunk in data.chunks(65_535) {
            self.bits.put(0, 3);
            self.bits.align();
            let len = chunk.len() as u16;
            self.bits.out.extend_from_slice(&len.to_le_bytes());
            self.bits.out.extend_from_slice(&(!len).to_le_bytes());
            self.bits.out.extend_from_slice(chunk);
        }
        self.len += data.len() as u64;
    }

    fn repeat(&mut self, distance: u16, matches: u64) {
        let code = DIST_BASE.iter().rposition(|&b| b <= distance).unwrap();
        let (base, extra) = (DIST_BASE[code], DIST_EXTRA[code]);
        assert!(code < 29 && u64::from(distance) <= self.len);
        let b = &mut self.bits;
        b.put(0b100, 3);
        b.put(29, 5);
        b.put(code as u64 + 1, 5);
        b.put(14, 4);
        for sym in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1] {
            b.put(if matches!(sym, 0 | 1 | 17 | 18) { 2 } else { 0 }, 3);
        }
        b.zeros(256);
        b.code(0b01, 2);
        b.zeros(28);
        b.code(0b01, 2);
        b.zeros(code as u32);
        b.code(0b01, 2);
        b.code(0b01, 2);
        for _ in 0..matches {
            b.put(0b01, 2);
            b.put(u64::from(distance - base), extra);
        }
        b.put(0, 1);
        self.len += 258 * matches;
    }

    fn finish(mut self) -> Vec<u8> {
        self.bits.put(1, 3);
        self.bits.align();
        self.bits.out.extend_from_slice(&[0, 0, 0xFF, 0xFF]);
        self.bits.out
    }
}

struct Part {
    name: String,
    method: u16,
    crc: u32,
    size: u32,
    data: Vec<u8>,
}

fn stored(name: &str, data: &[u8]) -> Part {
    Part {
        name: name.to_string(),
        method: 0,
        crc: crc32(data),
        size: data.len() as u32,
        data: data.to_vec(),
    }
}

fn deflated(name: &str, data: Vec<u8>, crc: u32, size: u64) -> Part {
    let size = u32::try_from(size).unwrap();
    Part {
        name: name.to_string(),
        method: 8,
        crc,
        size,
        data,
    }
}

fn zip(parts: &[Part]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for part in parts {
        let offset = out.len() as u32;
        let name = part.name.as_bytes();
        let packed = part.data.len() as u32;
        let head = |sig: u32, out: &mut Vec<u8>, central: bool| {
            out.extend_from_slice(&sig.to_le_bytes());
            if central {
                out.extend_from_slice(&20u16.to_le_bytes());
            }
            for field in [20u16, 0, part.method, 0, 0x21] {
                out.extend_from_slice(&field.to_le_bytes());
            }
            for field in [part.crc, packed, part.size] {
                out.extend_from_slice(&field.to_le_bytes());
            }
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
        };
        head(0x0403_4b50, &mut out, false);
        out.extend_from_slice(name);
        out.extend_from_slice(&part.data);
        head(0x0201_4b50, &mut central, true);
        central.extend_from_slice(&[0; 6]);
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name);
    }
    let start = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    let count = parts.len() as u16;
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&start.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn le16(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]))
}

fn le32(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

// Rewrites the declared unpacked size of one entry in its local header and in the central directory.
fn patch_declared_size(zip: &mut [u8], name: &str, size: u32) {
    let end = zip.len() - 22;
    let mut at = le32(zip, end + 16);
    for _ in 0..le16(zip, end + 10) {
        let name_len = le16(zip, at + 28);
        let skip = name_len + le16(zip, at + 30) + le16(zip, at + 32);
        if &zip[at + 46..at + 46 + name_len] == name.as_bytes() {
            let local = le32(zip, at + 42);
            zip[at + 24..at + 28].copy_from_slice(&size.to_le_bytes());
            zip[local + 22..local + 26].copy_from_slice(&size.to_le_bytes());
            return;
        }
        at += 46 + skip;
    }
    panic!("no entry {name}");
}

const MAIN_NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const XML_DECL: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const REL_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const DOC_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const CT_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const CT_SHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";
const STYLED_ROWS: usize = 52;
const STYLED_CELLS: usize = 16_384;
const STYLED_CELL: &[u8] = br#"<c s="1"/>"#;

fn sheet_xml(dimension: Option<&str>, rows: &str) -> String {
    let dimension = dimension
        .map(|d| format!(r#"<dimension ref="{d}"/>"#))
        .unwrap_or_default();
    format!(
        r#"{XML_DECL}<worksheet xmlns="{MAIN_NS}">{dimension}<sheetData>{rows}</sheetData></worksheet>"#
    )
}

fn base_rows() -> String {
    r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row><row r="2"><c r="A2" t="s"><v>2</v></c><c r="B2"><v>7</v></c></row>"#.to_string()
}

fn shared_strings() -> String {
    let items: String = ["label", "value", "fake"]
        .iter()
        .map(|s| format!("<si><t>{s}</t></si>"))
        .collect();
    format!(r#"{XML_DECL}<sst xmlns="{MAIN_NS}" count="3" uniqueCount="3">{items}</sst>"#)
}

fn workbook_parts(sheet: Part, shared: Part) -> Vec<Part> {
    let types = format!(
        r#"{XML_DECL}<Types xmlns="{CT_NS}"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="{CT_SHEET}.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="{CT_SHEET}.worksheet+xml"/><Override PartName="/xl/sharedStrings.xml" ContentType="{CT_SHEET}.sharedStrings+xml"/><Override PartName="/xl/styles.xml" ContentType="{CT_SHEET}.styles+xml"/></Types>"#
    );
    let rels = format!(
        r#"{XML_DECL}<Relationships xmlns="{REL_NS}"><Relationship Id="rId1" Type="{DOC_REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
    );
    let workbook = format!(
        r#"{XML_DECL}<workbook xmlns="{MAIN_NS}" xmlns:r="{DOC_REL}"><sheets><sheet name="Fake" sheetId="1" r:id="rId1"/></sheets></workbook>"#
    );
    let workbook_rels = format!(
        r#"{XML_DECL}<Relationships xmlns="{REL_NS}"><Relationship Id="rId1" Type="{DOC_REL}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{DOC_REL}/sharedStrings" Target="sharedStrings.xml"/><Relationship Id="rId3" Type="{DOC_REL}/styles" Target="styles.xml"/></Relationships>"#
    );
    let styles = format!(
        r#"{XML_DECL}<styleSheet xmlns="{MAIN_NS}"><fonts count="1"><font><sz val="11"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="0" fillId="1" borderId="0" xfId="0" applyFill="1"/></cellXfs></styleSheet>"#
    );
    vec![
        stored("[Content_Types].xml", types.as_bytes()),
        stored("_rels/.rels", rels.as_bytes()),
        stored("xl/workbook.xml", workbook.as_bytes()),
        stored("xl/_rels/workbook.xml.rels", workbook_rels.as_bytes()),
        stored("xl/styles.xml", styles.as_bytes()),
        sheet,
        shared,
    ]
}

// One shared string of `run` letters: about 1,000 bytes unpacked for each byte packed.
fn shared_strings_bomb(run: u64) -> (Vec<u8>, u64) {
    let head = format!(r#"{XML_DECL}<sst xmlns="{MAIN_NS}" count="1" uniqueCount="1"><si><t>a"#);
    let mut deflate = Deflate::default();
    deflate.stored(head.as_bytes());
    let matches = (run - 1) / 258;
    deflate.repeat(1, matches);
    let mut tail = vec![b'a'; (run - 1 - matches * 258) as usize];
    tail.extend_from_slice(b"</t></si></sst>");
    deflate.stored(&tail);
    let size = deflate.len;
    (deflate.finish(), size)
}

// Two rows of values, then rows of styled empty cells: about 8 MiB unpacked, over 400:1.
fn styled_sheet() -> (Vec<u8>, u32, u64) {
    let rows = STYLED_ROWS + 2;
    let full = sheet_xml(
        Some(&format!("A1:XFD{rows}")),
        &format!("{}\u{0}", base_rows()),
    );
    let (head, tail) = full.split_once('\u{0}').unwrap();
    let matches = ((STYLED_CELLS - 1) * STYLED_CELL.len() / 258) as u64;
    assert_eq!(
        matches * 258,
        ((STYLED_CELLS - 1) * STYLED_CELL.len()) as u64
    );

    let mut content = head.as_bytes().to_vec();
    let mut deflate = Deflate::default();
    let mut literal = head.as_bytes().to_vec();
    for row in 0..STYLED_ROWS {
        if row > 0 {
            literal.extend_from_slice(b"</row>");
        }
        literal.extend_from_slice(b"<row>");
        literal.extend_from_slice(STYLED_CELL);
        deflate.stored(&literal);
        deflate.repeat(STYLED_CELL.len() as u16, matches);
        literal.clear();
        content.extend_from_slice(b"<row>");
        content.extend_from_slice(&STYLED_CELL.repeat(STYLED_CELLS));
        content.extend_from_slice(b"</row>");
    }
    literal.extend_from_slice(b"</row>");
    literal.extend_from_slice(tail.as_bytes());
    deflate.stored(&literal);
    content.extend_from_slice(tail.as_bytes());
    assert_eq!(deflate.len, content.len() as u64);
    let size = deflate.len;
    (deflate.finish(), crc32(&content), size)
}

const ODS_MIME: &str = "application/vnd.oasis.opendocument.spreadsheet";
const ODS_NS: &str = concat!(
    r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" "#,
    r#"xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" "#,
    r#"xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0""#,
);

fn ods(rows: &str) -> Vec<u8> {
    let manifest = format!(
        r#"{XML_DECL}<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3"><manifest:file-entry manifest:full-path="/" manifest:media-type="{ODS_MIME}"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/><manifest:file-entry manifest:full-path="styles.xml" manifest:media-type="text/xml"/></manifest:manifest>"#
    );
    let content = format!(
        r#"{XML_DECL}<office:document-content {ODS_NS} office:version="1.3"><office:body><office:spreadsheet><table:table table:name="Fake">{rows}</table:table></office:spreadsheet></office:body></office:document-content>"#
    );
    let styles = format!(r#"{XML_DECL}<office:document-styles {ODS_NS} office:version="1.3"/>"#);
    zip(&[
        stored("mimetype", ODS_MIME.as_bytes()),
        stored("META-INF/manifest.xml", manifest.as_bytes()),
        stored("content.xml", content.as_bytes()),
        stored("styles.xml", styles.as_bytes()),
    ])
}

fn ods_text(text: &str) -> String {
    format!(
        r#"<table:table-cell office:value-type="string"><text:p>{text}</text:p></table:table-cell>"#
    )
}

fn ods_number(value: &str) -> String {
    format!(
        r#"<table:table-cell office:value-type="float" office:value="{value}"><text:p>{value}</text:p></table:table-cell>"#
    )
}

fn ods_row(cells: &[String]) -> String {
    format!("<table:table-row>{}</table:table-row>", cells.concat())
}

fn ods_true() -> String {
    r#"<table:table-cell office:value-type="boolean" office:boolean-value="true"><text:p>TRUE</text:p></table:table-cell>"#.to_string()
}
