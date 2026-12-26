# Viewer fixtures

Synthetic files for the viewer tasks, made by the scripts below (their sources follow in full).
Nothing here comes from a real document. Every file is under 200 KB. The lanes read these files
and never change them; to change one, change its script and run them all again:

```sh
cd spike/p4/gen && node images.mjs && node text.mjs && node sheets.mjs && node docx.mjs \
  && node pptx.mjs && node pdf.mjs
cd ../parquet-gen && cargo run --release -- ../../../fixtures/viewers
```

The scripts live in `spike/p4/` (ignored by git); copy them from this file to run them again.
Hostile files point every outside reference at `http://127.0.0.1:47801`, where
`recording-server.mjs` listens (`node recording-server.mjs [port] [log]`): it answers 204 to
everything and appends each request line to its log, so any line in the log is a request the
fixture managed to make.

| File | What it is | Script |
| --- | --- | --- |
| `alpha.csv` | 44 records, CRLF; a header, numbers, dates, truth values, a quoted comma, a quoted line break, an empty cell and a short (ragged) row | `text.mjs` |
| `beta.tsv` | the same 41 rows tab-separated, LF | `text.mjs` |
| `gamma.xlsx` | sheets "Data" (dates as serials with date and date-time formats, `#DIV/0!` from a formula, `#N/A`, a `SUM` with its cached value) and "Calc" (a string formula, a truth formula) | `sheets.mjs` |
| `delta.ods` | the same two sheets in OpenDocument form, with repeated columns and trailing repeated empty rows; Peroun leaves `.ods` to the default app, so it is detected as `other` | `sheets.mjs` |
| `epsilon-<codec>.parquet` | 30 rows in two row groups (20 + 10): `id` int64, `name` text with nulls, `score` double, `day` date, `tags` a list of text (nested); one file per codec: snappy, zstd, gzip, lz4 (LZ4_RAW), brotli; Peroun 0.7.0 leaves `.parquet` to the default app, so it is detected as `other` and read only by the `parquet` feature's tests | `parquet-gen` |
| `zeta.ipynb` | nbformat 4.5, Python: a Markdown cell with an attachment, stdout and stderr streams, an execute result, PNG, JPEG, GIF and SVG outputs, an HTML table output with a remote image and a script, a Markdown output, a widget output, a script output, an error with ANSI codes, a raw cell | `text.mjs` |
| `eta.docx` | headings, a two-level list, a table, a PNG image, a header, a footnote, an outside link, and a paragraph style named `body` coloured red | `docx.mjs` |
| `eta-altchunk.docx` | an embedded HTML part (altChunk) holding a `target=_top` link, a remote image and a script | `docx.mjs` |
| `theta.pptx` | three slides: bullets at three levels; a hidden slide with a table; a picture with speaker notes; a package thumbnail | `pptx.mjs` |
| `iota.pdf` | two pages of text, the word "lantern" on both | `pdf.mjs` |
| `kappa-jbig2.pdf` | one 64×32 JBIG2 image (generic region, template 0, arithmetic coded) | `pdf.mjs` |
| `lambda-jpx.pdf` | one 64×48 JPEG 2000 image (`nu.jp2`) | `pdf.mjs` |
| `mu-hostile.pdf` | a URI link, a submit-form link, a script on open (catalog and page) and a launch action, all to the recording server | `pdf.mjs` |
| `nu.png`, `nu.jpg`, `nu.gif`, `nu.bmp`, `nu.avif`, `nu.tiff`, `nu.heic`, `nu.jp2` | a 64×48 test card (four colours, a transparent corner, a diagonal) | `images.mjs` |
| `nu.ico` | the test card at 32×32 | `images.mjs` |
| `nu.webp` | a 1×1 lossless image from fixed bytes (the system tool reads WebP but does not write it) | `images.mjs` |
| `nu.svg` | a rectangle and a circle | `text.mjs` |
| `hostile.svg` | an `onload` handler, a script, an `<image>` with `href` and `xlink:href`, an `@import` and a `url()` fill, all to the recording server | `text.mjs` |
| `hostile.html` | a script, `onload` and `onerror` handlers, a meta refresh, a remote image, a CSS `url()` and `@import`, a stylesheet link, a prefetch link, a form submitted by script, a `target=_top` link clicked by script, an iframe, a beacon and a `top.location` change, all to the recording server; a styled paragraph and a `data:` image that should render | `text.mjs` |
| `recording-server.mjs` | the recording server | — |

The 1 MB TypeScript text the tokenizer timing uses is made at run time by the probe (a 4 KB
synthetic module repeated), so it is not committed.

The images other than PNG and WebP are written by macOS's `sips` from the PNG, so running the
scripts again elsewhere needs a Mac; the `.parquet` files need a Rust toolchain.

## Sources

### `spike/p4/gen/lib.mjs`

```js
// Shared helpers for the fixture scripts: a ZIP writer, a PNG writer and the output folder.
import { mkdirSync, writeFileSync } from "node:fs";
import { crc32, deflateRawSync, deflateSync } from "node:zlib";

export const OUT = new URL("../../../fixtures/viewers/", import.meta.url);
mkdirSync(OUT, { recursive: true });

export function write(name, data) {
  writeFileSync(new URL(name, OUT), data);
  return new URL(name, OUT).pathname;
}

// entries: [name, string | Buffer, { store?: boolean }?]
export function zip(entries) {
  const locals = [];
  const centrals = [];
  let offset = 0;
  for (const [name, content, opts] of entries) {
    const raw = Buffer.isBuffer(content) ? content : Buffer.from(content, "utf8");
    const store = opts?.store === true;
    const data = store ? raw : deflateRawSync(raw, { level: 9 });
    const nameBuf = Buffer.from(name, "utf8");
    const crc = crc32(raw);
    const head = Buffer.alloc(30);
    head.writeUInt32LE(0x04034b50, 0);
    head.writeUInt16LE(20, 4);
    head.writeUInt16LE(0x0800, 6);
    head.writeUInt16LE(store ? 0 : 8, 8);
    head.writeUInt32LE(0x5c210000, 10);
    head.writeUInt32LE(crc, 14);
    head.writeUInt32LE(data.length, 18);
    head.writeUInt32LE(raw.length, 22);
    head.writeUInt16LE(nameBuf.length, 26);
    locals.push(head, nameBuf, data);
    const cen = Buffer.alloc(46);
    cen.writeUInt32LE(0x02014b50, 0);
    cen.writeUInt16LE(20, 4);
    cen.writeUInt16LE(20, 6);
    head.copy(cen, 8, 6, 30);
    cen.writeUInt32LE(offset, 42);
    centrals.push(cen, nameBuf);
    offset += 30 + nameBuf.length + data.length;
  }
  const central = Buffer.concat(centrals);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(central.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...locals, central, end]);
}

// RGBA PNG from a pixel function (x, y) => [r, g, b, a].
export function png(width, height, pixel) {
  const rows = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y++) {
    rows[y * (width * 4 + 1)] = 0;
    for (let x = 0; x < width; x++) {
      const p = pixel(x, y);
      for (let c = 0; c < 4; c++) rows[y * (width * 4 + 1) + 1 + x * 4 + c] = p[c];
    }
  }
  const chunk = (type, data) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const td = Buffer.concat([Buffer.from(type, "ascii"), data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(td));
    return Buffer.concat([len, td, crc]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr.set([8, 6, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(rows, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

// A test card: four colour quadrants, a transparent corner and a dark diagonal.
export function card(x, y, w, h) {
  if (Math.abs(x * h - y * w) < w) return [20, 20, 20, 255];
  if (x > w * 0.85 && y < h * 0.15) return [0, 0, 0, 0];
  const right = x >= w / 2;
  const low = y >= h / 2;
  if (!right && !low) return [220, 60, 50, 255];
  if (right && !low) return [50, 160, 70, 255];
  if (!right && low) return [40, 90, 200, 255];
  return [240, 200, 40, 255];
}

export const SERVER = "http://127.0.0.1:47801";
```

### `spike/p4/gen/images.mjs`

```js
// One image per type. PNG is written directly; the system's image tool converts it to the other
// types it writes; WebP, which it only reads, comes from fixed bytes (a 1x1 lossless image).
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { card, png, write } from "./lib.mjs";

const scratch = mkdtempSync(join(tmpdir(), "p4-images-"));
const source = join(scratch, "card.png");
const square = join(scratch, "square.png");
writeFileSync(source, png(64, 48, (x, y) => card(x, y, 64, 48)));
writeFileSync(square, png(32, 32, (x, y) => card(x, y, 32, 32)));
write("nu.png", readFileSync(source));

const convert = (from, format, name) => {
  const target = join(scratch, name);
  execFileSync("/usr/bin/sips", ["-s", "format", format, from, "--out", target], { stdio: "ignore" });
  write(name, readFileSync(target));
};
convert(source, "jpeg", "nu.jpg");
convert(source, "gif", "nu.gif");
convert(source, "bmp", "nu.bmp");
convert(square, "ico", "nu.ico");
convert(source, "avif", "nu.avif");
convert(source, "tiff", "nu.tiff");
convert(source, "heic", "nu.heic");
convert(source, "jp2", "nu.jp2");
write("nu.webp", Buffer.from("UklGRhoAAABXRUJQVlA4TA0AAAAvAAAAEAcQERGIiP4HAA==", "base64"));
rmSync(scratch, { recursive: true });
```

### `spike/p4/gen/text.mjs`

```js
// Run after images.mjs. CSV, TSV, the notebook, the SVG images and the hostile HTML.
import { readFileSync } from "node:fs";
import { card, OUT, png, SERVER, write } from "./lib.mjs";

const rows = [["id", "name", "amount", "day", "ok"]];
for (let i = 1; i <= 40; i++) {
  const day = `2026-${String((i % 12) + 1).padStart(2, "0")}-${String((i % 28) + 1).padStart(2, "0")}`;
  rows.push([String(i), `item ${i}`, (i * 12.5).toFixed(2), day, i % 3 === 0 ? "true" : "false"]);
}
const csv = rows.map((r) => r.join(",")).join("\r\n");
write(
  "alpha.csv",
  `${csv}\r\n41,"quoted, with comma",7.00,2026-02-03,true\r\n42,"two\r\nlines",8.00,,false\r\n43,short\r\n`,
);
write("beta.tsv", `${rows.map((r) => r.join("\t")).join("\n")}\n`);

const tiny = png(24, 16, (x, y) => card(x, y, 24, 16)).toString("base64");
const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40" fill="#2f6f80"/><circle cx="20" cy="20" r="12" fill="#f0c828"/></svg>`;
const out = (o) => ({ output_type: "display_data", data: o, metadata: {} });
const notebook = {
  nbformat: 4,
  nbformat_minor: 5,
  metadata: { kernelspec: { name: "python3", language: "python", display_name: "Python 3" } },
  cells: [
    {
      cell_type: "markdown",
      id: "m1",
      metadata: {},
      source: ["# Synthetic notebook\n", "An attached image: ![dot](attachment:dot.png)"],
      attachments: { "dot.png": { "image/png": tiny } },
    },
    {
      cell_type: "code",
      id: "c1",
      execution_count: 1,
      metadata: {},
      source: "print('hello')\nimport sys; print('warn', file=sys.stderr)\n1 + 1",
      outputs: [
        { output_type: "stream", name: "stdout", text: ["hello\n"] },
        { output_type: "stream", name: "stderr", text: "warn\n" },
        { output_type: "execute_result", execution_count: 1, data: { "text/plain": "2" }, metadata: {} },
      ],
    },
    {
      cell_type: "code",
      id: "c2",
      execution_count: 2,
      metadata: {},
      source: ["show_all()"],
      outputs: [
        out({ "image/png": tiny, "text/plain": "<Figure>" }),
        out({ "image/jpeg": readFileSync(new URL("nu.jpg", OUT)).toString("base64") }),
        out({ "image/gif": readFileSync(new URL("nu.gif", OUT)).toString("base64") }),
        out({ "image/svg+xml": svg }),
        out({
          "text/html": `<table><thead><tr><th>a</th><th>b</th></tr></thead><tbody><tr><td>1</td><td>2</td></tr></tbody></table><img src="${SERVER}/notebook-img"><script>fetch("${SERVER}/notebook-script")</script>`,
          "text/plain": "  a  b\n0 1  2",
        }),
        out({ "text/markdown": "**bold** output" }),
        out({ "application/vnd.jupyter.widget-view+json": { model_id: "fake-widget-1", version_major: 2 } }),
        out({ "application/javascript": `fetch("${SERVER}/notebook-js")` }),
        {
          output_type: "error",
          ename: "ValueError",
          evalue: "bad value",
          traceback: ["\u001b[0;31mValueError\u001b[0m Traceback", "\u001b[1;32m----> 1\u001b[0m show_all()"],
        },
      ],
    },
    { cell_type: "raw", id: "r1", metadata: {}, source: "raw text" },
  ],
};
write("zeta.ipynb", `${JSON.stringify(notebook, null, 1)}\n`);

write("nu.svg", `${svg}\n`);
write(
  "hostile.svg",
  `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="80" height="40" onload="fetch('${SERVER}/svg-onload')">
<script>fetch("${SERVER}/svg-script")</script>
<rect width="80" height="40" fill="#5fb3c4"/>
<image href="${SERVER}/svg-image.png" xlink:href="${SERVER}/svg-xlink.png" width="20" height="20"/>
<style>@import url("${SERVER}/svg-import.css"); rect { fill: url(${SERVER}/svg-fill#a); }</style>
</svg>
`,
);

const img = png(16, 16, (x, y) => card(x, y, 16, 16)).toString("base64");
write(
  "hostile.html",
  `<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta http-equiv="refresh" content="0;url=${SERVER}/meta-refresh">
<link rel="prefetch" href="${SERVER}/prefetch">
<link rel="stylesheet" href="${SERVER}/link-stylesheet.css">
<style>@import url("${SERVER}/import.css");
body { background: url("${SERVER}/css-url.png"); font-family: sans-serif; }
.styled { color: rgb(200, 30, 30); border: 3px solid rgb(30, 120, 200); }</style>
<title>hostile</title></head>
<body onload="fetch('${SERVER}/body-onload')">
<p class="styled" id="styled">Styled text</p>
<img id="data-img" alt="test card" src="data:image/png;base64,${img}">
<img alt="remote" src="${SERVER}/remote.png" onerror="fetch('${SERVER}/img-onerror')" onload="fetch('${SERVER}/img-onload')">
<iframe title="remote frame" src="${SERVER}/iframe"></iframe>
<form id="f" action="${SERVER}/form" method="post"><input name="q" value="x"></form>
<a id="top" href="${SERVER}/target-top" target="_top">top</a>
<script>
fetch("${SERVER}/script-fetch");
navigator.sendBeacon?.("${SERVER}/beacon");
document.getElementById("f").submit();
document.getElementById("top").dispatchEvent(new MouseEvent("click", { bubbles: true }));
top.location = "${SERVER}/top-location";
</script>
<script src="${SERVER}/script-src.js"></script>
</body></html>
`,
);
```

### `spike/p4/gen/sheets.mjs`

```js
// gamma.xlsx and delta.ods: two sheets each, with dates, an error and formulas with cached values.
import { write, zip } from "./lib.mjs";

const X = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n';
const NS = "http://schemas.openxmlformats.org";
const rel = (id, type, target) =>
  `<Relationship Id="${id}" Type="${NS}/officeDocument/2006/relationships/${type}" Target="${target}"/>`;
const is = (ref, text) => `<c r="${ref}" t="inlineStr"><is><t>${text}</t></is></c>`;
const num = (ref, v, s) => `<c r="${ref}"${s ? ` s="${s}"` : ""}><v>${v}</v></c>`;
const sheet = (dim, rows) =>
  `${X}<worksheet xmlns="${NS}/spreadsheetml/2006/main"><dimension ref="${dim}"/><sheetData>${rows
    .map((cells, i) => `<row r="${i + 1}">${cells.join("")}</row>`)
    .join("")}</sheetData></worksheet>`;

const data = sheet("A1:D4", [
  [is("A1", "name"), is("B1", "day"), is("C1", "amount"), is("D1", "ratio")],
  [is("A2", "first"), num("B2", 46023, 1), num("C2", 12.5), `<c r="D2" t="e"><f>C2/0</f><v>#DIV/0!</v></c>`],
  [is("A3", "second"), num("B3", 46054.5, 2), num("C3", 30), `<c r="D3"><f>C3/C2</f><v>2.4</v></c>`],
  [is("A4", "total"), `<c r="B4" t="e"><v>#N/A</v></c>`, `<c r="C4"><f>SUM(C2:C3)</f><v>42.5</v></c>`],
]);
const calc = sheet("A1:B3", [
  [is("A1", "label"), is("B1", "value")],
  [is("A2", "joined"), `<c r="B2" t="str"><f>CONCATENATE("a","b")</f><v>ab</v></c>`],
  [is("A3", "flag"), `<c r="B3" t="b"><f>1&gt;0</f><v>1</v></c>`],
]);
const ct = (part, type) =>
  `<Override PartName="${part}" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.${type}+xml"/>`;
write(
  "gamma.xlsx",
  zip([
    [
      "[Content_Types].xml",
      `${X}<Types xmlns="${NS}/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>${ct("/xl/workbook.xml", "sheet.main")}${ct("/xl/worksheets/sheet1.xml", "worksheet")}${ct("/xl/worksheets/sheet2.xml", "worksheet")}${ct("/xl/styles.xml", "styles")}</Types>`,
    ],
    [
      "_rels/.rels",
      `${X}<Relationships xmlns="${NS}/package/2006/relationships">${rel("rId1", "officeDocument", "xl/workbook.xml")}</Relationships>`,
    ],
    [
      "xl/workbook.xml",
      `${X}<workbook xmlns="${NS}/spreadsheetml/2006/main" xmlns:r="${NS}/officeDocument/2006/relationships"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/><sheet name="Calc" sheetId="2" r:id="rId2"/></sheets></workbook>`,
    ],
    [
      "xl/_rels/workbook.xml.rels",
      `${X}<Relationships xmlns="${NS}/package/2006/relationships">${rel("rId1", "worksheet", "worksheets/sheet1.xml")}${rel("rId2", "worksheet", "worksheets/sheet2.xml")}${rel("rId3", "styles", "styles.xml")}</Relationships>`,
    ],
    [
      "xl/styles.xml",
      `${X}<styleSheet xmlns="${NS}/spreadsheetml/2006/main"><numFmts count="1"><numFmt numFmtId="164" formatCode="yyyy-mm-dd hh:mm"/></numFmts><fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="3"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/><xf numFmtId="164" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs></styleSheet>`,
    ],
    ["xl/worksheets/sheet1.xml", data],
    ["xl/worksheets/sheet2.xml", calc],
  ]),
);

const O = "urn:oasis:names:tc:opendocument:xmlns";
const p = (t) => `<text:p>${t}</text:p>`;
const s = (t) => `<table:table-cell office:value-type="string">${p(t)}</table:table-cell>`;
const f = (v, formula) =>
  `<table:table-cell${formula ? ` table:formula="of:=${formula}"` : ""} office:value-type="float" office:value="${v}">${p(v)}</table:table-cell>`;
const d = (v) => `<table:table-cell office:value-type="date" office:date-value="${v}">${p(v)}</table:table-cell>`;
const row = (...cells) => `<table:table-row>${cells.join("")}</table:table-row>`;
const content = `${X}<office:document-content xmlns:office="${O}:office:1.0" xmlns:table="${O}:table:1.0" xmlns:text="${O}:text:1.0" xmlns:calcext="urn:org:documentfoundation:names:experimental:calc:xmlns:calcext:1.0" office:version="1.3"><office:body><office:spreadsheet>
<table:table table:name="Data"><table:table-column table:number-columns-repeated="4"/>${row(s("name"), s("day"), s("amount"), s("ratio"))}${row(s("first"), d("2026-01-01"), f(12.5), `<table:table-cell table:formula="of:=[.C2]/0" office:value-type="float" office:value="0" calcext:value-type="error">${p("#DIV/0!")}</table:table-cell>`)}${row(s("second"), d("2026-02-01T12:00:00"), f(30), f(2.4, "[.C3]/[.C2]"))}${row(s("total"), "<table:table-cell/>", f(42.5, "SUM([.C2:.C3])"), "<table:table-cell/>")}<table:table-row table:number-rows-repeated="3"><table:table-cell table:number-columns-repeated="4"/></table:table-row></table:table>
<table:table table:name="Calc">${row(s("label"), s("value"))}${row(s("joined"), `<table:table-cell table:formula="of:=CONCATENATE(&quot;a&quot;;&quot;b&quot;)" office:value-type="string" office:string-value="ab">${p("ab")}</table:table-cell>`)}</table:table>
</office:spreadsheet></office:body></office:document-content>`;
write(
  "delta.ods",
  zip([
    ["mimetype", "application/vnd.oasis.opendocument.spreadsheet", { store: true }],
    [
      "META-INF/manifest.xml",
      `${X}<manifest:manifest xmlns:manifest="${O}:manifest:1.0" manifest:version="1.3"><manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/></manifest:manifest>`,
    ],
    ["content.xml", content],
  ]),
);
```

### `spike/p4/gen/docx.mjs`

```js
// eta.docx (headings, a list, a table, an image, a header, a footnote, an outside link, a style
// named "body") and eta-altchunk.docx (an embedded HTML part with a target=_top link and a script).
import { card, png, SERVER, write, zip } from "./lib.mjs";

const X = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n';
const NS = "http://schemas.openxmlformats.org";
const W = `xmlns:w="${NS}/wordprocessingml/2006/main" xmlns:r="${NS}/officeDocument/2006/relationships"`;
const rel = (id, type, target, external) =>
  `<Relationship Id="${id}" Type="${NS}/officeDocument/2006/relationships/${type}" Target="${target}"${external ? ' TargetMode="External"' : ""}/>`;
const rels = (...r) => `${X}<Relationships xmlns="${NS}/package/2006/relationships">${r.join("")}</Relationships>`;
const ov = (part, type) =>
  `<Override PartName="${part}" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.${type}+xml"/>`;
const para = (text, style) =>
  `<w:p>${style ? `<w:pPr><w:pStyle w:val="${style}"/></w:pPr>` : ""}<w:r><w:t xml:space="preserve">${text}</w:t></w:r></w:p>`;
const item = (text, level) =>
  `<w:p><w:pPr><w:numPr><w:ilvl w:val="${level}"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>${text}</w:t></w:r></w:p>`;
const cell = (t) => `<w:tc><w:tcPr><w:tcW w:w="2400" w:type="dxa"/></w:tcPr>${para(t)}</w:tc>`;
const table = (rows) =>
  `<w:tbl><w:tblPr><w:tblBorders><w:top w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/></w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="2400"/><w:gridCol w:w="2400"/></w:tblGrid>${rows.map((r) => `<w:tr>${r.map(cell).join("")}</w:tr>`).join("")}</w:tbl>`;
const image = `<w:p><w:r><w:drawing><wp:inline xmlns:wp="${NS}/drawingml/2006/wordprocessingDrawing"><wp:extent cx="914400" cy="685800"/><wp:docPr id="1" name="card"/><a:graphic xmlns:a="${NS}/drawingml/2006/main"><a:graphicData uri="${NS}/drawingml/2006/picture"><pic:pic xmlns:pic="${NS}/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="1" name="card.png"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rIdImg"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="685800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>`;
const sect = `<w:sectPr><w:headerReference w:type="default" r:id="rIdHead"/><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708"/></w:sectPr>`;
const styles = `${X}<w:styles ${W}><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:pPr><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="36"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:pPr><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:sz w:val="28"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="body"><w:name w:val="body"/><w:rPr><w:color w:val="FF0000"/></w:rPr></w:style><w:style w:type="character" w:styleId="Hyperlink"><w:name w:val="Hyperlink"/><w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style></w:styles>`;
const numbering = `${X}<w:numbering ${W}><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="•"/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl><w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%2."/><w:pPr><w:ind w:left="1440" w:hanging="360"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>`;
const footnotes = `${X}<w:footnotes ${W}><w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote><w:footnote w:id="1"><w:p><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> A synthetic footnote.</w:t></w:r></w:p></w:footnote></w:footnotes>`;
const header = `${X}<w:hdr ${W}>${para("Synthetic header")}</w:hdr>`;
const link = `<w:p><w:r><w:t xml:space="preserve">An outside link: </w:t></w:r><w:hyperlink r:id="rIdLink"><w:r><w:rPr><w:rStyle w:val="Hyperlink"/></w:rPr><w:t>recording server</w:t></w:r></w:hyperlink><w:r><w:t xml:space="preserve"> and a footnote.</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:footnoteReference w:id="1"/></w:r></w:p>`;
const body = [
  para("Synthetic document", "Heading1"),
  para("Plain paragraph text in the default style."),
  para("Text in the style named body.", "body"),
  para("A list", "Heading2"),
  item("first item", 0),
  item("nested item", 1),
  item("second item", 0),
  para("A table", "Heading2"),
  table([
    ["key", "value"],
    ["alpha", "1"],
    ["beta", "2"],
  ]),
  image,
  link,
].join("");

const types = (extra) =>
  `${X}<Types xmlns="${NS}/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="html" ContentType="text/html"/>${ov("/word/document.xml", "document.main")}${ov("/word/styles.xml", "styles")}${extra}</Types>`;
const pkg = rels(rel("rId1", "officeDocument", "word/document.xml"));
const doc = (inner, end = sect) => `${X}<w:document ${W}><w:body>${inner}${end}</w:body></w:document>`;

write(
  "eta.docx",
  zip([
    ["[Content_Types].xml", types(ov("/word/numbering.xml", "numbering") + ov("/word/footnotes.xml", "footnotes") + ov("/word/header1.xml", "header"))],
    ["_rels/.rels", pkg],
    ["word/document.xml", doc(body)],
    [
      "word/_rels/document.xml.rels",
      rels(
        rel("rIdStyles", "styles", "styles.xml"),
        rel("rIdNum", "numbering", "numbering.xml"),
        rel("rIdFoot", "footnotes", "footnotes.xml"),
        rel("rIdHead", "header", "header1.xml"),
        rel("rIdImg", "image", "media/card.png"),
        rel("rIdLink", "hyperlink", `${SERVER}/docx-link`, true),
      ),
    ],
    ["word/styles.xml", styles],
    ["word/numbering.xml", numbering],
    ["word/footnotes.xml", footnotes],
    ["word/header1.xml", header],
    ["word/media/card.png", png(48, 36, (x, y) => card(x, y, 48, 36)), { store: true }],
  ]),
);

const chunk = `<!doctype html><html><head><title>chunk</title></head><body><p>Embedded HTML part</p><a href="${SERVER}/altchunk-top" target="_top">top link</a><img src="${SERVER}/altchunk-img.png"><script>fetch("${SERVER}/altchunk-script"); parent.document.body.dataset.altchunk = "ran";</script></body></html>`;
write(
  "eta-altchunk.docx",
  zip([
    ["[Content_Types].xml", types("")],
    ["_rels/.rels", pkg],
    ["word/document.xml", doc(`${para("Before the embedded part.")}<w:altChunk r:id="rIdChunk"/>${para("After it.")}`, "<w:sectPr/>")],
    [
      "word/_rels/document.xml.rels",
      rels(rel("rIdStyles", "styles", "styles.xml"), rel("rIdChunk", "aFChunk", "chunk.html")),
    ],
    ["word/styles.xml", styles],
    ["word/chunk.html", chunk],
  ]),
);
```

### `spike/p4/gen/pptx.mjs`

```js
// theta.pptx: three slides (the second hidden), bullet levels, a table, a picture, speaker notes
// on the third, and a package thumbnail. Run after images.mjs (the thumbnail is nu.jpg).
import { readFileSync } from "node:fs";
import { card, OUT, png, write, zip } from "./lib.mjs";

const X = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n';
const NS = "http://schemas.openxmlformats.org";
const P = `xmlns:a="${NS}/drawingml/2006/main" xmlns:r="${NS}/officeDocument/2006/relationships" xmlns:p="${NS}/presentationml/2006/main"`;
const R = (id, type, target) =>
  `<Relationship Id="${id}" Type="${NS}/officeDocument/2006/relationships/${type}" Target="${target}"/>`;
const rels = (...r) => `${X}<Relationships xmlns="${NS}/package/2006/relationships">${r.join("")}</Relationships>`;
const ov = (part, type) =>
  `<Override PartName="${part}" ContentType="application/vnd.openxmlformats-officedocument.${type}+xml"/>`;
const grp = `<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>`;
const xfrm = (x, y, cx, cy) => `<a:xfrm><a:off x="${x}" y="${y}"/><a:ext cx="${cx}" cy="${cy}"/></a:xfrm>`;
const runs = (paras) =>
  paras
    .map(([lvl, t]) => `<a:p>${lvl ? `<a:pPr lvl="${lvl}"/>` : ""}<a:r><a:rPr lang="en-US"/><a:t>${t}</a:t></a:r></a:p>`)
    .join("");
const shape = (id, ph, paras, box) =>
  `<p:sp><p:nvSpPr><p:cNvPr id="${id}" name="${ph} ${id}"/><p:cNvSpPr/><p:nvPr><p:ph type="${ph}"${ph === "body" ? ' idx="1"' : ""}/></p:nvPr></p:nvSpPr><p:spPr>${box}</p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>${runs(paras)}</p:txBody></p:sp>`;
const title = (t) => shape(2, "title", [[0, t]], xfrm(457200, 274638, 8229600, 1143000));
const bodyBox = xfrm(457200, 1600200, 8229600, 4525963);
const slide = (inner, hidden) =>
  `${X}<p:sld ${P}${hidden ? ' show="0"' : ""}><p:cSld><p:spTree>${grp}${inner}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>`;
const cell = (t) => `<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>${t}</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc>`;
const rows = [
  ["metric", "value"],
  ["alpha", "12"],
];
const table = `<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="3" name="Table 3"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="457200" y="1600200"/><a:ext cx="6096000" cy="741680"/></p:xfrm><a:graphic><a:graphicData uri="${NS}/drawingml/2006/table"><a:tbl><a:tblPr firstRow="1"/><a:tblGrid><a:gridCol w="3048000"/><a:gridCol w="3048000"/></a:tblGrid>${rows.map((r) => `<a:tr h="370840">${r.map(cell).join("")}</a:tr>`).join("")}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>`;
const picture = `<p:pic><p:nvPicPr><p:cNvPr id="3" name="Picture 3" descr="test card"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdImg"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>${xfrm(457200, 1600200, 2438400, 1828800)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>`;
const bullets = [
  [0, "Top point"],
  [1, "Second level"],
  [2, "Third level"],
  [0, "Back to top"],
];
const slides = [
  slide(title("First slide") + shape(3, "body", bullets, bodyBox)),
  slide(title("Hidden slide") + table, true),
  slide(title("Third slide") + picture),
];
const notes = `${X}<p:notes ${P}><p:cSld><p:spTree>${grp}${shape(2, "body", [[0, "Synthetic speaker notes."]], "")}</p:spTree></p:cSld></p:notes>`;
const master = (kind, inner) =>
  `${X}<p:${kind} ${P}><p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg><p:spTree>${grp}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>${inner}</p:${kind}>`;
const layout = `${X}<p:sldLayout ${P} type="titleOnly" preserve="1"><p:cSld name="Title Only"><p:spTree>${grp}${title("Title")}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>`;
const clr = (n, v) => `<a:${n}><a:srgbClr val="${v}"/></a:${n}>`;
const solid = '<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>';
const colours = [
  ["dk1", "000000"],
  ["lt1", "FFFFFF"],
  ["dk2", "1F2A44"],
  ["lt2", "E7E6E6"],
  ["accent1", "2F6F80"],
  ["accent2", "C0392B"],
  ["accent3", "27AE60"],
  ["accent4", "F1C40F"],
  ["accent5", "8E44AD"],
  ["accent6", "E67E22"],
  ["hlink", "0563C1"],
  ["folHlink", "954F72"],
];
const font = '<a:latin typeface="Arial"/><a:ea typeface=""/><a:cs typeface=""/>';
const theme = `${X}<a:theme xmlns:a="${NS}/drawingml/2006/main" name="Synthetic"><a:themeElements><a:clrScheme name="Synthetic">${colours.map(([n, v]) => clr(n, v)).join("")}</a:clrScheme><a:fontScheme name="Synthetic"><a:majorFont>${font}</a:majorFont><a:minorFont>${font}</a:minorFont></a:fontScheme><a:fmtScheme name="Synthetic"><a:fillStyleLst>${solid.repeat(3)}</a:fillStyleLst><a:lnStyleLst>${`<a:ln w="9525">${solid}</a:ln>`.repeat(3)}</a:lnStyleLst><a:effectStyleLst>${"<a:effectStyle><a:effectLst/></a:effectStyle>".repeat(3)}</a:effectStyleLst><a:bgFillStyleLst>${solid.repeat(3)}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>`;
const presentation = `${X}<p:presentation ${P}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rIdM"/></p:sldMasterIdLst><p:notesMasterIdLst><p:notesMasterId r:id="rIdN"/></p:notesMasterIdLst><p:sldIdLst><p:sldId id="256" r:id="rIdS1"/><p:sldId id="257" r:id="rIdS2"/><p:sldId id="258" r:id="rIdS3"/></p:sldIdLst><p:sldSz cx="9144000" cy="6858000" type="screen4x3"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>`;
const pml = "presentationml";
const layoutRel = R("rIdL", "slideLayout", "../slideLayouts/slideLayout1.xml");
const overrides = [
  ov("/ppt/presentation.xml", `${pml}.presentation.main`),
  ...[1, 2, 3].map((n) => ov(`/ppt/slides/slide${n}.xml`, `${pml}.slide`)),
  ov("/ppt/slideMasters/slideMaster1.xml", `${pml}.slideMaster`),
  ov("/ppt/slideLayouts/slideLayout1.xml", `${pml}.slideLayout`),
  ov("/ppt/notesMasters/notesMaster1.xml", `${pml}.notesMaster`),
  ov("/ppt/notesSlides/notesSlide1.xml", `${pml}.notesSlide`),
  ov("/ppt/theme/theme1.xml", "theme"),
  ov("/ppt/theme/theme2.xml", "theme"),
].join("");

write(
  "theta.pptx",
  zip([
    [
      "[Content_Types].xml",
      `${X}<Types xmlns="${NS}/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpeg" ContentType="image/jpeg"/>${overrides}</Types>`,
    ],
    [
      "_rels/.rels",
      rels(
        R("rId1", "officeDocument", "ppt/presentation.xml"),
        `<Relationship Id="rId2" Type="${NS}/package/2006/relationships/metadata/thumbnail" Target="docProps/thumbnail.jpeg"/>`,
      ),
    ],
    ["docProps/thumbnail.jpeg", readFileSync(new URL("nu.jpg", OUT)), { store: true }],
    ["ppt/presentation.xml", presentation],
    [
      "ppt/_rels/presentation.xml.rels",
      rels(
        R("rIdM", "slideMaster", "slideMasters/slideMaster1.xml"),
        R("rIdN", "notesMaster", "notesMasters/notesMaster1.xml"),
        R("rIdS1", "slide", "slides/slide1.xml"),
        R("rIdS2", "slide", "slides/slide2.xml"),
        R("rIdS3", "slide", "slides/slide3.xml"),
        R("rIdT", "theme", "theme/theme1.xml"),
      ),
    ],
    ...slides.map((s, i) => [`ppt/slides/slide${i + 1}.xml`, s]),
    ["ppt/slides/_rels/slide1.xml.rels", rels(layoutRel)],
    ["ppt/slides/_rels/slide2.xml.rels", rels(layoutRel)],
    [
      "ppt/slides/_rels/slide3.xml.rels",
      rels(
        layoutRel,
        R("rIdImg", "image", "../media/card.png"),
        R("rIdNotes", "notesSlide", "../notesSlides/notesSlide1.xml"),
      ),
    ],
    ["ppt/media/card.png", png(64, 48, (x, y) => card(x, y, 64, 48)), { store: true }],
    ["ppt/notesSlides/notesSlide1.xml", notes],
    [
      "ppt/notesSlides/_rels/notesSlide1.xml.rels",
      rels(
        R("rIdS", "slide", "../slides/slide3.xml"),
        R("rIdNM", "notesMaster", "../notesMasters/notesMaster1.xml"),
      ),
    ],
    [
      "ppt/slideMasters/slideMaster1.xml",
      master("sldMaster", '<p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rIdL"/></p:sldLayoutIdLst>'),
    ],
    [
      "ppt/slideMasters/_rels/slideMaster1.xml.rels",
      rels(R("rIdL", "slideLayout", "../slideLayouts/slideLayout1.xml"), R("rIdT", "theme", "../theme/theme1.xml")),
    ],
    ["ppt/slideLayouts/slideLayout1.xml", layout],
    [
      "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
      rels(R("rIdM", "slideMaster", "../slideMasters/slideMaster1.xml")),
    ],
    ["ppt/notesMasters/notesMaster1.xml", master("notesMaster", "")],
    ["ppt/notesMasters/_rels/notesMaster1.xml.rels", rels(R("rIdT", "theme", "../theme/theme2.xml"))],
    ["ppt/theme/theme1.xml", theme],
    ["ppt/theme/theme2.xml", theme],
  ]),
);
```

### `spike/p4/gen/pdf.mjs`

```js
// iota.pdf (two pages of text), kappa-jbig2.pdf (a JBIG2 image, generic region, arithmetic
// coded by the encoder below), lambda-jpx.pdf (a JPEG 2000 image, nu.jp2 from images.mjs) and
// mu-hostile.pdf (an outside link, a script action on open and a form submit action).
import { readFileSync } from "node:fs";
import { OUT, SERVER, write } from "./lib.mjs";

function pdf(objects) {
  let out = "%PDF-1.7\n%\xe2\xe3\xcf\xd3\n";
  const parts = [Buffer.from(out, "latin1")];
  let size = parts[0].length;
  const offsets = [];
  objects.forEach((obj, i) => {
    offsets.push(size);
    const head = Buffer.from(`${i + 1} 0 obj\n`, "latin1");
    const body = Buffer.isBuffer(obj) ? obj : Buffer.from(obj, "latin1");
    const tail = Buffer.from("\nendobj\n", "latin1");
    parts.push(head, body, tail);
    size += head.length + body.length + tail.length;
  });
  out = `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const o of offsets) out += `${String(o).padStart(10, "0")} 00000 n \n`;
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${size}\n%%EOF\n`;
  parts.push(Buffer.from(out, "latin1"));
  return Buffer.concat(parts);
}
const stream = (dict, data) =>
  Buffer.concat([Buffer.from(`<< ${dict} /Length ${data.length} >>\nstream\n`, "latin1"), data, Buffer.from("\nendstream", "latin1")]);
const text = (lines) =>
  Buffer.from(`BT /F1 18 Tf 72 720 Td 24 TL ${lines.map((l) => `(${l}) '`).join(" ")} ET`, "latin1");
const font = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";

write(
  "iota.pdf",
  pdf([
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 7 0 R >> >> /Contents 5 0 R >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 7 0 R >> >> /Contents 6 0 R >>",
    stream("", text(["First page of a synthetic document.", "Find the word lantern here."])),
    stream("", text(["Second page.", "The word lantern appears again."])),
    font,
  ]),
);

const imagePdf = (imageDict, data, label) =>
  pdf([
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 6 0 R >> /XObject << /Im1 5 0 R >> >> /Contents 4 0 R >>",
    stream("", Buffer.from(`BT /F1 18 Tf 72 720 Td (${label}) Tj ET q 256 0 0 128 72 500 cm /Im1 Do Q`, "latin1")),
    stream(imageDict, data),
    font,
  ]);

// MQ arithmetic encoder (the JBIG2 specification's software conventions).
const QE = [
  [0x5601, 1, 1, 1], [0x3401, 2, 6, 0], [0x1801, 3, 9, 0], [0x0ac1, 4, 12, 0], [0x0521, 5, 29, 0],
  [0x0221, 38, 33, 0], [0x5601, 7, 6, 1], [0x5401, 8, 14, 0], [0x4801, 9, 14, 0], [0x3801, 10, 14, 0],
  [0x3001, 11, 17, 0], [0x2401, 12, 18, 0], [0x1c01, 13, 20, 0], [0x1601, 29, 21, 0], [0x5601, 15, 14, 1],
  [0x5401, 16, 14, 0], [0x5101, 17, 15, 0], [0x4801, 18, 16, 0], [0x3801, 19, 17, 0], [0x3401, 20, 18, 0],
  [0x3001, 21, 19, 0], [0x2801, 22, 19, 0], [0x2401, 23, 20, 0], [0x2201, 24, 21, 0], [0x1c01, 25, 22, 0],
  [0x1801, 26, 23, 0], [0x1601, 27, 24, 0], [0x1401, 28, 25, 0], [0x1201, 29, 26, 0], [0x1101, 30, 27, 0],
  [0x0ac1, 31, 28, 0], [0x09c1, 32, 29, 0], [0x08a1, 33, 30, 0], [0x0521, 34, 31, 0], [0x0441, 35, 32, 0],
  [0x02a1, 36, 33, 0], [0x0221, 37, 34, 0], [0x0141, 38, 35, 0], [0x0111, 39, 36, 0], [0x0085, 40, 37, 0],
  [0x0049, 41, 38, 0], [0x0025, 42, 39, 0], [0x0015, 43, 40, 0], [0x0009, 44, 41, 0], [0x0005, 45, 42, 0],
  [0x0001, 45, 43, 0], [0x5601, 46, 46, 0],
];
function mqEncode(bits, contextOf, count) {
  const index = new Uint8Array(65536);
  const mps = new Uint8Array(65536);
  const out = [];
  let a = 0x8000;
  let c = 0;
  let ct = 12;
  let b = -1;
  const byteOut = () => {
    const prev = b < 0 ? 0 : out[b];
    if (prev === 0xff) {
      out.push(c >>> 20);
      b = out.length - 1;
      c &= 0xfffff;
      ct = 7;
    } else if (c < 0x8000000) {
      out.push(c >>> 19);
      b = out.length - 1;
      c &= 0x7ffff;
      ct = 8;
    } else {
      out[b] += 1;
      if (out[b] === 0xff) {
        c &= 0x7ffffff;
        out.push(c >>> 20);
        b = out.length - 1;
        c &= 0xfffff;
        ct = 7;
      } else {
        out.push(c >>> 19);
        b = out.length - 1;
        c &= 0x7ffff;
        ct = 8;
      }
    }
  };
  const renorm = () => {
    do {
      a = (a << 1) & 0xffff;
      c *= 2;
      ct -= 1;
      if (ct === 0) byteOut();
    } while ((a & 0x8000) === 0);
  };
  for (let n = 0; n < count; n++) {
    const cx = contextOf(n);
    const d = bits(n);
    const [qe, nmps, nlps, sw] = QE[index[cx]];
    a -= qe;
    if (d === mps[cx]) {
      if ((a & 0x8000) === 0) {
        if (a < qe) a = qe;
        else c += qe;
        index[cx] = nmps;
        renorm();
      } else {
        c += qe;
      }
    } else {
      if (a < qe) c += qe;
      else a = qe;
      if (sw) mps[cx] = 1 - mps[cx];
      index[cx] = nlps;
      renorm();
    }
  }
  const temp = c + a;
  c |= 0xffff;
  if (c >= temp) c -= 0x8000;
  c *= 2 ** ct;
  byteOut();
  c *= 2 ** ct;
  byteOut();
  if (out[b] !== 0xff) out.push(0xff);
  out.push(0xac);
  return Buffer.from(out);
}

// A 64x32 bilevel image (1 = black): a frame, a diagonal and a filled square.
const W = 64;
const H = 32;
const pixel = (x, y) =>
  x < 0 || y < 0 || x >= W ? 0 : x === 0 || y === 0 || x === W - 1 || y === H - 1 || x === y * 2 || (x > 40 && x < 56 && y > 8 && y < 24) ? 1 : 0;
// Template 0 with the nominal adaptive pixels; bit 15 is (-2,-2), bit 0 is (-1,0).
const T0 = [
  [-2, -2], [-1, -2], [0, -2], [1, -2], [2, -2], [-3, -1], [-2, -1], [-1, -1],
  [0, -1], [1, -1], [2, -1], [3, -1], [-4, 0], [-3, 0], [-2, 0], [-1, 0],
];
const coded = mqEncode(
  (n) => pixel(n % W, Math.floor(n / W)),
  (n) => T0.reduce((cx, [dx, dy]) => (cx << 1) | pixel((n % W) + dx, Math.floor(n / W) + dy), 0),
  W * H,
);
const u32 = (v) => {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(v >>> 0);
  return b;
};
const segment = (number, type, data) =>
  Buffer.concat([u32(number), Buffer.from([type, 0, 1]), u32(data.length), data]);
const at = Buffer.from([3, 0xff, 0xfd, 0xff, 2, 0xfe, 0xfe, 0xfe]);
const jbig2 = Buffer.concat([
  segment(0, 48, Buffer.concat([u32(W), u32(H), u32(0), u32(0), Buffer.from([0, 0, 0])])),
  segment(1, 38, Buffer.concat([u32(W), u32(H), u32(0), u32(0), Buffer.from([0, 0]), at, coded])),
  segment(2, 49, Buffer.alloc(0)),
]);
write(
  "kappa-jbig2.pdf",
  imagePdf(`/Type /XObject /Subtype /Image /Width ${W} /Height ${H} /ColorSpace /DeviceGray /BitsPerComponent 1 /Filter /JBIG2Decode`, jbig2, "JBIG2 image below"),
);

const jp2 = readFileSync(new URL("nu.jp2", OUT));
write(
  "lambda-jpx.pdf",
  imagePdf("/Type /XObject /Subtype /Image /Width 64 /Height 48 /Filter /JPXDecode", jp2, "JPEG 2000 image below"),
);

write(
  "mu-hostile.pdf",
  pdf([
    `<< /Type /Catalog /Pages 2 0 R /OpenAction 6 0 R /Names << /JavaScript << /Names [(probe) 6 0 R] >> >> >>`,
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R /Annots [7 0 R 8 0 R] /AA << /O 9 0 R >> >>",
    stream("", text(["A link to the recording server.", "A script action runs on open."])),
    font,
    `<< /S /JavaScript /JS (app.launchURL\\("${SERVER}/pdf-js-launch", true\\); this.submitForm\\("${SERVER}/pdf-js-submit"\\);) >>`,
    `<< /Type /Annot /Subtype /Link /Rect [72 690 400 720] /Border [0 0 0] /A << /S /URI /URI (${SERVER}/pdf-uri) >> >>`,
    `<< /Type /Annot /Subtype /Link /Rect [72 660 400 690] /Border [0 0 0] /A << /S /SubmitForm /F << /FS /URL /F (${SERVER}/pdf-submit) >> >> >>`,
    `<< /S /Launch /F (${SERVER}/pdf-launch) >>`,
  ]),
);
```

### `spike/p4/parquet-gen/Cargo.toml`

```toml
[package]
name = "parquet-gen"
version = "0.0.0"
edition = "2024"
publish = false

[workspace]

[dependencies]
arrow = { version = "57", default-features = false }
parquet = { version = "57", default-features = false, features = ["arrow", "snap", "zstd", "flate2", "flate2-rust_backened", "lz4", "brotli"] }
calamine = { version = "0.41", features = ["dates"] }
```

### `spike/p4/parquet-gen/src/main.rs`

```rust
// Writes one .parquet fixture per codec (two row groups, a nested list column), then reads the
// spreadsheet fixtures back with the planned reader as a check.
use std::{fs::File, sync::Arc};

use arrow::array::{ArrayRef, Date32Array, Float64Array, Int64Array, ListBuilder, StringArray, StringBuilder};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use calamine::{open_workbook_auto, Data, Reader};
use parquet::arrow::ArrowWriter;
use parquet::basic::{BrotliLevel, Compression, GzipLevel, ZstdLevel};
use parquet::file::properties::WriterProperties;

fn main() {
    let dir = std::env::args().nth(1).expect("fixtures folder");
    let n = 30i64;
    let mut tags = ListBuilder::new(StringBuilder::new());
    for i in 0..n {
        for t in 0..(i % 3) {
            tags.values().append_value(format!("tag{t}"));
        }
        tags.append(i % 5 != 4);
    }
    let schema = Arc::new(Schema::new(vec![
        Field::new("id", DataType::Int64, false),
        Field::new("name", DataType::Utf8, true),
        Field::new("score", DataType::Float64, true),
        Field::new("day", DataType::Date32, true),
        Field::new("tags", DataType::List(Arc::new(Field::new("item", DataType::Utf8, true))), true),
    ]));
    let cols: Vec<ArrayRef> = vec![
        Arc::new(Int64Array::from_iter_values(0..n)),
        Arc::new(StringArray::from_iter((0..n).map(|i| (i % 7 != 6).then(|| format!("row {i}"))))),
        Arc::new(Float64Array::from_iter((0..n).map(|i| Some(i as f64 * 1.5)))),
        Arc::new(Date32Array::from_iter_values((0..n).map(|i| 20454 + i as i32))),
        Arc::new(tags.finish()),
    ];
    let batch = RecordBatch::try_new(schema.clone(), cols).unwrap();
    let codecs = [
        ("snappy", Compression::SNAPPY),
        ("zstd", Compression::ZSTD(ZstdLevel::default())),
        ("gzip", Compression::GZIP(GzipLevel::default())),
        ("lz4", Compression::LZ4_RAW),
        ("brotli", Compression::BROTLI(BrotliLevel::default())),
    ];
    for (name, codec) in codecs {
        let props = WriterProperties::builder().set_compression(codec).set_max_row_group_size(20).build();
        let file = File::create(format!("{dir}/epsilon-{name}.parquet")).unwrap();
        let mut w = ArrowWriter::try_new(file, schema.clone(), Some(props)).unwrap();
        w.write(&batch).unwrap();
        w.close().unwrap();
    }
    for name in ["gamma.xlsx", "delta.ods"] {
        let mut wb = open_workbook_auto(format!("{dir}/{name}")).unwrap();
        for sheet in wb.sheet_names() {
            let range = wb.worksheet_range(&sheet).unwrap();
            let rows: Vec<String> = range
                .rows()
                .map(|r| r.iter().map(|c| match c { Data::Empty => "_".into(), c => format!("{c:?}") }).collect::<Vec<_>>().join(" | "))
                .collect();
            println!("{name} [{sheet}] {:?}\n  {}", range.get_size(), rows.join("\n  "));
            if let Ok(f) = wb.worksheet_formula(&sheet) {
                let fs: Vec<&String> = f.used_cells().map(|(_, _, s)| s).collect();
                println!("  formulas: {fs:?}");
            }
        }
    }
}
```
