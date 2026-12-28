#![cfg(feature = "reader")]

use std::alloc::System;
use std::fs::{self, File};
use std::io::{Cursor, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use cap::Cap;
use peroun_tables::prescan::{check, check_with_limits};
use peroun_tables::{
    BIFF_MAX_RECORDS, CFB_MAX_SECTORS, CFB_MAX_STREAM, IsolatedFormat, ODS_MAX_COL_REPEAT,
    ODS_MAX_ROW_REPEAT, PrescanLimits, SHARED_STRINGS_MAX, SHEET_MAX_CELLS, Table, TableError,
    ZIP_MAX_ENTRIES,
};
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

#[global_allocator]
static ALLOC: Cap<System> = Cap::new(System, usize::MAX);

const CHILD: &str = "PEROUN_PRESCAN_CHILD";
const ALLOC_MAX: usize = 16 * 1024 * 1024;
const SHEET_TOO_LARGE: &str = "This sheet is too large to show here";

// Each hostile case runs alone in a child of this binary, so no other test's allocations
// count toward its peak.
fn alone(name: &str, body: fn()) {
    if std::env::var_os(CHILD).is_some() {
        body();
        return;
    }
    let out = Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "{name} failed alone:\n{stdout}\n{stderr}"
    );
    assert!(
        stdout.contains("1 passed"),
        "{name} did not run:\n{stdout}\n{stderr}"
    );
}

fn peak_of<T>(body: impl FnOnce() -> T) -> (T, usize) {
    let done = Arc::new(AtomicBool::new(false));
    let base = ALLOC.allocated();
    let peak = Arc::new(AtomicUsize::new(base));
    let watcher = {
        let (done, peak) = (Arc::clone(&done), Arc::clone(&peak));
        std::thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                peak.fetch_max(ALLOC.allocated(), Ordering::Relaxed);
                std::hint::spin_loop();
            }
        })
    };
    let out = body();
    done.store(true, Ordering::Relaxed);
    watcher.join().unwrap();
    peak.fetch_max(ALLOC.allocated(), Ordering::Relaxed);
    (out, peak.load(Ordering::Relaxed).saturating_sub(base))
}

fn format_of(name: &str) -> IsolatedFormat {
    match Path::new(name).extension().and_then(|e| e.to_str()) {
        Some("xls") => IsolatedFormat::Xls,
        Some("xlsb") => IsolatedFormat::Xlsb,
        Some("ods") => IsolatedFormat::Ods,
        other => panic!("no isolated format for {other:?}"),
    }
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

// Refused by the pre-scan, and by `open_isolated` with the same error, each under 16 MiB.
fn refused(name: &str, bytes: &[u8]) -> TableError {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let path = write(&root, name, bytes);
    let mut file = File::open(&path).unwrap();
    let (scanned, peak) = peak_of(|| check(&mut file, format_of(name)));
    assert!(
        peak < ALLOC_MAX,
        "{name}: the pre-scan allocated {peak} bytes"
    );
    let error = match scanned {
        Ok(()) => panic!("{name}: the pre-scan passed"),
        Err(error) => error,
    };
    let (opened, peak) = peak_of(|| Table::open_isolated(&path, &root, format_of(name)).map(drop));
    assert!(peak < ALLOC_MAX, "{name}: opening allocated {peak} bytes");
    assert_eq!(opened, Err(error.clone()), "{name}");
    error
}

fn too_large(name: &str, bytes: &[u8]) {
    assert_eq!(
        refused(name, bytes),
        TableError::TooLarge(SHEET_TOO_LARGE),
        "{name}"
    );
}

fn scan(name: &str, bytes: &[u8], limits: &PrescanLimits) -> Result<(), TableError> {
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), name, bytes);
    let mut file = File::open(&path).unwrap();
    check_with_limits(&mut file, format_of(name), limits)
}

fn at_n_and_n_plus_one(what: &str, name: &str, n: &[u8], over: &[u8], limits: &PrescanLimits) {
    assert_eq!(scan(name, n, limits), Ok(()), "{what} at N");
    assert_eq!(
        scan(name, over, limits),
        Err(TableError::TooLarge(SHEET_TOO_LARGE)),
        "{what} at N + 1"
    );
}

fn wide<T: TryInto<u64>>(value: T) -> u64
where
    T::Error: std::fmt::Debug,
{
    value.try_into().unwrap()
}

const FREE: u32 = 0xFFFF_FFFF;
const END: u32 = 0xFFFF_FFFE;
const FAT_SECTOR: u32 = 0xFFFF_FFFD;
const MINI_CUTOFF: usize = 4096;

// A compound file: [FAT][directory][each stream][padding], every stream in regular sectors.
struct Cfb {
    bytes: Vec<u8>,
    size: usize,
    fat: Vec<u32>,
    dir: u32,
    starts: Vec<u32>,
}

impl Cfb {
    fn at(&self, sector: u32) -> usize {
        (sector as usize + 1) * self.size
    }

    fn put(&mut self, at: usize, value: &[u8]) {
        self.bytes[at..at + value.len()].copy_from_slice(value);
    }

    fn set_fat(&mut self, index: u32, value: u32) {
        let per = self.size / 4;
        let at = self.at(self.fat[index as usize / per]) + (index as usize % per) * 4;
        self.put(at, &value.to_le_bytes());
    }

    fn entry(&self, entry: u32) -> usize {
        self.at(self.dir) + entry as usize * 128
    }

    fn set_size(&mut self, entry: u32, size: u64) {
        let at = self.entry(entry) + 120;
        self.put(at, &size.to_le_bytes());
    }

    fn set_siblings(&mut self, entry: u32, left: u32, right: u32) {
        let at = self.entry(entry) + 68;
        self.put(at, &left.to_le_bytes());
        self.put(at + 4, &right.to_le_bytes());
    }
}

fn dir_entry(name: &str, kind: u8, right: u32, child: u32, start: u32, size: u64) -> Vec<u8> {
    let mut out = vec![0u8; 128];
    let units: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    out[..units.len()].copy_from_slice(&units);
    let len = if name.is_empty() {
        0
    } else {
        units.len() as u16 + 2
    };
    out[64..66].copy_from_slice(&len.to_le_bytes());
    out[66] = kind;
    out[67] = 1;
    out[68..72].copy_from_slice(&FREE.to_le_bytes());
    out[72..76].copy_from_slice(&right.to_le_bytes());
    out[76..80].copy_from_slice(&child.to_le_bytes());
    out[116..120].copy_from_slice(&start.to_le_bytes());
    out[120..128].copy_from_slice(&size.to_le_bytes());
    out
}

// `total`: the sectors after the header, padded with free sectors.
fn cfb(shift: u16, streams: &[(&str, &[u8])], total: Option<usize>) -> Cfb {
    let size = 1usize << shift;
    let per = size / 4;
    let dir_sectors = (streams.len() + 1).div_ceil(size / 128);
    let data: Vec<usize> = streams
        .iter()
        .map(|(name, bytes)| {
            assert!(bytes.len() >= MINI_CUTOFF, "{name} would be a mini stream");
            bytes.len().div_ceil(size)
        })
        .collect();
    let others = dir_sectors + data.iter().sum::<usize>();
    let (fats, total) = match total {
        Some(total) => (total.div_ceil(per), total),
        None => {
            let fats = (1..).find(|f| f * per >= f + others).unwrap();
            (fats, fats + others)
        }
    };
    assert!(
        fats <= 109 && fats + others <= total,
        "the layout does not fit"
    );
    let mut fat = vec![FREE; fats * per];
    fat[..fats].fill(FAT_SECTOR);
    let mut next = fats;
    let mut chain = |count: usize, fat: &mut [u32]| {
        let first = next as u32;
        let last = next + count;
        for (s, slot) in fat.iter_mut().enumerate().skip(next).take(count) {
            *slot = if s + 1 < last { s as u32 + 1 } else { END };
        }
        next += count;
        first
    };
    let dir = chain(dir_sectors, &mut fat);
    let starts: Vec<u32> = data.iter().map(|&n| chain(n, &mut fat)).collect();

    let mut header = vec![0u8; 512];
    header[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    let major: u16 = if shift == 12 { 4 } else { 3 };
    for (at, v) in [
        (24, 0x003E),
        (26, major),
        (28, 0xFFFE),
        (30, shift),
        (32, 6),
    ] {
        header[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    let dir_count = if shift == 12 { dir_sectors as u32 } else { 0 };
    let fields = [
        (40, dir_count),
        (44, fats as u32),
        (48, dir),
        (56, MINI_CUTOFF as u32),
        (60, END),
        (68, END),
    ];
    for (at, v) in fields {
        header[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    for i in 0..109 {
        let v = if i < fats { i as u32 } else { FREE };
        header[76 + i * 4..80 + i * 4].copy_from_slice(&v.to_le_bytes());
    }
    header.resize(size, 0);

    let mut bytes = header;
    bytes.extend(fat.iter().flat_map(|v| v.to_le_bytes()));
    let mut entries = dir_entry(
        "Root Entry",
        5,
        FREE,
        if streams.is_empty() { FREE } else { 1 },
        END,
        0,
    );
    for (i, (name, data)) in streams.iter().enumerate() {
        let right = if i + 1 < streams.len() {
            i as u32 + 2
        } else {
            FREE
        };
        entries.extend(dir_entry(
            name,
            2,
            right,
            FREE,
            starts[i],
            data.len() as u64,
        ));
    }
    while entries.len() < dir_sectors * size {
        entries.extend(dir_entry("", 0, FREE, FREE, 0, 0));
    }
    bytes.extend(entries);
    for (_, data) in streams {
        bytes.extend_from_slice(data);
        bytes.resize(bytes.len().next_multiple_of(size), 0);
    }
    bytes.resize((total + 1) * size, 0);
    Cfb {
        bytes,
        size,
        fat: (0..fats as u32).collect(),
        dir,
        starts,
    }
}

fn record(kind: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = kind.to_le_bytes().to_vec();
    out.extend_from_slice(&(payload.len() as u16).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

fn bof(version: u16, dt: u16) -> Vec<u8> {
    let mut payload = Vec::new();
    for v in [version, dt, 0x0DBB, 0x07CC] {
        payload.extend_from_slice(&v.to_le_bytes());
    }
    payload.extend_from_slice(&0u32.to_le_bytes());
    payload.extend_from_slice(&6u32.to_le_bytes());
    record(0x0809, &payload)
}

fn dimensions(rows: u32, columns: u16) -> Vec<u8> {
    let mut payload = 0u32.to_le_bytes().to_vec();
    payload.extend_from_slice(&rows.to_le_bytes());
    payload.extend_from_slice(&0u16.to_le_bytes());
    payload.extend_from_slice(&columns.to_le_bytes());
    payload.extend_from_slice(&0u16.to_le_bytes());
    record(0x0200, &payload)
}

fn sst(count: u32, strings: u32) -> Vec<u8> {
    let mut payload = count.to_le_bytes().to_vec();
    payload.extend_from_slice(&count.to_le_bytes());
    for _ in 0..strings {
        payload.extend_from_slice(&[1, 0, 0, b's']);
    }
    record(0x00FC, &payload)
}

fn codepage() -> Vec<u8> {
    record(0x0042, &[0xB0, 0x04])
}

// Records between each BOF and EOF; BOUNDSHEET records and padding are added here. Answers
// the stream and its record count; `size` pads it to exactly that many bytes.
fn workbook(globals: &[Vec<u8>], sheets: &[Vec<Vec<u8>>], size: Option<usize>) -> (Vec<u8>, u64) {
    let boundsheet = |offset: u32, i: usize| {
        let name = format!("fake{i}");
        let mut payload = offset.to_le_bytes().to_vec();
        payload.extend_from_slice(&[0, 0, name.len() as u8, 0]);
        payload.extend_from_slice(name.as_bytes());
        record(0x0085, &payload)
    };
    let sheet_bytes: Vec<Vec<u8>> = sheets
        .iter()
        .map(|records| {
            let mut out = bof(0x0600, 0x0010);
            out.extend(records.concat());
            out.extend(record(0x000A, &[]));
            out
        })
        .collect();
    let globals_len = bof(0x0600, 0x0005).len()
        + (0..sheets.len())
            .map(|i| boundsheet(0, i).len())
            .sum::<usize>()
        + globals.iter().map(Vec::len).sum::<usize>()
        + 4;
    let base = globals_len + sheet_bytes.iter().map(Vec::len).sum::<usize>();
    let target = size.unwrap_or(if base >= MINI_CUTOFF {
        base
    } else {
        MINI_CUTOFF + 8
    });
    let mut pads = Vec::new();
    let mut left = target - base;
    while left > 0 {
        assert!(left >= 4, "{left} bytes cannot hold a record");
        let take = if left - 4 > 8_000 { 4_000 } else { left - 4 };
        pads.push(record(0x005C, &vec![b' '; take]));
        left -= take + 4;
    }
    let globals_len = globals_len + pads.iter().map(Vec::len).sum::<usize>();
    let mut out = bof(0x0600, 0x0005);
    let mut offset = globals_len;
    for (i, sheet) in sheet_bytes.iter().enumerate() {
        out.extend(boundsheet(offset as u32, i));
        offset += sheet.len();
    }
    out.extend(globals.concat());
    out.extend(pads.concat());
    out.extend(record(0x000A, &[]));
    let records = 2 + sheets.len() + globals.len() + pads.len();
    let records = records + sheets.iter().map(|r| r.len() + 2).sum::<usize>();
    out.extend(sheet_bytes.concat());
    assert_eq!(out.len(), target);
    (out, records as u64)
}

fn xls(stream: &[u8]) -> Vec<u8> {
    cfb(9, &[("Workbook", stream)], None).bytes
}

fn plain_book(globals: &[Vec<u8>], sheets: &[Vec<Vec<u8>>]) -> Vec<u8> {
    xls(&workbook(globals, sheets, None).0)
}

fn zip(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in parts {
        let method = if *name == "mimetype" {
            CompressionMethod::Stored
        } else {
            CompressionMethod::Deflated
        };
        let options = SimpleFileOptions::default().compression_method(method);
        writer.start_file(*name, options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn brt(kind: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = if kind < 0x80 {
        vec![kind as u8]
    } else {
        vec![(kind as u8 & 0x7F) | 0x80, (kind >> 7) as u8]
    };
    out.extend(varint(payload.len()));
    out.extend_from_slice(payload);
    out
}

fn varint(mut n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let low = (n & 0x7F) as u8;
        n >>= 7;
        out.push(if n > 0 { low | 0x80 } else { low });
        if n == 0 {
            return out;
        }
    }
}

fn wide_str(text: &str) -> Vec<u8> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = (units.len() as u32).to_le_bytes().to_vec();
    out.extend(units.iter().flat_map(|u| u.to_le_bytes()));
    out
}

// A sheet part whose `BrtWsDim` is `[first row, last row, first column, last column]`, holding
// `rows` rows of one number each.
fn xlsb_sheet(dim: [u32; 4], rows: u32) -> Vec<u8> {
    let mut out = brt(0x0081, &[]);
    out.extend(brt(0x0094, &dim.map(u32::to_le_bytes).concat()));
    out.extend(brt(0x0091, &[]));
    for r in 0..rows {
        let mut head = r.to_le_bytes().to_vec();
        head.resize(17, 0);
        out.extend(brt(0x0000, &head));
        let mut cell = 0u32.to_le_bytes().to_vec();
        cell.extend_from_slice(&[0; 4]);
        cell.extend_from_slice(&f64::from(r).to_le_bytes());
        out.extend(brt(0x0005, &cell));
    }
    out.extend(brt(0x0092, &[]));
    out.extend(brt(0x0082, &[]));
    out
}

fn xlsb_strings(count: u32, items: u32) -> Vec<u8> {
    let mut out = brt(0x009F, &[count.to_le_bytes(), count.to_le_bytes()].concat());
    for _ in 0..items {
        let mut item = vec![0u8];
        item.extend(wide_str("fake"));
        out.extend(brt(0x0013, &item));
    }
    out.extend(brt(0x00A0, &[]));
    out
}

const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

fn xlsb(sheets: &[Vec<u8>], strings: &[u8]) -> Vec<u8> {
    xlsb_with(sheets, strings, 0)
}

fn xlsb_with(sheets: &[Vec<u8>], strings: &[u8], fillers: usize) -> Vec<u8> {
    let mut book = brt(0x0083, &[]);
    book.extend(brt(0x0099, &[0; 12]));
    book.extend(brt(0x008F, &[]));
    let mut overrides = String::new();
    let mut links = String::new();
    for i in 1..=sheets.len() {
        let mut payload = 0u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&(i as u32).to_le_bytes());
        payload.extend(wide_str(&format!("rId{i}")));
        payload.extend(wide_str(&format!("fake{i}")));
        book.extend(brt(0x009C, &payload));
        overrides.push_str(&format!(
            r#"<Override PartName="/xl/worksheets/sheet{i}.bin" ContentType="application/vnd.ms-excel.worksheet"/>"#
        ));
        links.push_str(&format!(
            r#"<Relationship Id="rId{i}" Type="{REL}/worksheet" Target="worksheets/sheet{i}.bin"/>"#
        ));
    }
    book.extend(brt(0x0090, &[]));
    book.extend(brt(0x0084, &[]));
    let n = sheets.len() + 1;
    links.push_str(&format!(
        r#"<Relationship Id="rId{n}" Type="{REL}/sharedStrings" Target="sharedStrings.bin"/>"#
    ));
    let types = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="bin" ContentType="application/vnd.ms-excel.sheet.binary.macroEnabled.main"/>{overrides}<Override PartName="/xl/sharedStrings.bin" ContentType="application/vnd.ms-excel.sharedStrings"/></Types>"#
    );
    let rels = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="{PKG_REL}"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="xl/workbook.bin"/></Relationships>"#
    );
    let book_rels = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="{PKG_REL}">{links}</Relationships>"#
    );
    let names: Vec<String> = (1..=sheets.len())
        .map(|i| format!("xl/worksheets/sheet{i}.bin"))
        .collect();
    let mut parts: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", rels.as_bytes()),
        ("xl/workbook.bin", book.as_slice()),
        ("xl/_rels/workbook.bin.rels", book_rels.as_bytes()),
    ];
    for (name, sheet) in names.iter().zip(sheets) {
        parts.push((name.as_str(), sheet.as_slice()));
    }
    parts.push(("xl/sharedStrings.bin", strings));
    let fillers: Vec<String> = (0..fillers)
        .map(|i| format!("xl/media/fake-{i}.bin"))
        .collect();
    for name in &fillers {
        parts.push((name.as_str(), &b"x"[..]));
    }
    zip(&parts)
}

const ODS_MIME: &str = "application/vnd.oasis.opendocument.spreadsheet";
const ODS_NS: &str = concat!(
    r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" "#,
    r#"xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" "#,
    r#"xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0""#,
);

fn ods_content(prolog: &str, rows: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>{prolog}<office:document-content {ODS_NS} office:version="1.2"><office:body><office:spreadsheet><table:table table:name="fake">{rows}</table:table></office:spreadsheet></office:body></office:document-content>"#
    )
}

fn ods_with(prolog: &str, rows: &str) -> Vec<u8> {
    let manifest = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"><manifest:file-entry manifest:full-path="/" manifest:media-type="{ODS_MIME}"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/></manifest:manifest>"#
    );
    let content = ods_content(prolog, rows);
    zip(&[
        ("mimetype", ODS_MIME.as_bytes()),
        ("META-INF/manifest.xml", manifest.as_bytes()),
        ("content.xml", content.as_bytes()),
    ])
}

fn ods(rows: &str) -> Vec<u8> {
    ods_with("", rows)
}

fn ods_row(repeat: u64, cells: &str) -> String {
    format!(r#"<table:table-row table:number-rows-repeated="{repeat}">{cells}</table:table-row>"#)
}

fn ods_value(columns: u64) -> String {
    format!(
        r#"<table:table-cell table:number-columns-repeated="{columns}" office:value-type="float" office:value="1"><text:p>1</text:p></table:table-cell>"#
    )
}

fn ods_text(columns: u64) -> String {
    format!(
        r#"<table:table-cell table:number-columns-repeated="{columns}"><text:p>fake</text:p></table:table-cell>"#
    )
}

fn ods_empty(columns: u64) -> String {
    format!(r#"<table:table-cell table:number-columns-repeated="{columns}"/>"#)
}

fn small_sheet() -> Vec<Vec<Vec<u8>>> {
    vec![vec![dimensions(2, 2)]]
}

#[test]
fn forged_dimensions_are_refused() {
    alone("forged_dimensions_are_refused", || {
        let forged = plain_book(&[], &[vec![dimensions(1_048_576, 256)]]);
        assert!(forged.len() < 16 * 1024, "{} bytes", forged.len());
        too_large("forged.xls", &forged);
        let second = plain_book(
            &[],
            &[vec![dimensions(10, 10)], vec![dimensions(1_048_576, 256)]],
        );
        too_large("second.xls", &second);
    });
}

#[test]
fn looping_sector_chains_are_refused() {
    alone("looping_sector_chains_are_refused", || {
        let stream = workbook(&[], &small_sheet(), Some(9 * 512)).0;
        let mut book = cfb(9, &[("Workbook", &stream)], None);
        let first = book.starts[0];
        book.set_fat(first + 1, first);
        assert_eq!(refused("back.xls", &book.bytes), TableError::Unreadable);

        let mut book = cfb(9, &[("Workbook", &stream)], None);
        book.set_fat(first, 0x00FF_FFF0);
        assert_eq!(refused("beyond.xls", &book.bytes), TableError::Unreadable);

        let mut book = cfb(9, &[("Workbook", &stream)], None);
        let dir = book.dir;
        book.set_fat(dir, dir);
        assert_eq!(
            refused("directory.xls", &book.bytes),
            TableError::Unreadable
        );

        let filler = vec![0u8; MINI_CUTOFF];
        let mut book = cfb(9, &[("Fake", &filler), ("Workbook", &stream)], None);
        book.set_siblings(2, 1, FREE);
        assert_eq!(refused("entries.xls", &book.bytes), TableError::Unreadable);

        let mut book = cfb(12, &[("Workbook", &stream)], None);
        let first = book.starts[0];
        book.set_fat(first + 1, first);
        assert_eq!(refused("large.xls", &book.bytes), TableError::Unreadable);
    });
}

#[test]
fn sector_counts_are_bounded() {
    alone("sector_counts_are_bounded", || {
        let stream = workbook(&[], &small_sheet(), None).0;
        let honest = cfb(9, &[("Workbook", &stream)], None);
        let declared = wide(CFB_MAX_SECTORS) / 128 + 1;
        let mut book = cfb(9, &[("Workbook", &stream)], None);
        book.put(44, &(declared as u32).to_le_bytes());
        let error = refused("fat.xls", &book.bytes);
        assert!(
            matches!(error, TableError::TooLarge(_) | TableError::Unreadable),
            "{error:?}"
        );

        for (at, value) in [(30, 10u16), (30, 8), (32, 7)] {
            let mut bytes = honest.bytes.clone();
            bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
            refused("geometry.xls", &bytes);
        }
        let mut bytes = honest.bytes.clone();
        bytes[0] = b'F';
        refused("signature.xls", &bytes);

        let other = cfb(9, &[("WordDocument", &vec![0u8; MINI_CUTOFF])], None);
        assert_eq!(
            refused("document.xls", &other.bytes),
            TableError::Unsupported
        );
    });
}

#[test]
fn stream_sizes_are_bounded() {
    alone("stream_sizes_are_bounded", || {
        let stream = workbook(&[], &small_sheet(), None).0;
        for size in [wide(CFB_MAX_STREAM) + 1, u64::from(u32::MAX), u64::MAX] {
            let mut book = cfb(9, &[("Workbook", &stream)], None);
            book.set_size(1, size);
            let error = refused("declared.xls", &book.bytes);
            assert!(
                matches!(error, TableError::TooLarge(_) | TableError::Unreadable),
                "{size}: {error:?}"
            );
        }
    });
}

#[test]
fn biff_records_are_bounded() {
    alone("biff_records_are_bounded", || {
        let longest = record(0x005C, &vec![b' '; 8_224]);
        assert_eq!(
            scan(
                "longest.xls",
                &plain_book(&[longest], &small_sheet()),
                &PrescanLimits::DEFAULT
            ),
            Ok(())
        );
        let longer = record(0x005C, &vec![b' '; 8_225]);
        let error = refused("longer.xls", &plain_book(&[longer], &small_sheet()));
        assert!(
            matches!(error, TableError::TooLarge(_) | TableError::Unreadable),
            "{error:?}"
        );

        let (mut stream, _) = workbook(&[], &small_sheet(), None);
        let end = stream.len();
        stream[end - 2..].copy_from_slice(&100u16.to_le_bytes());
        refused("cut.xls", &xls(&stream));

        let (mut stream, _) = workbook(&[], &small_sheet(), None);
        stream[4..6].copy_from_slice(&0x0500u16.to_le_bytes());
        assert_eq!(refused("biff5.xls", &xls(&stream)), TableError::Unsupported);
        let (mut stream, _) = workbook(&[], &small_sheet(), None);
        let sheet = stream.len() - (bof(0x0600, 0x0010).len() + dimensions(2, 2).len() + 4);
        assert_eq!(&stream[sheet..sheet + 2], &0x0809u16.to_le_bytes());
        stream[sheet + 4..sheet + 6].copy_from_slice(&0x0500u16.to_le_bytes());
        assert_eq!(
            refused("sheet5.xls", &xls(&stream)),
            TableError::Unsupported
        );
    });
}

#[test]
fn shared_string_counts_are_bounded() {
    alone("shared_string_counts_are_bounded", || {
        let declared = wide(SHARED_STRINGS_MAX) as u32 + 1;
        too_large(
            "strings.xls",
            &plain_book(&[sst(declared, 0)], &small_sheet()),
        );
        let book = xlsb(&[xlsb_sheet([0, 1, 0, 0], 2)], &xlsb_strings(declared, 0));
        too_large("strings.xlsb", &book);
    });
}

#[test]
fn xlsb_boxes_are_bounded() {
    alone("xlsb_boxes_are_bounded", || {
        let strings = xlsb_strings(1, 1);
        let wide_box = || xlsb_sheet([0, 1_048_575, 0, 16_383], 1);
        let book = xlsb(&[wide_box()], &strings);
        assert!(book.len() < 16 * 1024, "{} bytes", book.len());
        too_large("box.xlsb", &book);
        let book = xlsb(&[xlsb_sheet([0, 1, 0, 0], 2), wide_box()], &strings);
        too_large("second.xlsb", &book);

        let mut sheet = brt(0x0081, &[]);
        sheet.extend_from_slice(&[0x94, 0x01]);
        sheet.extend(varint(16 * 1024 * 1024 + 1));
        sheet.extend_from_slice(&[0; 16]);
        let error = refused("record.xlsb", &xlsb(&[sheet], &strings));
        assert!(
            matches!(error, TableError::TooLarge(_) | TableError::Unreadable),
            "{error:?}"
        );

        let honest = xlsb_sheet([0, 1, 0, 0], 2);
        let crowded = xlsb_with(&[honest], &strings, ZIP_MAX_ENTRIES);
        let error = refused("crowded.xlsb", &crowded);
        assert!(matches!(error, TableError::TooLarge(_)), "{error:?}");
    });
}

#[test]
fn ods_repeat_bombs_are_refused() {
    alone("ods_repeat_bombs_are_refused", || {
        let bomb = ods(&ods_row(1_000_000, &ods_value(10_000)));
        assert!(bomb.len() < 4 * 1024, "{} bytes", bomb.len());
        too_large("bomb.ods", &bomb);
        let rows: String = (0..11).map(|_| ods_row(1_000_000, &ods_value(1))).collect();
        too_large("rows.ods", &ods(&rows));
        too_large("text.ods", &ods(&ods_row(1_000, &ods_text(16_000))));

        let mut prolog = String::from(r#"<!DOCTYPE office:document-content [<!ENTITY e0 "fake ">"#);
        for i in 1..10 {
            let previous = format!("&e{};", i - 1).repeat(10);
            prolog.push_str(&format!(r#"<!ENTITY e{i} "{previous}">"#));
        }
        prolog.push_str("]>");
        let cell = r#"<table:table-cell office:value-type="string"><text:p>&e9;</text:p></table:table-cell>"#;
        let laughs = ods_with(&prolog, &ods_row(1, cell));
        refused("laughs.ods", &laughs);
    });
}

#[test]
fn ods_single_repeats_are_bounded() {
    alone("ods_single_repeats_are_bounded", || {
        let rows = wide(ODS_MAX_ROW_REPEAT) + 1;
        too_large("rows.ods", &ods(&ods_row(rows, &ods_value(1))));
        let columns = wide(ODS_MAX_COL_REPEAT) + 1;
        too_large("columns.ods", &ods(&ods_row(1, &ods_value(columns))));

        let empty = [
            ods_row(3, &ods_value(2)),
            ods_row(2_000_000, &ods_empty(16_384)),
            ods_row(1, &[ods_value(1), ods_empty(20_000)].concat()),
        ]
        .concat();
        let (scanned, peak) = peak_of(|| scan("empty.ods", &ods(&empty), &PrescanLimits::DEFAULT));
        assert_eq!(scanned, Ok(()), "repeats without a value pass");
        assert!(peak < ALLOC_MAX, "{peak} bytes");
    });
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers-4b/tables")
        .join(name)
}

#[test]
fn honest_files_pass_the_pre_scans() {
    for name in ["phi.xls", "phi.xlsb", "phi.ods"] {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let path = root.join(name);
        fs::copy(fixture(name), &path).unwrap();
        let mut file = File::open(&path).unwrap();
        assert_eq!(check(&mut file, format_of(name)), Ok(()), "{name}");
        assert_eq!(file.stream_position().unwrap(), 0, "{name}: rewound");
        let table = Table::open_isolated(&path, &root, format_of(name))
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(table.info().isolated, "{name}");
        assert_eq!(table.info().sheets, ["alpha", "beta"], "{name}");
    }

    let strings = [sst(60, 40), record(0x003C, &[1, 0, 0, b's'].repeat(20))];
    let stream = workbook(&strings, &small_sheet(), None).0;
    let synthetic = [
        ("book.xls", cfb(9, &[("Book", &stream)], None).bytes),
        ("large.xls", cfb(12, &[("Workbook", &stream)], None).bytes),
        ("continued.xls", xls(&stream)),
        (
            "plain.xlsb",
            xlsb(&[xlsb_sheet([0, 2, 0, 0], 3)], &xlsb_strings(1, 1)),
        ),
        ("plain.ods", ods(&ods_row(3, &ods_value(4)))),
    ];
    for (name, bytes) in synthetic {
        assert_eq!(
            scan(name, &bytes, &PrescanLimits::DEFAULT),
            Ok(()),
            "{name}"
        );
    }
}

#[test]
fn prescan_limits_hold_at_n_and_n_plus_one() {
    let d = PrescanLimits::DEFAULT;
    assert_eq!(d.cfb_sectors, wide(CFB_MAX_SECTORS));
    assert_eq!(d.cfb_stream, wide(CFB_MAX_STREAM));
    assert_eq!(d.biff_records, wide(BIFF_MAX_RECORDS));
    assert_eq!(d.sheet_cells, wide(SHEET_MAX_CELLS));
    assert_eq!(d.shared_strings, wide(SHARED_STRINGS_MAX));
    assert_eq!(d.ods_row_repeat, wide(ODS_MAX_ROW_REPEAT));
    assert_eq!(d.ods_col_repeat, wide(ODS_MAX_COL_REPEAT));
    assert_eq!(wide(CFB_MAX_SECTORS), 1 << 20);
    assert_eq!(wide(CFB_MAX_STREAM), 256 * 1024 * 1024);
    assert_eq!(wide(BIFF_MAX_RECORDS), 50_000_000);
    assert_eq!(wide(SHEET_MAX_CELLS), 10_000_000);
    assert_eq!(wide(SHARED_STRINGS_MAX), 2_000_000);
    assert_eq!(wide(ODS_MAX_ROW_REPEAT), 1_048_576);
    assert_eq!(wide(ODS_MAX_COL_REPEAT), 16_384);

    let stream = workbook(&[], &small_sheet(), None).0;
    let n = cfb(9, &[("Workbook", &stream)], Some(128)).bytes;
    let over = cfb(9, &[("Workbook", &stream)], Some(129)).bytes;
    assert_eq!(n.len(), 129 * 512);
    let limits = PrescanLimits {
        cfb_sectors: 128,
        ..PrescanLimits::DEFAULT
    };
    at_n_and_n_plus_one("sectors", "sectors.xls", &n, &over, &limits);

    let n = xls(&workbook(&[], &small_sheet(), Some(8_192)).0);
    let over = xls(&workbook(&[], &small_sheet(), Some(8_193)).0);
    let limits = PrescanLimits {
        cfb_stream: 8_192,
        ..PrescanLimits::DEFAULT
    };
    at_n_and_n_plus_one("stream", "stream.xls", &n, &over, &limits);

    let records = |count: usize| {
        let fillers = vec![codepage(); count - 6];
        let (stream, records) = workbook(&fillers, &small_sheet(), None);
        assert_eq!(records, count as u64);
        xls(&stream)
    };
    let limits = PrescanLimits {
        biff_records: 1_000,
        ..PrescanLimits::DEFAULT
    };
    at_n_and_n_plus_one(
        "records",
        "records.xls",
        &records(1_000),
        &records(1_001),
        &limits,
    );

    let limits = PrescanLimits {
        sheet_cells: 1_000,
        ..PrescanLimits::DEFAULT
    };
    let n = plain_book(&[], &[vec![dimensions(10, 100)]]);
    let over = plain_book(&[], &[vec![dimensions(7, 143)]]);
    at_n_and_n_plus_one("xls cells", "cells.xls", &n, &over, &limits);
    let strings = xlsb_strings(1, 1);
    let n = xlsb(&[xlsb_sheet([0, 9, 0, 99], 2)], &strings);
    let over = xlsb(&[xlsb_sheet([0, 6, 0, 142], 2)], &strings);
    at_n_and_n_plus_one("xlsb cells", "cells.xlsb", &n, &over, &limits);
    let n = ods(&ods_row(10, &[ods_value(100), ods_empty(1_000)].concat()));
    let over = ods(&ods_row(7, &ods_value(143)));
    at_n_and_n_plus_one("ods cells", "cells.ods", &n, &over, &limits);

    let limits = PrescanLimits {
        shared_strings: 100,
        ..PrescanLimits::DEFAULT
    };
    let n = plain_book(&[sst(100, 100)], &small_sheet());
    let over = plain_book(&[sst(101, 101)], &small_sheet());
    at_n_and_n_plus_one("xls strings", "strings.xls", &n, &over, &limits);
    let n = xlsb(&[xlsb_sheet([0, 1, 0, 0], 2)], &xlsb_strings(100, 100));
    let over = xlsb(&[xlsb_sheet([0, 1, 0, 0], 2)], &xlsb_strings(101, 101));
    at_n_and_n_plus_one("xlsb strings", "strings.xlsb", &n, &over, &limits);

    let limits = PrescanLimits {
        ods_row_repeat: 50,
        ..PrescanLimits::DEFAULT
    };
    let n = ods(&ods_row(50, &ods_value(1)));
    let over = ods(&ods_row(51, &ods_value(1)));
    at_n_and_n_plus_one("ods rows", "rows.ods", &n, &over, &limits);
    let limits = PrescanLimits {
        ods_col_repeat: 40,
        ..PrescanLimits::DEFAULT
    };
    let n = ods(&ods_row(1, &ods_value(40)));
    let over = ods(&ods_row(1, &ods_value(41)));
    at_n_and_n_plus_one("ods columns", "columns.ods", &n, &over, &limits);
}
