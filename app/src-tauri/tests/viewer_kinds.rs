use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::ResolvedPaths;
use peroun_lib::viewer::ViewKind;
use peroun_lib::viewer::access::ViewerState;
use peroun_lib::viewer::kind::{
    DOCX_LIMIT, IMAGE_LIMIT, MAX_ZIP_ENTRIES, NOTEBOOK_LIMIT, PDF_LIMIT, PPTX_LIMIT, TEXT_LIMIT,
    detect, language_hint, limit_for, media_type,
};
use peroun_lib::viewer::read::file_facts;

const HEAD: usize = 8 * 1024;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers")
        .join(name)
}

fn head_of(path: &Path) -> Vec<u8> {
    let mut bytes = fs::read(path).unwrap();
    bytes.truncate(HEAD);
    bytes
}

fn name(kind: ViewKind) -> String {
    serde_json::to_value(&kind)
        .unwrap()
        .as_str()
        .unwrap()
        .to_string()
}

fn kind_at(path: &Path) -> String {
    name(detect(path, &head_of(path)))
}

fn kind_of(dir: &Path, file: &str, bytes: &[u8]) -> String {
    let path = dir.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, bytes).unwrap();
    kind_at(&path)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

const ZIP_DATE: u16 = ((2026 - 1980) << 9) | (1 << 5) | 1;

fn local_header(out: &mut Vec<u8>, name: &str, data: &[u8], crc: u32) {
    out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
    for v in [20u16, 0, 0, 0, ZIP_DATE] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for v in [crc, data.len() as u32, data.len() as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&(name.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(data);
}

fn central_entry(out: &mut Vec<u8>, name: &str, len: u32, crc: u32, offset: u32) {
    out.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
    for v in [20u16, 20, 0, 0, 0, ZIP_DATE] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for v in [crc, len, len] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for v in [name.len() as u16, 0, 0, 0, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&offset.to_le_bytes());
    out.extend_from_slice(name.as_bytes());
}

fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let crc = crc32(data);
        let offset = out.len() as u32;
        local_header(&mut out, name, data, crc);
        central_entry(&mut central, name, data.len() as u32, crc, offset);
    }
    let central_at = out.len() as u32;
    let central_len = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    let count = entries.len() as u16;
    for v in [0u16, 0, count, count] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&central_len.to_le_bytes());
    out.extend_from_slice(&central_at.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

const XML: &[u8] = b"<?xml version=\"1.0\"?><fake/>";
const ODS: &[u8] = b"application/vnd.oasis.opendocument.spreadsheet";

fn ole_header() -> Vec<u8> {
    let mut bytes = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    bytes.resize(1024, 0);
    bytes
}

const FREE: u32 = 0xFFFF_FFFF;
const END: u32 = 0xFFFF_FFFE;

fn put(out: &mut [u8], at: usize, value: u32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn cfb_entry(name: &str, kind: u8, right: u32, child: u32, start: u32, size: u32) -> Vec<u8> {
    let mut entry = vec![0u8; 128];
    let units: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    entry[..units.len()].copy_from_slice(&units);
    let len = if name.is_empty() {
        0
    } else {
        units.len() as u16 + 2
    };
    entry[64..66].copy_from_slice(&len.to_le_bytes());
    entry[66] = kind;
    entry[67] = 1;
    put(&mut entry, 68, FREE);
    put(&mut entry, 72, right);
    put(&mut entry, 76, child);
    put(&mut entry, 116, start);
    put(&mut entry, 120, size);
    entry
}

// A version 3 compound file: one FAT sector, one directory sector, then a 4,096-byte stream
// for each name.
fn compound(names: &[&str]) -> Vec<u8> {
    assert!(names.len() <= 3);
    let mut out = vec![0u8; 512];
    out[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    for (at, v) in [(24, 0x003Eu16), (26, 3), (28, 0xFFFE), (30, 9), (32, 6)] {
        out[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    for (at, v) in [(44, 1), (48, 1), (56, 4096), (60, END), (68, END)] {
        put(&mut out, at, v);
    }
    put(&mut out, 76, 0);
    for i in 1..109 {
        put(&mut out, 76 + i * 4, FREE);
    }
    let mut fat = vec![FREE; 128];
    fat[0] = 0xFFFF_FFFD;
    fat[1] = END;
    for (i, slot) in fat.iter_mut().enumerate().skip(2).take(8 * names.len()) {
        *slot = if (i - 2) % 8 == 7 { END } else { i as u32 + 1 };
    }
    out.extend(fat.iter().flat_map(|v| v.to_le_bytes()));
    let child = if names.is_empty() { FREE } else { 1 };
    out.extend(cfb_entry("Root Entry", 5, FREE, child, END, 0));
    for (i, name) in names.iter().enumerate() {
        let right = if i + 1 < names.len() {
            i as u32 + 2
        } else {
            FREE
        };
        out.extend(cfb_entry(name, 2, right, FREE, 2 + 8 * i as u32, 4096));
    }
    for _ in names.len()..3 {
        out.extend(cfb_entry("", 0, FREE, FREE, 0, 0));
    }
    for _ in names {
        out.extend(b"fake".repeat(1024));
    }
    out
}

#[test]
fn kinds_come_from_bytes() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for (file, kind) in [
        ("alpha.csv", "table"),
        ("beta.tsv", "table"),
        ("gamma.xlsx", "table"),
        ("delta.ods", "table"),
        ("epsilon-gzip.parquet", "table"),
        ("epsilon-zstd.parquet", "table"),
        ("iota.pdf", "pdf"),
        ("nu.png", "image"),
        ("nu.jpg", "image"),
        ("nu.gif", "image"),
        ("nu.webp", "image"),
        ("nu.bmp", "image"),
        ("nu.ico", "image"),
        ("nu.avif", "image"),
        ("nu.tiff", "image"),
        ("nu.heic", "image"),
        ("nu.svg", "image"),
        ("hostile.svg", "image"),
        ("zeta.ipynb", "notebook"),
        ("eta.docx", "docx"),
        ("theta.pptx", "pptx"),
        ("hostile.html", "html"),
        ("nu.jp2", "other"),
    ] {
        assert_eq!(kind_at(&fixture(file)), kind, "{file}");
    }
    let table = b"a\tb\n1\t2\n";
    let pdf_late = b"fake preamble...\n%PDF-1.7\n%fake\n";
    let mut binary = b"FAKEBIN".to_vec();
    binary.extend_from_slice(&[0, 1, 2, 3, 0, 255]);
    let mut binary_md = b"# Title".to_vec();
    binary_md.push(0);
    let ole = ole_header();
    let book = compound(&["Workbook"]);
    let cases: &[(&str, &[u8], &str)] = &[
        ("cells.tab", table, "table"),
        ("late.pdf", pdf_late, "pdf"),
        ("legacy.xls", &book, "table"),
        ("bare.xls", &ole, "other"),
        ("notes.md", b"# Fake notes\n", "markdown"),
        ("notes.markdown", b"# Fake notes\n", "markdown"),
        ("notes.mdown", b"# Fake notes\n", "markdown"),
        ("page.html", b"<!doctype html><p>fake</p>", "html"),
        ("page.htm", b"<p>fake</p>", "html"),
        (
            "page.xhtml",
            b"<html xmlns=\"http://www.w3.org/1999/xhtml\"></html>",
            "html",
        ),
        ("main.rs", b"fn main() {}\n", "code"),
        ("LICENSE", b"Fake licence text\n", "code"),
        ("blob.bin", &binary, "other"),
        ("binary.md", &binary_md, "other"),
    ];
    for (file, bytes, kind) in cases {
        assert_eq!(kind_of(dir, file, bytes), *kind, "{file}");
    }
    let book = stored_zip(&[("xl/workbook.xml", XML)]);
    assert_eq!(kind_of(dir, "book.xlsx", &book), "table");
    media_types_follow_the_kind();
}

fn media_types_follow_the_kind() {
    for (file, media) in [
        ("nu.png", "image/png"),
        ("nu.jpg", "image/jpeg"),
        ("nu.gif", "image/gif"),
        ("nu.webp", "image/webp"),
        ("nu.bmp", "image/bmp"),
        ("nu.avif", "image/avif"),
        ("nu.tiff", "image/tiff"),
        ("nu.heic", "image/heic"),
        ("nu.svg", "image/svg+xml"),
        ("iota.pdf", "application/pdf"),
    ] {
        let path = fixture(file);
        let head = head_of(&path);
        assert_eq!(
            media_type(detect(&path, &head), &head),
            Some(media),
            "{file}"
        );
    }
    let ico = fixture("nu.ico");
    let head = head_of(&ico);
    let media = media_type(detect(&ico, &head), &head).unwrap();
    assert!(media.starts_with("image/"), "{media}");
    for file in ["alpha.csv", "zeta.ipynb", "eta.docx", "hostile.html"] {
        let path = fixture(file);
        let head = head_of(&path);
        assert_eq!(media_type(detect(&path, &head), &head), None, "{file}");
    }
}

#[test]
fn misleading_names() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let png = fs::read(fixture("nu.png")).unwrap();
    let pdf = fs::read(fixture("iota.pdf")).unwrap();
    assert_eq!(kind_of(dir, "alpha.txt", &png), "image");
    assert_eq!(kind_of(dir, "beta.png", b"plain fake text\n"), "code");
    assert_eq!(
        kind_of(
            dir,
            "gamma.svg",
            b"<!doctype html><html><body>fake</body></html>"
        ),
        "code"
    );
    assert_eq!(kind_of(dir, "delta.docx", &pdf), "pdf");
    assert_eq!(kind_of(dir, "epsilon.xls", &ole_header()), "other");
}

#[test]
fn svg_needs_an_svg_root() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let svg = b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\"><rect width=\"8\" height=\"8\"/></svg>\n";
    assert_eq!(kind_of(dir, "good.svg", svg), "image");
    let html = b"<html><body><svg xmlns=\"http://www.w3.org/2000/svg\"></svg></body></html>";
    assert_eq!(kind_of(dir, "bad.svg", html), "code");
}

#[test]
fn zip_kinds_by_part() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let types: (&str, &[u8]) = ("[Content_Types].xml", XML);
    for (i, (part, kind)) in [
        ("word/document.xml", "docx"),
        ("ppt/presentation.xml", "pptx"),
        ("xl/workbook.xml", "table"),
        ("xl/workbook.bin", "table"),
        ("docs/readme.txt", "other"),
    ]
    .into_iter()
    .enumerate()
    {
        let zip = stored_zip(&[types, (part, XML), ("docProps/app.xml", XML)]);
        assert_eq!(kind_of(dir, &format!("case-{i}.zip"), &zip), kind, "{part}");
    }
    let ods = stored_zip(&[("mimetype", ODS), ("content.xml", XML)]);
    assert_eq!(kind_of(dir, "sheet.zip", &ods), "table");

    assert_eq!(MAX_ZIP_ENTRIES, 10_000);
    let names: Vec<String> = (0..MAX_ZIP_ENTRIES).map(|i| format!("f/{i}.xml")).collect();
    let mut entries: Vec<(&str, &[u8])> = vec![("word/document.xml", XML)];
    entries.extend(names.iter().map(|n| (n.as_str(), &b"x"[..])));
    assert_eq!(entries.len(), MAX_ZIP_ENTRIES + 1);
    assert_eq!(kind_of(dir, "huge.docx", &stored_zip(&entries)), "other");
}

#[test]
fn text_versus_binary() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    assert_eq!(
        kind_of(dir, "utf8.txt", "h\u{e9}llo, fake \u{2713}\n".as_bytes()),
        "code"
    );
    let mut le = vec![0xFF, 0xFE];
    le.extend("h\u{e9}llo\r\n".encode_utf16().flat_map(u16::to_le_bytes));
    assert_eq!(kind_of(dir, "utf16le.txt", &le), "code");
    let mut be = vec![0xFE, 0xFF];
    be.extend("h\u{e9}llo\n".encode_utf16().flat_map(u16::to_be_bytes));
    assert_eq!(kind_of(dir, "utf16be.txt", &be), "code");

    let mut nul = b"looks like text".to_vec();
    nul.push(0);
    nul.extend_from_slice(b"but is not");
    assert_eq!(kind_of(dir, "nul.txt", &nul), "other");

    let mut split = vec![b'a'; HEAD - 1];
    split.extend_from_slice("\u{e9}\n".as_bytes());
    assert_eq!(kind_of(dir, "split.txt", &split), "code");

    let mut late_nul = vec![b'a'; HEAD + 100];
    late_nul.push(0);
    assert_eq!(kind_of(dir, "late.txt", &late_nul), "code");
}

#[test]
fn notebooks_by_name_and_brace() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut nb = String::from("  \n{\n \"cells\": [\n");
    let mut i = 0;
    while nb.len() < 100_000 {
        nb.push_str(&format!(
            "  {{\"cell_type\": \"markdown\", \"metadata\": {{}}, \"source\": [\"fake cell {i}\"]}},\n"
        ));
        i += 1;
    }
    nb.push_str("  {\"cell_type\": \"raw\", \"metadata\": {}, \"source\": []}\n ],\n");
    nb.push_str(" \"metadata\": {},\n \"nbformat_minor\": 5,\n \"nbformat\": 4\n}\n");
    assert!(nb.len() >= 100_000);
    assert_eq!(kind_of(dir, "big.ipynb", nb.as_bytes()), "notebook");
    assert_eq!(kind_of(dir, "list.ipynb", b"[1, 2, 3]\n"), "code");
}

#[test]
fn language_hints() {
    assert_eq!(
        language_hint(Path::new("Dockerfile")).as_deref(),
        Some("dockerfile")
    );
    assert_eq!(
        language_hint(Path::new("Makefile")).as_deref(),
        Some("makefile")
    );
    assert_eq!(
        language_hint(Path::new("src/beta.TS")).as_deref(),
        Some("ts")
    );
    assert_eq!(
        language_hint(Path::new(".gitignore")).as_deref(),
        Some("gitignore")
    );
    assert_eq!(language_hint(Path::new("README")), None);
}

#[test]
fn limits_per_kind() {
    assert_eq!(TEXT_LIMIT, 10 * 1024 * 1024);
    assert_eq!(IMAGE_LIMIT, 64 * 1024 * 1024);
    assert_eq!(PDF_LIMIT, 200 * 1024 * 1024);
    assert_eq!(DOCX_LIMIT, 50 * 1024 * 1024);
    assert_eq!(NOTEBOOK_LIMIT, 64 * 1024 * 1024);
    assert_eq!(PPTX_LIMIT, 200 * 1024 * 1024);
    for kind in [ViewKind::Code, ViewKind::Markdown, ViewKind::Html] {
        assert_eq!(limit_for(kind), Some(TEXT_LIMIT));
    }
    assert_eq!(limit_for(ViewKind::Image), Some(IMAGE_LIMIT));
    assert_eq!(limit_for(ViewKind::Pdf), Some(PDF_LIMIT));
    assert_eq!(limit_for(ViewKind::Docx), Some(DOCX_LIMIT));
    assert_eq!(limit_for(ViewKind::Notebook), Some(NOTEBOOK_LIMIT));
    assert_eq!(limit_for(ViewKind::Pptx), Some(PPTX_LIMIT));
    assert_eq!(limit_for(ViewKind::Table), None);

    let tmp = tempfile::tempdir().unwrap();
    let dir = fs::canonicalize(tmp.path()).unwrap();
    let state = ViewerState::default();
    let links = ResolvedPaths::new(8);
    let known = [dir.clone()];
    for (file, len, too_large) in [
        ("over.txt", TEXT_LIMIT + 1, true),
        ("at.txt", TEXT_LIMIT, false),
    ] {
        let path = dir.join(file);
        fs::write(&path, vec![b'a'; len as usize]).unwrap();
        let (id, granted) = match state.admit(path.to_str().unwrap(), &links, &known) {
            Ok(v) => v,
            Err(e) => panic!("{file}: {e}"),
        };
        let facts = file_facts(id, &granted, &known).unwrap();
        assert_eq!(facts.too_large, too_large, "{file}");
        assert_eq!(facts.bytes, len, "{file}");
        assert_eq!(name(facts.kind), "code", "{file}");
    }
}

#[test]
fn isolated_formats_are_tables() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let tables = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/viewers-4b/tables");
    for file in [
        "phi.xls",
        "phi.xlsb",
        "phi.ods",
        "wide.parquet",
        "bomb.parquet",
    ] {
        let bytes = fs::read(tables.join(file)).unwrap();
        assert_eq!(kind_of(dir, file, &bytes), "table", "{file}");
        for misleading in ["notes.txt", "report.docx", "blob.bin", "sheet.xlsx"] {
            let name = format!("{file}-{misleading}");
            assert_eq!(kind_of(dir, &name, &bytes), "table", "{name}");
        }
    }

    let cases: &[(&str, Vec<u8>, &str)] = &[
        ("workbook.xls", compound(&["Workbook"]), "table"),
        ("book.bin", compound(&["Book"]), "table"),
        ("second.dat", compound(&["Fake", "Workbook"]), "table"),
        ("words.xls", compound(&["WordDocument"]), "other"),
        ("empty.xls", compound(&[]), "other"),
        (
            "binary.zip",
            stored_zip(&[("[Content_Types].xml", XML), ("xl/workbook.bin", XML)]),
            "table",
        ),
        (
            "spreadsheet.bin",
            stored_zip(&[("mimetype", ODS), ("content.xml", XML)]),
            "table",
        ),
        (
            "late-mimetype.ods",
            stored_zip(&[("content.xml", XML), ("mimetype", ODS)]),
            "other",
        ),
        (
            "text.ods",
            stored_zip(&[
                ("mimetype", b"application/vnd.oasis.opendocument.text"),
                ("content.xml", XML),
            ]),
            "other",
        ),
    ];
    for (file, bytes, kind) in cases {
        assert_eq!(kind_of(dir, file, bytes), *kind, "{file}");
    }

    let text: &[(&str, &[u8])] = &[
        ("notes.xls", b"name,amount\nfake,1\n"),
        ("notes.xlsb", b"fake notes, not a workbook\n"),
        ("notes.ods", b"fake notes, not a spreadsheet\n"),
        ("notes.parquet", b"PAR1 fake notes, not columns\n"),
    ];
    for (file, bytes) in text {
        assert_eq!(kind_of(dir, file, bytes), "code", "{file}");
    }
}
