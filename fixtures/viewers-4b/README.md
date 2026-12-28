# Fixtures for the viewers follow-up (Plan 4b)

Made by P4-S2 (`docs/spikes/s10-viewers-follow-up-probe.md`). Every file is synthetic: the names,
values and texts are invented, and each was written by one of the scripts below, whose sources
follow. Read-only for every lane. The JSON, CSS and JavaScript files were then formatted with the
repository's formatter (`npx biome format --write fixtures/viewers-4b`), which changes only
whitespace.

| File | What it is | Made by |
| --- | --- | --- |
| `tables/wide.parquet` | 40 columns (int64 ids, doubles, UTF-8 labels, booleans, dates; every 17th value null), 4 row groups of 400 rows, zstd | `p4b-gen` |
| `tables/bomb.parquet` | one UTF-8 column whose dictionary page holds 1,100 distinct values of 64 KiB (about 69 MiB decoded) in 11,648 bytes; ends a reader capped at 64 MiB, reads under 1 GiB | `p4b-gen` |
| `tables/phi.xls` | an honest BIFF8 workbook: sheet `alpha` (a header row; text, numbers, dates formatted `yyyy-mm-dd`, booleans) and sheet `beta` (text) | `make_sheets.py` (xlwt 1.3.0, BSD) |
| `tables/phi.xlsb` | the same two sheets as binary records, plus a row with `#DIV/0!`; shared strings and a date style | `make_sheets.py` (records written by hand) |
| `tables/phi.ods` | the same two sheets in OpenDocument | `make_sheets.py` |
| `pdf/omicron-cmap.pdf` | one page: a Latin line in Helvetica and a Japanese line ("fake text") in a font that is not embedded, encoded through the standard map `UniJIS-UCS2-H` (its Unicode through `Adobe-Japan1-UCS2`) | `make_pdfs.py` |
| `pdf/pi-outline.pdf` | three pages and an outline: an item with a nested item and a third level, an item with a named destination (`chapter-three`), and an item that links to `https://example.invalid/fake-outline-link` | `make_pdfs.py` |
| `slides/rho-layout.pptx` | placeholders that take their place from the layout (body) and the master (title), the master's text styles, theme colours with `lumMod` and `lumOff`, a rounded box | `make_decks.py` (python-pptx 1.0.2, MIT) |
| `slides/sigma-shapes.pptx` | a group with its own offset and extents (children at half scale), a table with a column span and a row span, a cropped picture, a background picture, a hidden slide with a solid background and a rotated, flipped box with an outline | `make_decks.py` |
| `slides/tau-content.pptx` | alternate content (a `p14` choice and a fallback), a chart, speaker notes | `make_decks.py` |
| `slides/<deck>.layout.json` | the deck's expected layout in the spec's `SlideLayoutDeck` shape, written by hand from the XML (see the spike's source table); not produced by any code under test | by hand |
| `notebooks/upsilon-widgets.ipynb` | widget state (schema version 2) with one model of each listed kind, boxes, tabs, accordions, an output widget, an image with a buffer, a loop (`f…32` ↔ `f…33`), a model not drawn (`FakeChartModel`), a view of a missing model, two views in one cell | `make_notebooks.py` |
| `notebooks/upsilon-no-state.ipynb` | a widget view with no `metadata.widgets` at all | `make_notebooks.py` |
| `notebooks/phi-ansi.ipynb` | stream output with the 16 colours, 256 and true colours, bold, italic, underline, resets, a carriage return, cursor and private sequences, an OSC title and a broken code; a coloured `text/plain` result; a coloured traceback; coloured standard error | `make_notebooks.py` |
| `html/site/index.html` and its folder | a page with every reference kind: stylesheets (relative, remote, protocol-relative, outside the root), `@import` three levels deep and one past it, `url()` in style elements and attributes, `img` `src` and `srcset` (relative and remote first), `picture`, `input type=image`, `video poster`, SVG `image`, fonts, `<base>`, scripts, frames, objects, embeds, media, a stylesheet holding `</style>` (`css/closer.css`), a `data:` image | `make_html.py` |
| `html/site/escapes.html` | `style` attributes with escaped forms: an escaped function name, an escape inside `url`, a hex escape, `image-set()` strings, upper-case `URL(`, an escaped line break | `make_html.py` |
| `html/outside/` | files beside the root, which no reference may load | `make_html.py` |
| `hunks/<case>.json` | `git_file_diff_full`'s `FileDiff` for a synthetic repository (below), as the host serialises it (`op` `" "`, `"-"` or `"+"`), with each hunk's `changes` and a top-level `reverts` list | `repos.py`, the dump test, then `hunks.py` |

The hunk cases: `crlf` (CRLF line ends, a change and an appended line), `no-eol` (no final line
end before or after; the last line's end is part of the change), `first-last` (changes at the
first and the last line), `added` (an untracked file, `-0,0 +1,3`), `one-apart` (two changes with
one unchanged line between), `three` (three changes in one whole-file hunk: two replacements and
a pure removal), `utf16-attr` (UTF-16 with a BOM and `*.txt working-tree-encoding=UTF-16LE-BOM`:
text hunks), `utf16-plain` (the same file without the attribute: binary, no hunks).

A change is one run of the hunk's lines by Plan 4's `runs()` rule (`model.ts`): `index` is its
first line in `Hunk.lines`; `removed` and `added` its counts; `oldStart` is the old line number of
its first removed line, or, with none removed, the number of old lines before it (git's
convention), and `newStart` the same on the new side; `fingerprint` is the hex SHA-256 of
`oldStart`, then `-` and each removed line's text, then `+` and each added line's text, joined by
`\n` (UTF-8). Each `reverts` entry is the file's whole text after a reject of that change alone,
with the line ends of the working file and, for the lines put back, the last commit's.

## Scripts

Run from `/tmp` with a temporary `HOME`; outputs go to the folders above.

### `p4b-gen` (Rust, `parquet` 57.3.3)

`cargo run --release -- <tables folder>`. The `hostile` mode writes Plan 4's zstd page bomb to
`/tmp` for E1; it is not a fixture.

`Cargo.toml`:

```toml
[package]
name = "p4b-gen"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
zstd = { version = "0.13.6", default-features = false }
parquet = { version = "=57.3.3", default-features = false, features = ["zstd", "snap"] }

[workspace]
```

`main.rs`:

```rust
//! Writes the synthetic Parquet fixtures of `fixtures/viewers-4b/tables/`.
use std::fs::File;
use std::sync::Arc;

use parquet::basic::{Compression, ZstdLevel};
use parquet::data_type::{BoolType, ByteArray, ByteArrayType, DoubleType, Int32Type, Int64Type};
use parquet::file::properties::{EnabledStatistics, WriterProperties};
use parquet::file::writer::SerializedFileWriter;
use parquet::schema::parser::parse_message_type;

const GROUPS: usize = 4;
const ROWS: usize = 400;

fn wide(path: &str) {
    let mut fields = String::from("message wide {\n");
    for c in 0..40 {
        let line = match c % 5 {
            0 => format!("  REQUIRED INT64 c{c:02}_id;\n"),
            1 => format!("  OPTIONAL DOUBLE c{c:02}_amount;\n"),
            2 => format!("  OPTIONAL BYTE_ARRAY c{c:02}_label (UTF8);\n"),
            3 => format!("  OPTIONAL BOOLEAN c{c:02}_flag;\n"),
            _ => format!("  OPTIONAL INT32 c{c:02}_day (DATE);\n"),
        };
        fields.push_str(&line);
    }
    fields.push('}');
    let schema = Arc::new(parse_message_type(&fields).unwrap());
    let props = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::ZSTD(ZstdLevel::try_new(9).unwrap()))
            .set_statistics_enabled(EnabledStatistics::None)
            .build(),
    );
    let mut w = SerializedFileWriter::new(File::create(path).unwrap(), schema, props).unwrap();
    let words = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta"];
    for g in 0..GROUPS {
        let mut rg = w.next_row_group().unwrap();
        let mut c = 0;
        while let Some(mut col) = rg.next_column().unwrap() {
            let base = (g * ROWS) as i64;
            let defs: Vec<i16> = (0..ROWS).map(|r| i16::from((r + c) % 17 != 0)).collect();
            let present = |r: &usize| (r + c) % 17 != 0;
            match c % 5 {
                0 => {
                    let v: Vec<i64> = (0..ROWS as i64).map(|r| base + r + 1).collect();
                    col.typed::<Int64Type>().write_batch(&v, None, None).unwrap();
                }
                1 => {
                    let v: Vec<f64> = (0..ROWS).filter(present)
                        .map(|r| ((base as usize + r) * 37 % 1000) as f64 / 4.0).collect();
                    col.typed::<DoubleType>().write_batch(&v, Some(&defs), None).unwrap();
                }
                2 => {
                    let v: Vec<ByteArray> = (0..ROWS).filter(present)
                        .map(|r| ByteArray::from(format!("{}-{}", words[(r + c) % 8], base as usize + r).as_str()))
                        .collect();
                    col.typed::<ByteArrayType>().write_batch(&v, Some(&defs), None).unwrap();
                }
                3 => {
                    let v: Vec<bool> = (0..ROWS).filter(present).map(|r| (r + g) % 3 == 0).collect();
                    col.typed::<BoolType>().write_batch(&v, Some(&defs), None).unwrap();
                }
                _ => {
                    let v: Vec<i32> = (0..ROWS).filter(present)
                        .map(|r| 20_000 + ((base as usize + r) % 3650) as i32).collect();
                    col.typed::<Int32Type>().write_batch(&v, Some(&defs), None).unwrap();
                }
            }
            col.close().unwrap();
            c += 1;
        }
        rg.close().unwrap();
    }
    w.close().unwrap();
}

/// One column whose dictionary page holds 1,100 distinct values of 64 KiB each (about 69 MiB
/// decoded) that zstd packs into a few kilobytes.
fn bomb(path: &str) {
    let schema = Arc::new(parse_message_type("message bomb { REQUIRED BYTE_ARRAY v (UTF8); }").unwrap());
    let props = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::ZSTD(ZstdLevel::try_new(19).unwrap()))
            .set_dictionary_page_size_limit(256 << 20)
            .set_data_page_size_limit(256 << 20)
            .set_statistics_enabled(EnabledStatistics::None)
            .build(),
    );
    let mut w = SerializedFileWriter::new(File::create(path).unwrap(), schema, props).unwrap();
    let mut rg = w.next_row_group().unwrap();
    let mut col = rg.next_column().unwrap().unwrap();
    let filler = "x".repeat(64 * 1024 - 8);
    let v: Vec<ByteArray> = (0..1100).map(|i| ByteArray::from(format!("{i:08}{filler}").as_str())).collect();
    col.typed::<ByteArrayType>().write_batch(&v, None, None).unwrap();
    col.close().unwrap();
    rg.close().unwrap();
    w.close().unwrap();
}

fn varint(mut value: u64, out: &mut Vec<u8>) {
    while value >= 0x80 {
        out.push((value as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn int(out: &mut Vec<u8>, delta: u8, kind: u8, value: i64) {
    out.push((delta << 4) | kind);
    varint(((value << 1) ^ (value >> 63)) as u64, out);
}

/// Plan 4's hand-built zstd page bomb (as `parquet_bombs.rs` builds it), declared `declared`.
fn zstd_bomb(path: &str, declared: usize, body_zeros: usize) {
    let values = (declared / 8) as i64;
    let mut enc = zstd::stream::write::Encoder::new(Vec::new(), 1).unwrap();
    let chunk = vec![0u8; 1 << 20];
    let mut left = body_zeros;
    while left > 0 {
        let n = left.min(1 << 20);
        std::io::Write::write_all(&mut enc, &chunk[..n]).unwrap();
        left -= n;
    }
    let body = enc.finish().unwrap();
    let mut header = Vec::new();
    int(&mut header, 1, 5, 0);
    int(&mut header, 1, 5, declared as i64);
    int(&mut header, 1, 5, body.len() as i64);
    header.push(0x2c);
    for (d, v) in [(1, values), (1, 0), (1, 3), (1, 3)] {
        int(&mut header, d, 5, v);
    }
    header.extend([0x00, 0x00]);
    let mut bytes = b"PAR1".to_vec();
    bytes.extend(header);
    bytes.extend_from_slice(&body);
    let chunk_len = bytes.len() as i64 - 4;
    let mut meta = Vec::new();
    int(&mut meta, 1, 5, 1);
    meta.extend([0x19, 0x2c, 0x48, 1, b't']);
    int(&mut meta, 1, 5, 1);
    meta.extend([0x00, 0x15, 0x04, 0x25, 0x00, 0x18, 1, b'n', 0x00]);
    int(&mut meta, 1, 6, values);
    meta.extend([0x19, 0x1c, 0x19, 0x1c]);
    int(&mut meta, 2, 6, 4);
    meta.extend([0x1c, 0x15, 0x04, 0x19, 0x25, 0x00, 0x06, 0x19, 0x18, 1, b'n']);
    int(&mut meta, 1, 5, 6);
    int(&mut meta, 1, 6, values);
    int(&mut meta, 1, 6, chunk_len);
    int(&mut meta, 1, 6, chunk_len);
    int(&mut meta, 2, 6, 4);
    meta.extend([0x00, 0x00]);
    int(&mut meta, 1, 6, chunk_len);
    int(&mut meta, 1, 6, values);
    meta.extend([0x00, 0x00]);
    bytes.extend_from_slice(&meta);
    bytes.extend((meta.len() as u32).to_le_bytes());
    bytes.extend(b"PAR1");
    std::fs::write(path, bytes).unwrap();
}

fn main() {
    let out = std::env::args().nth(1).expect("output folder");
    if std::env::args().nth(2).as_deref() == Some("hostile") {
        zstd_bomb(&format!("{out}/zstd-bomb.parquet"), 1536 << 20, 1536 << 20);
        return;
    }
    wide(&format!("{out}/wide.parquet"));
    bomb(&format!("{out}/bomb.parquet"));
}
```

### `make_sheets.py`

`python make_sheets.py <tables folder>` with xlwt 1.3.0 installed in a virtual environment under
`/tmp`.

`make_sheets.py`:

```python
"""Writes the honest workbooks of fixtures/viewers-4b/tables/: phi.xls with xlwt 1.3.0 (BSD),
phi.xlsb by hand from MS-XLSB records, phi.ods by hand (standard library otherwise)."""
import datetime, io, struct, sys, zipfile
import xlwt

OUT = sys.argv[1]
ALPHA = [["name", "amount", "day", "flag"],
         ["fake-one", 12.5, datetime.date(2026, 1, 2), True],
         ["fake-two", -3, datetime.date(2026, 2, 3), False],
         ["fake-three", 1000000, datetime.date(2026, 3, 4), True]]
BETA = [["only", "text"], ["x", "y"]]

# .xls (BIFF8 in a compound file)
wb = xlwt.Workbook()
date = xlwt.easyxf(num_format_str="yyyy-mm-dd")
for name, rows in (("alpha", ALPHA), ("beta", BETA)):
    ws = wb.add_sheet(name)
    for r, row in enumerate(rows):
        for c, v in enumerate(row):
            ws.write(r, c, v, date) if isinstance(v, datetime.date) else ws.write(r, c, v)
wb.save(f"{OUT}/phi.xls")

# .xlsb
def rec(typ, payload=b""):
    head = bytes([typ]) if typ < 0x80 else bytes([(typ & 0x7F) | 0x80, typ >> 7])
    n, size = len(payload), b""
    while True:
        b = n & 0x7F
        n >>= 7
        size += bytes([b | (0x80 if n else 0)])
        if not n:
            break
    return head + size + payload

wide = lambda s: struct.pack("<I", len(s)) + s.encode("utf-16-le")
strings = sorted({v for rows in (ALPHA, BETA) for row in rows for v in row if isinstance(v, str)})
serial = lambda d: (d - datetime.date(1899, 12, 30)).days

def sheet(rows):
    out = rec(0x0081) + rec(0x0094, struct.pack("<IIII", 0, len(rows) - (0 if rows is ALPHA else 1), 0, max(len(r) for r in rows) - 1)) + rec(0x0091)
    for r, row in enumerate(rows):
        out += rec(0x0000, struct.pack("<I", r) + b"\x00" * 13)
        for c, v in enumerate(row):
            style = lambda i: struct.pack("<I", i)[:3] + b"\x00"
            if isinstance(v, bool):
                out += rec(0x0004, struct.pack("<I", c) + style(0) + bytes([v]))
            elif isinstance(v, str):
                out += rec(0x0007, struct.pack("<I", c) + style(0) + struct.pack("<I", strings.index(v)))
            elif isinstance(v, datetime.date):
                out += rec(0x0005, struct.pack("<I", c) + style(1) + struct.pack("<d", serial(v)))
            else:
                out += rec(0x0005, struct.pack("<I", c) + style(0) + struct.pack("<d", float(v)))
    if rows is ALPHA:
        out += rec(0x0000, struct.pack("<I", len(rows)) + b"\x00" * 13)
        out += rec(0x0006, struct.pack("<I", 0) + b"\x00" * 4 + wide("error row"))
        out += rec(0x0003, struct.pack("<I", 1) + b"\x00" * 4 + b"\x07")
    return out + rec(0x0092) + rec(0x0082)

workbook = (rec(0x0083) + rec(0x0099, b"\x00" * 12) + rec(0x008F)
            + rec(0x009C, struct.pack("<II", 0, 1) + wide("rId1") + wide("alpha"))
            + rec(0x009C, struct.pack("<II", 0, 2) + wide("rId2") + wide("beta"))
            + rec(0x0090) + rec(0x0084))
styles = rec(0x0267, struct.pack("<I", 0)) + rec(0x0268) + rec(0x0269, struct.pack("<I", 2)) \
    + rec(0x002F, struct.pack("<HH", 0xFFFF, 0) + b"\x00" * 12) \
    + rec(0x002F, struct.pack("<HH", 0, 14) + b"\x00" * 12) + rec(0x026A)
sst = rec(0x009F, struct.pack("<II", len(strings), len(strings))) \
    + b"".join(rec(0x0013, b"\x00" + wide(s)) for s in strings) + rec(0x00A0)
R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
ct = ('<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
      '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
      '<Default Extension="bin" ContentType="application/vnd.ms-excel.sheet.binary.macroEnabled.main"/>'
      '<Override PartName="/xl/worksheets/sheet1.bin" ContentType="application/vnd.ms-excel.worksheet"/>'
      '<Override PartName="/xl/worksheets/sheet2.bin" ContentType="application/vnd.ms-excel.worksheet"/>'
      '<Override PartName="/xl/styles.bin" ContentType="application/vnd.ms-excel.styles"/>'
      '<Override PartName="/xl/sharedStrings.bin" ContentType="application/vnd.ms-excel.sharedStrings"/></Types>')
rels = (f'<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        f'<Relationship Id="rId1" Type="{R}/officeDocument" Target="xl/workbook.bin"/></Relationships>')
wbrels = (f'<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
          f'<Relationship Id="rId1" Type="{R}/worksheet" Target="worksheets/sheet1.bin"/>'
          f'<Relationship Id="rId2" Type="{R}/worksheet" Target="worksheets/sheet2.bin"/>'
          f'<Relationship Id="rId3" Type="{R}/styles" Target="styles.bin"/>'
          f'<Relationship Id="rId4" Type="{R}/sharedStrings" Target="sharedStrings.bin"/></Relationships>')
with zipfile.ZipFile(f"{OUT}/phi.xlsb", "w", zipfile.ZIP_DEFLATED) as z:
    for name, data in (("[Content_Types].xml", ct), ("_rels/.rels", rels), ("xl/workbook.bin", workbook),
                       ("xl/_rels/workbook.bin.rels", wbrels), ("xl/worksheets/sheet1.bin", sheet(ALPHA)),
                       ("xl/worksheets/sheet2.bin", sheet(BETA)), ("xl/styles.bin", styles),
                       ("xl/sharedStrings.bin", sst)):
        z.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), data, zipfile.ZIP_DEFLATED)

# .ods
def cell(v):
    if isinstance(v, bool):
        return f'<table:table-cell office:value-type="boolean" office:boolean-value="{str(v).lower()}"><text:p>{str(v).upper()}</text:p></table:table-cell>'
    if isinstance(v, datetime.date):
        return f'<table:table-cell office:value-type="date" office:date-value="{v.isoformat()}"><text:p>{v.isoformat()}</text:p></table:table-cell>'
    if isinstance(v, (int, float)):
        return f'<table:table-cell office:value-type="float" office:value="{v}"><text:p>{v}</text:p></table:table-cell>'
    return f'<table:table-cell office:value-type="string"><text:p>{v}</text:p></table:table-cell>'
ns = ('xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" '
      'xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" '
      'xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"')
tables = "".join(f'<table:table table:name="{n}">' + "".join("<table:table-row>" + "".join(cell(v) for v in row)
                 + "</table:table-row>" for row in rows) + "</table:table>" for n, rows in (("alpha", ALPHA), ("beta", BETA)))
content = (f'<?xml version="1.0" encoding="UTF-8"?><office:document-content {ns} office:version="1.2">'
           f'<office:body><office:spreadsheet>{tables}</office:spreadsheet></office:body></office:document-content>')
manifest = ('<?xml version="1.0" encoding="UTF-8"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0">'
            '<manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/>'
            '<manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/></manifest:manifest>')
with zipfile.ZipFile(f"{OUT}/phi.ods", "w") as z:
    z.writestr(zipfile.ZipInfo("mimetype", (2026, 1, 1, 0, 0, 0)), "application/vnd.oasis.opendocument.spreadsheet")
    z.writestr(zipfile.ZipInfo("content.xml", (2026, 1, 1, 0, 0, 0)), content, zipfile.ZIP_DEFLATED)
    z.writestr(zipfile.ZipInfo("META-INF/manifest.xml", (2026, 1, 1, 0, 0, 0)), manifest, zipfile.ZIP_DEFLATED)
```

### `make_pdfs.py`

`python make_pdfs.py <pdf folder>`.

`make_pdfs.py`:

```python
"""Writes the synthetic PDFs of fixtures/viewers-4b/pdf/ (standard library only)."""
import sys

def pdf(objects, root=1):
    out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for i, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += f"{i} 0 obj\n".encode() + body + b"\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    for o in offsets:
        out += f"{o:010d} 00000 n \n".encode()
    out += f"trailer\n<< /Size {len(objects) + 1} /Root {root} 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
    return bytes(out)

def stream(text):
    data = text.encode("latin-1")
    return f"<< /Length {len(data)} >>\nstream\n".encode() + data + b"\nendstream"

def utf16(s):
    return "<" + s.encode("utf-16-be").hex().upper() + ">"

# A Japanese line in a font that is not embedded: the text maps through the standard
# UniJIS-UCS2-H map, and its Unicode through Adobe-Japan1-UCS2, both from the library's maps.
fake = "フェイク テキスト"  # "fake text"
cmap = pdf([
    b"<< /Type /Catalog /Pages 2 0 R >>",
    b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 360 160] /Resources << /Font << /F1 4 0 R /F2 7 0 R >> >> /Contents 5 0 R >>",
    b"<< /Type /Font /Subtype /Type0 /BaseFont /HeiseiMin-W3 /Encoding /UniJIS-UCS2-H /DescendantFonts [6 0 R] >>",
    stream(f"BT /F2 14 Tf 20 120 Td (Synthetic line in Latin script.) Tj ET\nBT /F1 24 Tf 20 60 Td {utf16(fake)} Tj ET"),
    b"<< /Type /Font /Subtype /CIDFontType0 /BaseFont /HeiseiMin-W3 /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 2 >> /FontDescriptor 8 0 R /DW 1000 >>",
    b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    b"<< /Type /FontDescriptor /FontName /HeiseiMin-W3 /Flags 6 /FontBBox [0 -141 1000 859] /ItalicAngle 0 /Ascent 859 /Descent -141 /CapHeight 700 /StemV 80 >>",
])

def page(n, parent=2, font=4, contents=0):
    return f"<< /Type /Page /Parent {parent} 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 {font} 0 R >> >> /Contents {contents} 0 R >>".encode()

def title(s):
    return "(" + s.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)") + ")"

# Objects: 1 catalog, 2 pages, 3-5 pages, 6 font, 7-9 contents, 10 outlines, 11.. items.
outline = pdf([
    b"<< /Type /Catalog /Pages 2 0 R /Outlines 10 0 R /PageMode /UseOutlines /Names << /Dests << /Names [(chapter-three) [5 0 R /XYZ 0 150 0]] >> >> >>",
    b"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>",
    page(1, contents=7), page(2, contents=8), page(3, contents=9),
    b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    stream("BT /F1 18 Tf 20 150 Td (Page one of a synthetic outline) Tj ET"),
    stream("BT /F1 18 Tf 20 150 Td (Page two) Tj ET"),
    stream("BT /F1 18 Tf 20 150 Td (Page three) Tj ET"),
    b"<< /Type /Outlines /First 11 0 R /Last 15 0 R /Count 5 >>",
    f"<< /Title {title('Chapter one')} /Parent 10 0 R /Next 14 0 R /First 12 0 R /Last 12 0 R /Count 2 /Dest [3 0 R /XYZ 0 200 0] >>".encode(),
    f"<< /Title {title('Section 1.1 (nested)')} /Parent 11 0 R /First 13 0 R /Last 13 0 R /Count 1 /Dest [4 0 R /Fit] >>".encode(),
    f"<< /Title {title('Point 1.1.1')} /Parent 12 0 R /Dest [4 0 R /XYZ 0 100 0] >>".encode(),
    f"<< /Title {title('Chapter three, by name')} /Parent 10 0 R /Prev 11 0 R /Next 15 0 R /Dest (chapter-three) >>".encode(),
    f"<< /Title {title('A remote link')} /Parent 10 0 R /Prev 14 0 R /A << /S /URI /URI (https://example.invalid/fake-outline-link) >> >>".encode(),
])
out = sys.argv[1]
open(f"{out}/omicron-cmap.pdf", "wb").write(cmap)
open(f"{out}/pi-outline.pdf", "wb").write(outline)
```

### `make_decks.py`

`python make_decks.py <slides folder>` with python-pptx 1.0.2 (and its `lxml` and `Pillow`) in a
virtual environment under `/tmp`.

`make_decks.py`:

```python
"""Writes the synthetic decks of fixtures/viewers-4b/slides/ with python-pptx 1.0.2 (MIT)."""
import io, sys
from lxml import etree
from PIL import Image
from pptx import Presentation
from pptx.chart.data import CategoryChartData
from pptx.dml.color import RGBColor
from pptx.enum.chart import XL_CHART_TYPE
from pptx.enum.shapes import MSO_SHAPE
from pptx.oxml.ns import qn
from pptx.util import Emu, Pt

OUT = sys.argv[1]
A = "http://schemas.openxmlformats.org/drawingml/2006/main"

def png(w, h, colour):
    b = io.BytesIO()
    Image.new("RGB", (w, h), colour).save(b, "PNG")
    b.seek(0)
    return b

def xfrm(parent, x, y, cx, cy, child=None):
    for e in parent.findall(qn("a:xfrm")):
        parent.remove(e)
    x_ = etree.SubElement(parent, qn("a:xfrm"))
    parent.remove(x_); parent.insert(0, x_)
    etree.SubElement(x_, qn("a:off"), x=str(x), y=str(y))
    etree.SubElement(x_, qn("a:ext"), cx=str(cx), cy=str(cy))
    if child:
        etree.SubElement(x_, qn("a:chOff"), x=str(child[0]), y=str(child[1]))
        etree.SubElement(x_, qn("a:chExt"), cx=str(child[2]), cy=str(child[3]))
    return x_

def scheme_fill(run_or_sppr, scheme, mods, tag="a:solidFill"):
    fill = etree.SubElement(run_or_sppr, qn(tag))
    clr = etree.SubElement(fill, qn("a:schemeClr"), val=scheme)
    for k, v in mods:
        etree.SubElement(clr, qn(f"a:{k}"), val=str(v))
    return fill

# rho: placeholders inherited from the layout and the master, theme colours.
p = Presentation()
layout = p.slide_layouts[1]
body_ph = [s for s in layout.placeholders if s.placeholder_format.idx == 1][0]
xfrm(body_ph._element.spPr, 914400, 1828800, 7315200, 3657600)
s = p.slides.add_slide(layout)
s.shapes.title.text = "Fake quarterly review"
body = [ph for ph in s.placeholders if ph.placeholder_format.idx == 1][0]
tf = body.text_frame
tf.text = "First fake point"
para = tf.add_paragraph(); para.text = "Second fake point"; para.level = 1
tb = s.shapes.add_textbox(Emu(457200), Emu(5715000), Emu(4572000), Emu(457200))
r = tb.text_frame.paragraphs[0].add_run(); r.text = "Darker accent"; r.font.size = Pt(20); r.font.bold = True; r.font.name = "Arial"
rpr = r._r.get_or_add_rPr()
scheme_fill(rpr, "accent1", [("lumMod", 75000)])
latin = rpr.find(qn("a:latin")); rpr.remove(latin); rpr.append(latin)
box = s.shapes.add_shape(MSO_SHAPE.ROUNDED_RECTANGLE, Emu(5486400), Emu(5486400), Emu(2743200), Emu(914400))
sppr = box._element.spPr
for e in sppr.findall(qn("a:solidFill")): sppr.remove(e)
fill = scheme_fill(sppr, "accent2", [("lumMod", 60000), ("lumOff", 40000)])
sppr.remove(fill); sppr.insert(2, fill)
box.line.fill.background()
box._element.remove(box._element.find(qn("p:style")))
p.save(f"{OUT}/rho-layout.pptx")

# sigma: a group with its own offset and extents, a table with merged cells, a cropped picture,
# a background picture, a hidden slide with a solid background and a rotated, flipped shape.
p = Presentation()
s = p.slides.add_slide(p.slide_layouts[6])
g = s.shapes.add_group_shape()
for (x, y, colour, kind) in [(0, 0, "FF0000", MSO_SHAPE.RECTANGLE), (3657600, 1828800, "00B050", MSO_SHAPE.OVAL)]:
    c = g.shapes.add_shape(kind, Emu(x), Emu(y), Emu(3657600), Emu(1828800))
    c.fill.solid(); c.fill.fore_color.rgb = RGBColor.from_string(colour); c.line.fill.background()
    c._element.remove(c._element.find(qn("p:style")))
xfrm(g._element.grpSpPr, 1828800, 1371600, 3657600, 1828800, child=(0, 0, 7315200, 3657600))
t = s.shapes.add_table(3, 3, Emu(1828800), Emu(3886200), Emu(5486400), Emu(1371600)).table
for i in range(3):
    t.columns[i].width = Emu(1828800); t.rows[i].height = Emu(457200)
t.cell(0, 0).merge(t.cell(0, 1)); t.cell(0, 0).text = "Merged across"
t.cell(0, 2).text = "C"
t.cell(1, 0).merge(t.cell(2, 0)); t.cell(1, 0).text = "Merged down"
t.cell(1, 1).text = "B2"; t.cell(1, 2).text = "C2"; t.cell(2, 1).text = "B3"; t.cell(2, 2).text = "C3"
t.cell(1, 1).fill.solid(); t.cell(1, 1).fill.fore_color.rgb = RGBColor(0xFF, 0xF2, 0xCC)
tbl = t._tbl
tblpr = tbl.find(qn("a:tblPr"))
for k in list(tblpr.attrib): del tblpr.attrib[k]
for e in list(tblpr): tblpr.remove(e)
s2 = p.slides.add_slide(p.slide_layouts[6])
pic = s2.shapes.add_picture(png(40, 20, (30, 90, 200)), Emu(914400), Emu(914400), Emu(3657600), Emu(1828800))
pic.crop_left = 0.1; pic.crop_top = 0.2; pic.crop_right = 0.25; pic.crop_bottom = 0.0
_, rid = s2.part.get_or_add_image_part(png(16, 9, (240, 240, 230)))
csld = s2._element.find(qn("p:cSld"))
bg = etree.Element(qn("p:bg")); bgpr = etree.SubElement(bg, qn("p:bgPr"))
bf = etree.SubElement(bgpr, qn("a:blipFill"), dpi="0", rotWithShape="1")
etree.SubElement(bf, qn("a:blip"), {qn("r:embed"): rid})
st = etree.SubElement(bf, qn("a:stretch")); etree.SubElement(st, qn("a:fillRect"))
etree.SubElement(bgpr, qn("a:effectLst"))
csld.insert(0, bg)
s3 = p.slides.add_slide(p.slide_layouts[6])
s3._element.set("show", "0")
csld = s3._element.find(qn("p:cSld"))
bg = etree.Element(qn("p:bg")); bgpr = etree.SubElement(bg, qn("p:bgPr"))
sf = etree.SubElement(bgpr, qn("a:solidFill")); etree.SubElement(sf, qn("a:srgbClr"), val="1F2937")
etree.SubElement(bgpr, qn("a:effectLst")); csld.insert(0, bg)
r = s3.shapes.add_shape(MSO_SHAPE.RECTANGLE, Emu(2743200), Emu(2286000), Emu(3657600), Emu(1828800))
r.rotation = 90; r.fill.solid(); r.fill.fore_color.rgb = RGBColor(0xF5, 0x9E, 0x0B)
r.line.color.rgb = RGBColor(0xFF, 0xFF, 0xFF); r.line.width = Emu(25400)
r._element.spPr.find(qn("a:xfrm")).set("flipH", "1")
r._element.remove(r._element.find(qn("p:style")))
p.save(f"{OUT}/sigma-shapes.pptx")

# tau: alternate content with a fallback, a chart, and notes.
p = Presentation()
s = p.slides.add_slide(p.slide_layouts[6])
fb = s.shapes.add_textbox(Emu(914400), Emu(914400), Emu(3657600), Emu(914400))
fb.text_frame.text = "Fallback text"
ch = s.shapes.add_textbox(Emu(914400), Emu(914400), Emu(3657600), Emu(914400))
ch.text_frame.text = "Choice text"
tree = s.shapes._spTree
MC = "http://schemas.openxmlformats.org/markup-compatibility/2006"
P14 = "http://schemas.microsoft.com/office/powerpoint/2010/main"
ac = etree.Element(f"{{{MC}}}AlternateContent", nsmap={"mc": MC})
choice = etree.SubElement(ac, f"{{{MC}}}Choice", Requires="p14", nsmap={"p14": P14})
fallback = etree.SubElement(ac, f"{{{MC}}}Fallback")
tree.remove(ch._element); choice.append(ch._element)
tree.remove(fb._element); fallback.append(fb._element)
tree.append(ac)
data = CategoryChartData(); data.categories = ["alpha", "beta"]; data.add_series("fake", (1, 2))
s.shapes.add_chart(XL_CHART_TYPE.COLUMN_CLUSTERED, Emu(4572000), Emu(2743200), Emu(3657600), Emu(2743200), data)
s.notes_slide.notes_text_frame.text = "Fake speaker note"
p.save(f"{OUT}/tau-content.pptx")
```

### `make_notebooks.py`

`python make_notebooks.py <notebooks folder>`.

`make_notebooks.py`:

```python
"""Writes the synthetic notebooks of fixtures/viewers-4b/notebooks/ (standard library only).
Widget state follows the documented widget state schema, version 2 (controls 2.0.0, base 2.0.0,
output 1.0.0)."""
import base64, io, json, struct, sys, zlib

OUT = sys.argv[1]
C, B, O = "@jupyter-widgets/controls", "@jupyter-widgets/base", "@jupyter-widgets/output"
state = {}
order = []

def mid(n):
    return f"f{n:031x}"

def model(n, name, module, version, attrs):
    key = mid(n)
    state[key] = {"model_name": name, "model_module": module, "model_module_version": version, "state": {
        "_model_name": name, "_model_module": module, "_model_module_version": version, **attrs}}
    order.append(key)
    return key

ref = lambda k: f"IPY_MODEL_{k}"
layout = model(1, "LayoutModel", B, "2.0.0", {"width": "auto"})
style = model(2, "SliderStyleModel", C, "2.0.0", {"description_width": "", "handle_color": None})
desc = model(3, "DescriptionStyleModel", C, "2.0.0", {"description_width": ""})
common = lambda d: {"description": d, "layout": ref(layout), "style": ref(desc), "disabled": False}
w = {}
w["int_slider"] = model(10, "IntSliderModel", C, "2.0.0", {**common("Fake level"), "style": ref(style), "value": 7, "min": 0, "max": 10, "step": 1, "orientation": "horizontal", "readout": True})
w["float_slider"] = model(11, "FloatSliderModel", C, "2.0.0", {**common("Fake ratio"), "style": ref(style), "value": 0.25, "min": 0.0, "max": 1.0, "step": 0.05, "orientation": "vertical"})
w["int_range"] = model(12, "IntRangeSliderModel", C, "2.0.0", {**common("Fake range"), "style": ref(style), "value": [2, 8], "min": 0, "max": 10, "step": 1, "orientation": "horizontal"})
w["float_range"] = model(13, "FloatRangeSliderModel", C, "2.0.0", {**common("Fake band"), "style": ref(style), "value": [0.1, 0.9], "min": 0.0, "max": 1.0, "step": 0.1, "orientation": "horizontal"})
w["int_progress"] = model(14, "IntProgressModel", C, "2.0.0", {**common("Fake load"), "value": 3, "min": 0, "max": 4, "bar_style": "info", "orientation": "horizontal"})
w["float_progress"] = model(15, "FloatProgressModel", C, "2.0.0", {**common("Fake share"), "value": 0.5, "min": 0.0, "max": 1.0, "orientation": "horizontal"})
w["int_text"] = model(16, "IntTextModel", C, "2.0.0", {**common("Fake count"), "value": 42, "step": 1})
w["bounded_float"] = model(17, "BoundedFloatTextModel", C, "2.0.0", {**common("Fake price"), "value": 9.5, "min": 0.0, "max": 10.0, "step": 0.5})
w["text"] = model(18, "TextModel", C, "2.0.0", {**common("Fake name"), "value": "alpha", "placeholder": "type"})
w["textarea"] = model(19, "TextareaModel", C, "2.0.0", {**common("Fake note"), "value": "line one\nline two", "rows": 3})
w["checkbox"] = model(20, "CheckboxModel", C, "2.0.0", {**common("Fake flag"), "value": True, "indent": True})
w["toggle"] = model(21, "ToggleButtonModel", C, "2.0.0", {**common("Fake switch"), "value": False, "tooltip": "", "icon": ""})
w["dropdown"] = model(22, "DropdownModel", C, "2.0.0", {**common("Fake pick"), "_options_labels": ["alpha", "beta", "gamma"], "index": 1})
w["radio"] = model(23, "RadioButtonsModel", C, "2.0.0", {**common("Fake mode"), "_options_labels": ["on", "off"], "index": 0})
w["select"] = model(24, "SelectModel", C, "2.0.0", {**common("Fake item"), "_options_labels": ["one", "two", "three"], "index": 2, "rows": 3})
w["select_multiple"] = model(25, "SelectMultipleModel", C, "2.0.0", {**common("Fake items"), "_options_labels": ["one", "two", "three"], "index": [0, 2], "rows": 3})
w["toggle_buttons"] = model(26, "ToggleButtonsModel", C, "2.0.0", {**common("Fake size"), "_options_labels": ["S", "M", "L"], "index": 1, "tooltips": []})
w["selection_slider"] = model(27, "SelectionSliderModel", C, "2.0.0", {**common("Fake step"), "_options_labels": ["low", "mid", "high"], "index": 2, "orientation": "horizontal"})
w["selection_range"] = model(28, "SelectionRangeSliderModel", C, "2.0.0", {**common("Fake span"), "_options_labels": ["a", "b", "c", "d"], "index": [1, 3], "orientation": "horizontal"})
w["label"] = model(29, "LabelModel", C, "2.0.0", {**common(""), "value": "Fake label text"})
w["button"] = model(30, "ButtonModel", C, "2.0.0", {**common("Fake run"), "button_style": "primary", "icon": "", "tooltip": "Runs nothing"})
w["html"] = model(31, "HTMLModel", C, "2.0.0", {**common(""), "value": "<b>Fake bold</b> <img src=\"http://127.0.0.1:47801/widget-html.png\">"})
w["html_math"] = model(32, "HTMLMathModel", C, "2.0.0", {**common(""), "value": "Fake formula $x^2$"})

def png():
    raw = b"".join(b"\x00" + bytes([200, 40, 40]) * 4 for _ in range(4))
    chunk = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 4, 4, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")

w["image"] = model(33, "ImageModel", C, "2.0.0", {**common(""), "format": "png", "width": "40", "height": "40"})
state[w["image"]]["state"].pop("value", None)
state[w["image"]]["buffers"] = [{"path": ["value"], "data": base64.b64encode(png()).decode(), "encoding": "base64"}]
w["hbox"] = model(40, "HBoxModel", C, "2.0.0", {"layout": ref(layout), "children": [ref(w["int_slider"]), ref(w["checkbox"])], "box_style": ""})
w["vbox"] = model(41, "VBoxModel", C, "2.0.0", {"layout": ref(layout), "children": [ref(w["text"]), ref(w["hbox"])], "box_style": ""})
w["grid"] = model(42, "GridBoxModel", C, "2.0.0", {"layout": ref(layout), "children": [ref(w["label"]), ref(w["button"]), ref(w["int_text"])]})
w["tab"] = model(43, "TabModel", C, "2.0.0", {"layout": ref(layout), "children": [ref(w["dropdown"]), ref(w["radio"])], "titles": ["First tab", "Second tab"], "selected_index": 1})
w["accordion"] = model(44, "AccordionModel", C, "2.0.0", {"layout": ref(layout), "children": [ref(w["select"]), ref(w["toggle_buttons"])], "titles": ["Open part", "Closed part"], "selected_index": 0})
w["output"] = model(45, "OutputModel", O, "1.0.0", {"layout": ref(layout), "msg_id": "", "outputs": [
    {"output_type": "stream", "name": "stdout", "text": "Fake output inside the widget\n"},
    {"output_type": "display_data", "metadata": {}, "data": {"text/plain": ["Fake result"]}}]})
loop_a = mid(50); loop_b = mid(51)
w["loop"] = model(50, "VBoxModel", C, "2.0.0", {"layout": ref(layout), "children": [ref(loop_b)]})
model(51, "HBoxModel", C, "2.0.0", {"layout": ref(layout), "children": [ref(w["label"]), ref(loop_a)]})
w["unknown"] = model(52, "FakeChartModel", "fake-chart-widgets", "0.1.0", {"points": [1, 2, 3]})
missing = mid(99)

def view(key, plain):
    return {"output_type": "display_data", "metadata": {}, "data": {
        "application/vnd.jupyter.widget-view+json": {"version_major": 2, "version_minor": 0, "model_id": key},
        "text/plain": [plain]}}

def code(n, src, outputs):
    return {"cell_type": "code", "execution_count": n, "id": f"cell-{n:02d}", "metadata": {}, "source": [src], "outputs": outputs}

cells = [{"cell_type": "markdown", "id": "intro", "metadata": {}, "source": ["# Fake widget notebook\n", "Every value here is invented."]}]
for i, (name, key) in enumerate(w.items(), 1):
    if name in ("loop",):
        continue
    cells.append(code(i, f"fake_{name}", [view(key, f"{name}(fake)")]))
cells.append(code(90, "fake_loop", [view(w["loop"], "VBox(loop)")]))
cells.append(code(91, "fake_missing", [view(missing, "IntSlider(value=1)")]))
cells.append(code(92, "two_in_one_cell", [view(w["int_slider"], "IntSlider"), view(w["float_slider"], "FloatSlider")]))
nb = {"nbformat": 4, "nbformat_minor": 5, "cells": cells, "metadata": {
    "kernelspec": {"name": "python3", "display_name": "Python 3", "language": "python"},
    "language_info": {"name": "python"},
    "widgets": {"application/vnd.jupyter.widget-state+json": {"version_major": 2, "version_minor": 0, "state": state}}}}
json.dump(nb, open(f"{OUT}/upsilon-widgets.ipynb", "w"), indent=1)
nb_none = {"nbformat": 4, "nbformat_minor": 5, "metadata": {}, "cells": [code(1, "fake_no_state", [view(w["int_slider"], "IntSlider(value=7)")])]}
json.dump(nb_none, open(f"{OUT}/upsilon-no-state.ipynb", "w"), indent=1)

E = "\x1b["
stream = "".join([
    "plain then ", E, "31mred", E, "0m ", E, "32mgreen", E, "39m ", E, "1;34mbold blue", E, "22m not bold", E, "0m\n",
    E, "90mbright black", E, " ", E, "97mbright white", E, "0m ", E, "41mred background", E, "49m ", E, "103mbright yellow background", E, "0m\n",
    E, "38;5;196m256 red", E, "0m ", E, "38;5;46m256 green", E, "0m ", E, "38;5;244m256 grey", E, "0m ", E, "48;5;21m256 blue background", E, "0m\n",
    E, "38;2;255;128;0mtrue orange", E, "0m ", E, "38;2;10;10;10mtrue near black", E, "0m ", E, "48;2;0;128;128mtrue teal background", E, "0m\n",
    E, "3mitalic", E, "23m ", E, "4munderline", E, "24m ", E, "1;3;4mall three", E, "0m\n",
    "progress 10%\r", "progress 100%\n", E, "2K", E, "1A", E, "Gcursor moves removed\n",
    E, "?25lhidden cursor", E, "?25h\n", "\x1b]0;fake title\x07osc removed\n", E, "38;5mbroken code", E, "0m\n",
])
trace = [
    E + "0;31m---------------------------------------------------------------------------" + E + "0m",
    E + "0;31mValueError" + E + "0m                                Traceback (most recent call last)",
    "Cell " + E + "0;32mIn[3], line 1" + E + "0m",
    E + "0;32m----> 1" + E + "0m " + E + "38;5;28;01mraise" + E + "39;00m " + E + "38;5;167;01mValueError" + E + "39;00m(" + E + "38;5;124m\"fake failure\"" + E + "39m)",
    "",
    E + "0;31mValueError" + E + "0m: fake failure",
]
nb_ansi = {"nbformat": 4, "nbformat_minor": 5, "metadata": {"language_info": {"name": "python"}}, "cells": [
    code(1, "print(fake_colours)", [{"output_type": "stream", "name": "stdout", "text": stream.splitlines(keepends=True)}]),
    code(2, "fake_repr", [{"output_type": "execute_result", "execution_count": 2, "metadata": {}, "data": {"text/plain": [E + "1mFakeFrame" + E + "0m(rows=" + E + "36m3" + E + "0m)"]}}]),
    code(3, "raise ValueError(\"fake failure\")", [{"output_type": "error", "ename": "ValueError", "evalue": "fake failure", "traceback": trace}]),
    code(4, "warn()", [{"output_type": "stream", "name": "stderr", "text": [E + "33mFakeWarning" + E + "0m: invented\n"]}]),
]}
json.dump(nb_ansi, open(f"{OUT}/phi-ansi.ipynb", "w"), indent=1)
```

### `make_html.py`

`python make_html.py <html folder>`.

`make_html.py`:

```python
"""Writes the HTML pages of fixtures/viewers-4b/html/ (standard library only). The root is
`site/`; `outside/` sits beside it, so every reference into it leaves the root."""
import os, struct, sys, zlib

OUT = sys.argv[1]
R = "http://127.0.0.1:47801"

def png(w, h, rgb):
    raw = b"".join(b"\x00" + bytes(rgb) * w for _ in range(h))
    chunk = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))

files = {
    "site/index.html": f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Fake page with its files</title>
<base href="{R}/base/">
<link rel="stylesheet" href="css/main.css">
<link rel="stylesheet" href="{R}/remote.css">
<link rel="stylesheet" href="//127.0.0.1:47801/protocol-relative.css">
<link rel="stylesheet" href="../outside/secret.css">
<link rel="icon" href="img/pic.png">
<style>@import "css/imported.css"; @import url({R}/style-import.css);
@font-face {{ font-family: Fake; src: url("fonts/fake.woff2") format("woff2"), url(fonts/fake.ttf); }}
.inline-bg {{ background: url(img/pic.png); width: 8px; height: 8px; }}
.remote-bg {{ background-image: url({R}/remote-bg.png); }}</style>
<link rel="stylesheet" href="css/closer.css">
<script src="js/app.js"></script>
</head>
<body>
<h1 class="from-main">Fake page</h1>
<p class="from-import from-deep">Styled by imports</p>
<img id="plain" src="img/pic.png" alt="plain">
<img id="srcset" srcset="img/pic.png 1x, img/pic-2x.png 2x" alt="srcset">
<img id="srcset-remote-first" srcset="{R}/first.png 1x, img/pic.png 2x" alt="remote first">
<picture><source srcset="img/pic-2x.png"><img id="picture" src="img/pic.png" alt="nested"></picture>
<input type="image" src="img/pic.png" alt="input">
<video poster="img/pic.png" src="media/clip.mp4"><track kind="captions" src="media/clip.vtt"></video>
<audio src="media/sound.mp3"><track kind="captions" src="media/sound.vtt"></audio>
<svg width="8" height="8"><title>Fake drawing</title><image href="img/pic.png" width="8" height="8"/><image xlink:href="img/pic-2x.png" width="8" height="8"/></svg>
<div class="inline-bg" style="background-image: url('img/pic-2x.png')"></div>
<img id="outside" src="../outside/secret.png" alt="outside">
<img id="absolute" src="/etc/fake.png" alt="absolute">
<img id="remote" src="{R}/remote.png" alt="remote">
<img id="data" src="data:image/png;base64,{__import__('base64').b64encode(png(2, 2, (0, 0, 0))).decode()}" alt="data">
<iframe title="Fake frame" src="frame.html"></iframe>
<object title="Fake object" data="img/pic.png"></object>
<embed title="Fake embed" src="img/pic.png">
<a href="other.html">Another fake page</a>
<script>parent.__ran = 2; fetch("{R}/inline-script");</script>
</body></html>
""",
    "site/css/main.css": '@import url("parts/base.css");\n.from-main { color: rgb(10, 140, 60); }\n'
                         '.main-bg { background-image: url(../img/pic.png); }\n',
    "site/css/parts/base.css": '@import "deeper/deep.css";\n.from-base { margin: 2px; }\n',
    "site/css/parts/deeper/deep.css": '@import "deepest/too-deep.css";\n.from-deep { font-style: italic; }\n',
    "site/css/parts/deeper/deepest/too-deep.css": '.too-deep { color: rgb(1, 2, 3); }\n',
    "site/css/imported.css": '.from-import { font-weight: 700; background: url("../img/pic.png"); }\n',
    "site/escapes.html": ('<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Fake escapes</title></head><body>\n'
                          '<p style="background: \\75 rl(img/pic.png)">e1</p>\n'
                          '<p style="background: u\\rl(img/pic.png)">e2</p>\n'
                          '<p style=\'background: url("\\69 mg/pic.png")\'>e3</p>\n'
                          '<p style=\'background: image-set("img/pic.png" 1x)\'>e4</p>\n'
                          '<p style=\'background: URL( "img/pic-2x.png" )\'>e5</p>\n'
                          '<p style="background: url(img/p\\\nic.png)">e6</p>\n'
                          '</body></html>\n'),
    "site/css/closer.css": '.closer {\n  content: "</style><script>parent.__ran = 4</script>";\n}\n',
    "site/js/app.js": 'parent.__ran = 3;\n',
    "site/frame.html": '<!doctype html><p>Fake frame</p>\n',
    "site/other.html": '<!doctype html><p>Another fake page</p>\n',
    "outside/secret.css": '.secret { color: rgb(255, 0, 0); }\n',
}
for path, text in files.items():
    full = os.path.join(OUT, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    open(full, "w").write(text)
for path, data in {"site/img/pic.png": png(8, 8, (30, 90, 200)), "site/img/pic-2x.png": png(16, 16, (200, 90, 30)),
                   "outside/secret.png": png(4, 4, (255, 0, 0)),
                   "site/fonts/fake.woff2": b"wOF2 fake font bytes, not a real font\n",
                   "site/fonts/fake.ttf": b"fake ttf bytes, not a real font\n"}.items():
    full = os.path.join(OUT, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    open(full, "wb").write(data)
```

### `repos.py`, the dump test and `hunks.py`

`repos.py` builds the repositories under `/tmp/peroun-p4b/e9`; the dump test, put in
`app/src-tauri/tests/` of a scratch tree and run with `HOME` and `GIT_CONFIG_NOSYSTEM=1` set and
`P4B_GIT` naming git, writes each `FileDiff` through the host's own serialiser; `hunks.py <hunks
folder>` adds the changes and the reverts.

`repos.py`:

```python
"""Builds the synthetic repositories for E9 under /tmp/peroun-p4b/e9 (git with a temporary home)."""
import os, shutil, subprocess

ROOT = "/tmp/peroun-p4b/e9"
ENV = {"HOME": f"{ROOT}/home", "PATH": "/usr/bin:/bin:/opt/homebrew/bin", "GIT_CONFIG_NOSYSTEM": "1",
       "GIT_AUTHOR_DATE": "2026-01-01T00:00:00Z", "GIT_COMMITTER_DATE": "2026-01-01T00:00:00Z"}

def git(repo, *args):
    subprocess.run(["git", "-c", "user.name=Fake Author", "-c", "user.email=fake@example.invalid",
                    "-c", "init.defaultBranch=main", "-c", "core.autocrlf=false", *args],
                   cwd=repo, env=ENV, check=True, capture_output=True)

def repo(name, files_before, files_after, attributes=None):
    r = f"{ROOT}/{name}"
    os.makedirs(r)
    git(r, "init", "-q")
    if attributes:
        open(f"{r}/.gitattributes", "w").write(attributes)
    for path, data in files_before.items():
        open(f"{r}/{path}", "wb").write(data)
    git(r, "add", "-A")
    git(r, "commit", "-q", "-m", "fake base")
    for path, data in files_after.items():
        open(f"{r}/{path}", "wb").write(data)

shutil.rmtree(ROOT, ignore_errors=True)
os.makedirs(f"{ROOT}/home")
lines = lambda n, f=lambda i: f"line {i}": "".join(f"{f(i)}\n" for i in range(1, n + 1)).encode()
repo("crlf", {"crlf.txt": b"one\r\ntwo\r\nthree\r\nfour\r\n"}, {"crlf.txt": b"one\r\nTWO\r\nthree\r\nfour\r\nfive\r\n"})
repo("no-eol", {"no-eol.txt": b"a\nb\nc"}, {"no-eol.txt": b"a\nB\nc\nd"})
repo("first-last", {"first-last.txt": lines(10)}, {"first-last.txt": lines(10, lambda i: f"LINE {i}" if i in (1, 10) else f"line {i}")})
repo("added", {"keep.txt": b"kept\n"}, {"added.txt": b"new one\nnew two\nnew three\n"})
repo("one-apart", {"one-apart.txt": lines(7)}, {"one-apart.txt": lines(7, lambda i: f"CHANGED {i}" if i in (2, 4) else f"line {i}")})
three = lines(20, lambda i: {3: "third changed", 10: "tenth changed"}.get(i, f"line {i}"))
three = three.replace(b"line 17\n", b"")
repo("three", {"three.txt": lines(20)}, {"three.txt": three})
u16 = lambda s: b"\xff\xfe" + s.encode("utf-16-le")
repo("utf16-attr", {"utf16.txt": u16("alpha\nbeta\ngamma\n")}, {"utf16.txt": u16("alpha\nBETA\ngamma\n")},
     attributes="*.txt working-tree-encoding=UTF-16LE-BOM\n")
repo("utf16-plain", {"utf16.txt": u16("alpha\nbeta\ngamma\n")}, {"utf16.txt": u16("alpha\nBETA\ngamma\n")})
print("ok")
```

`p4b_hunks.rs`:

```rust
use std::path::PathBuf;

#[test]
fn dump_full_diffs() {
    let root = PathBuf::from("/tmp/peroun-p4b/e9");
    let git = PathBuf::from(std::env::var("P4B_GIT").unwrap());
    for (case, file) in [
        ("crlf", "crlf.txt"), ("no-eol", "no-eol.txt"), ("first-last", "first-last.txt"),
        ("added", "added.txt"), ("one-apart", "one-apart.txt"), ("three", "three.txt"),
        ("utf16-attr", "utf16.txt"), ("utf16-plain", "utf16.txt"),
    ] {
        let repo = root.join(case);
        let known = vec![repo.canonicalize().unwrap()];
        let cwd = known[0].to_string_lossy().into_owned();
        let out = peroun_lib::viewer::diff::git_file_diff_full_with(&cwd, file, &known, &git);
        let json = match out {
            Ok(d) => serde_json::to_string_pretty(&d).unwrap(),
            Err(e) => format!("{{\"error\": {}}}", serde_json::to_string(&e).unwrap()),
        };
        std::fs::write(root.join(format!("{case}.diff.json")), json).unwrap();
    }
}
```

`hunks.py`:

```python
"""Adds each hunk's changes (Plan 4's runs rule) with fingerprints, and the text after a reject of
each change alone, to the dumped FileDiff JSON; writes fixtures/viewers-4b/hunks/<case>.json."""
import hashlib, json, os, subprocess, sys

ROOT = "/tmp/peroun-p4b/e9"
OUT = sys.argv[1]
CASES = {"crlf": "crlf.txt", "no-eol": "no-eol.txt", "first-last": "first-last.txt", "added": "added.txt",
         "one-apart": "one-apart.txt", "three": "three.txt", "utf16-attr": "utf16.txt", "utf16-plain": "utf16.txt"}

def decode(b):
    if b.startswith(b"\xff\xfe"):
        return b[2:].decode("utf-16-le")
    return b.decode("utf-8")

def runs(lines):
    out, i = [], 0
    while i < len(lines):
        if lines[i]["op"] == " ":
            i += 1
            continue
        d = i
        while d < len(lines) and lines[d]["op"] == "-":
            d += 1
        a = d
        while a < len(lines) and lines[a]["op"] == "+":
            a += 1
        out.append((i, lines[i:d], lines[d:a]))
        i = a
    return out

def change(hunk, start, dels, adds):
    before = hunk["lines"][:start]
    old_before = sum(1 for l in before if l["op"] != "+") + hunk["oldStart"] - (1 if hunk["oldLines"] else 0)
    new_before = sum(1 for l in before if l["op"] != "-") + hunk["newStart"] - (1 if hunk["newLines"] else 0)
    old_start = old_before + (1 if dels else 0)
    new_start = new_before + (1 if adds else 0)
    text = "\n".join([str(old_start)] + ["-" + l["text"] for l in dels] + ["+" + l["text"] for l in adds])
    return {"index": start, "oldStart": old_start, "newStart": new_start, "removed": len(dels),
            "added": len(adds), "fingerprint": hashlib.sha256(text.encode()).hexdigest()}

for case, path in CASES.items():
    repo = f"{ROOT}/{case}"
    diff = json.load(open(f"{ROOT}/{case}.diff.json"))
    work = decode(open(f"{repo}/{path}", "rb").read()).splitlines(keepends=True)
    head = subprocess.run(["git", "show", f"HEAD:{path}"], cwd=repo, capture_output=True,
                          env={"HOME": f"{ROOT}/home", "PATH": "/usr/bin:/bin", "GIT_CONFIG_NOSYSTEM": "1"})
    old = decode(head.stdout).splitlines(keepends=True) if head.returncode == 0 else []
    reverts = []
    for h in diff["hunks"]:
        h["changes"] = []
        for start, dels, adds in runs(h["lines"]):
            c = change(h, start, dels, adds)
            h["changes"].append(c)
            cut = c["newStart"] - 1 if c["added"] else c["newStart"]
            back = old[c["oldStart"] - 1:c["oldStart"] - 1 + c["removed"]] if c["removed"] else []
            reverts.append({"fingerprint": c["fingerprint"], "after": "".join(work[:cut] + back + work[cut + c["added"]:])})
    diff["reverts"] = reverts
    json.dump(diff, open(f"{OUT}/{case}.json", "w"), indent=1, ensure_ascii=False)
    open(f"{OUT}/{case}.json", "a").write("\n")
    print(case, [(c["oldStart"], c["newStart"], c["removed"], c["added"]) for h in diff["hunks"] for c in h["changes"]])
```
