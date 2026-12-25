# Spike S6: viewer webview probe (P4-S1)

- Date: 2026-12-25. Machine: macOS 26.7.3 (25G342), arm64; system WebKit 21624.5.1.11.3
  (Safari 27.2), which the app's webview (`wry` 0.58.2, `tauri` 2.13.1, `tauri-cli` 2.13.1)
  uses. Rust 1.100.1; Node.js 26.7.0; Vite 8.4.5.
- Test browser driver: Playwright 1.66.1 from a script, headless only: Chromium (Chrome Headless
  Shell 161.0.8219.4, the family of the Windows webview) and WebKit (Playwright's build 2413, the
  family of the Linux webview; on macOS it decodes images with the system's decoders).
- Libraries: `prismjs` 1.30.0, `pdfjs-dist` 6.5.438, `docx-preview` 0.4.1, `jszip` 3.10.2,
  `react-virtuoso` 4.18.27 (the chat's). Rust: `calamine` 0.31.0, `parquet` 57.3.3, `zip` 4.6.1,
  `quick-xml` 0.38.4 (as `calamine` pins them).
- Owner rule, binding during the probe: the active window stays where it is. So no app window
  was opened (no `cargo tauri dev`, no launched build), no visible browser, no `open -a`, no
  `qlmanage -p`. Every webview check ran headlessly in the two engines; the checks that need the
  real app window (V1 to V5 in the app, V7's panel) are rows of the P2-T16 manual list. Where
  the spec needs an answer for macOS before the lanes, the WebKit engine stands in and the row
  says so.
- Network: none beyond `127.0.0.1`. Pages were served by a small static server under
  `spike/p4/` with the app's CSP as a header (`connect-src` widened only where a row says), and
  every hostile reference pointed at `fixtures/viewers/recording-server.mjs` on port 47801.
  Package downloads (npm, cargo, and the driver's headless engines) were the only other traffic.
- Content: synthetic only, from the scripts in `fixtures/viewers/README.md`.
- Scratch (ignored by git): `spike/p4/` holds the fixture scripts (`gen/`), the parquet writer
  (`parquet-gen/`), the probe pages and their driver (`probe/`, `node/`), and a scratch worktree
  `spike/p4/scratch` on the local branch `scratch/p4-s1` for the builds of V8 to V10.

## Rulings

None yet.

## Results

| Check | Chromium | WebKit | macOS app | Evidence |
| --- | --- | --- | --- | --- |
| V1 sandboxed frame, with the frame's CSP meta | holds: no request, no navigation; styles and the `data:` image render | holds, same | manual (P2-T16) | `spike/p4/node/run-v1.mjs`: the recording log stayed empty; the page's URL and its single navigation unchanged; in the frame the styled paragraph is `rgb(200, 30, 30)` with its border, the `data:` image is 16 px wide. Chromium refuses the meta refresh ("the document is sandboxed"); both block the remote stylesheet, `@import`, image, prefetch and nested frame by CSP and every script by the sandbox |
| V1 the same without the meta | holds, same | holds, same | manual (P2-T16) | the inherited CSP alone blocks every load: the console names the app's `img-src`, `style-src` and `default-src` (as `frame-src`) for each remote reference; nothing reached the server |
| V2 PDF library under the CSP | renders; text selects; decoders load | same | manual (P2-T16) | `run-page.mjs v2`: `iota.pdf` 2 pages, selecting the text layer gives "First page of a synthetic document. Find the word lantern here."; `kappa-jbig2.pdf` 7,040 and `lambda-jpx.pdf` 32,720 dark pixels in the image box; `mu-hostile.pdf` renders with nothing recorded. Requests: the page, `pdf-<hash>.js`, `pdf.worker.min-<hash>.mjs` (one worker per document), and `assets/pdf-decoders/{jbig2,openjpeg}_nowasm_fallback.js` from inside the worker, only for the PDF that needs each; nothing else, no font or ICC request |
| V2 how the decoders load | `import()` from the worker | same | — | `WasmImage.#getJsInstance` in `pdf.worker.mjs` runs `import(wasmUrl + name)`; with `useWasm: false` it never fetches, so `connect-src` is not involved and `script-src 'self'` allows it; `useWorkerFetch` only matters for `.wasm`, maps and fonts, none of which are used |
| V2 decoders under the dev server | decoders fail with a build-only copy; load with a dev middleware | same | — | with the copy in `generateBundle` only: "Failed to fetch dynamically imported module …/assets/pdf-decoders/jbig2_nowasm_fallback.js", "JBig2 failed to initialize", the image box blank (0 dark pixels), the page's text still renders. With a `configureServer` middleware serving the same two paths: 7,040 and 32,720 dark pixels, as in the build |
| V2 sizes (gzip -9) | — | — | — | `pdf-<hash>.js` 131,570 B (128.5 KiB), `pdf.worker.min-<hash>.mjs` 378,377 B (369.5 KiB), `jbig2_nowasm_fallback.js` 41,678 B (40.7 KiB), `openjpeg_nowasm_fallback.js` 89,512 B (87.4 KiB); all inside their budgets (145, 385, 44, 92) |
| V3 raw bytes over IPC | — | — | manual (P2-T16) | needs the app's IPC and window; not run under the owner rule |
| V3 `blob:` image under the CSP | loads with `blob:` in `img-src`; refused without | same | manual (P2-T16) | `run-page.mjs v4` with the planned CSP: every decodable type loads; with today's CSP every `blob:` image fails ("violates … img-src"; "Refused to load blob:…") |
| V4 image types through `blob:` | PNG, JPEG, GIF, WebP, BMP, ICO, AVIF, SVG load; TIFF and HEIC fail | all eleven load, TIFF and HEIC too (the system's decoders) | manual (P2-T16) | `run-page.mjs v4`; a failure is an `error` event on the `<img>`, nothing in the console; a PNG blob with no type also loads |
| V4 hostile SVG as an image | loads as an image; nothing runs or fetches | same | manual (P2-T16) | `hostile.svg` (onload, script, `<image href>`, `@import`, `url()` fill) loads as 80×40 with no request in the engine's log and nothing recorded |
| V5 tokenizer worker | loads under the CSP in 11 ms; ignores foreign messages; 1 MB of TypeScript in 104 ms | 17 ms; ignores them; 129 ms | manual (P2-T16) | `run-page.mjs v5`: a module worker from the build (`tokens-worker-<hash>.js`, 28,410 B gzip -9 with 28 grammars, 58 language names with aliases) answers `ready` with `Prism.manual` true; a foreign message in the library's own format gets no answer within 800 ms; 446,717 tokens. The same worker without the flag answers it with an HTML string |
| V6 DOCX in a shadow root | contained; `data:` images; links held; no frame | same | — | `run-page.mjs v6`: the document's style named `body` colours its paragraph red inside the root, a `body { color: red } p, span { … }` rule added to the root's style container colours the paragraphs inside, and an outside element with the classes `docx docx_body docx-wrapper` stays black on transparent; images `data:image/png;base64,…`; one table, five list paragraphs, the header and the footnote render; a synthetic click on the link with a capture-phase handler leaves the page where it was, nothing recorded |
| V6 fonts | no font request; no `@font-face` | same | — | with `ignoreFonts: true` the library never reads the font table (`if (!options.ignoreFonts && document.fontTablePart)`), so no font URL is made |
| V6 altChunk | `renderAltChunks: false`: no `iframe`, the part's text absent; default: an `iframe` with `srcdoc` and no `sandbox`, inside the root | same | — | with the default, the part's script did not run and its image did not load only because the app's CSP refused them ("Executing inline script violates … script-src 'self'"); so the option is the guard, the CSP a second one |
| V7 quick preview, live | — | — | manual (P2-T16) | `qlmanage -p` opens a window; not run under the owner rule |
| V7 the command line | `qlmanage -h`; `-t -o <dir>` makes thumbnails of the DOCX, PPTX, XLSX and PDF fixtures without a window; a missing path never exits | — | — | `/usr/bin/qlmanage -t -s 256 -o <tmp> eta.docx theta.pptx gamma.xlsx iota.pdf "path with space.docx"`: four PNG thumbnails (182×256, 256×192, 196×256, 197×256), so the system's generators read all four fixtures; it then waited on the missing fifth path until killed (SIGTERM; exit status 0) |

## Findings from making the fixtures

- `calamine` 0.31 reads an `.ods` error cell (`calcext:value-type="error"`) as its cached
  `office:value` (`0`), not as `#DIV/0!`; `.xlsx` errors read as `Error(Div0)` and `Error(NA)`.
- `calamine` drops trailing repeated empty rows of an `.ods` sheet (`delta.ods` "Data" is 4×4).
- `pdfjs-dist` 6.5 decodes the JBIG2 and JPEG 2000 fixtures in Node with `useWasm: false` and
  the two `*_nowasm_fallback.js` files: it loads them with `import(wasmUrl + name)`, not `fetch`.
