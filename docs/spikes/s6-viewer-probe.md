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
| V8 binary growth, crates as P4-T02 adds them | — | — | — | release builds (`--features tauri/custom-protocol`, the workspace's release profile) of the app on macOS arm64, same UI build: `main` 10,722,160 B; with `peroun-tables` and `peroun-docs` as skeletons naming each dependency once 10,755,248 B (+33,088 B); with a scratch function that opens CSV, both text decoders, `.xlsx` (range and cell reader), `.xlsb`, `.ods`, `.parquet` rows and a ZIP of XML parts 12,424,992 B (+1,702,832 B, +1.62 MiB) on `calamine` 0.31, and 12,639,984 B (+1,917,824 B, +1.83 MiB) on `calamine` 0.41 with `zip` 9.1 and `quick-xml` 0.42 |
| V8 `cargo deny check` | — | — | — | with `calamine` 0.31 the licences pass but the advisories fail: RUSTSEC-2026-0194 and -0195 (`quick-xml` 0.38, fixed in 0.41), RUSTSEC-2026-0367, -0368, -0369, -0429, -0545, -0548 (`zip` 4.6, fixed in 9.0 and 9.0.5), RUSTSEC-2026-0436 (`cfb` through `calamine`, fixed in `calamine` 0.38) and RUSTSEC-2026-0628 (`calamine`'s `.xls`, `.xlsb` and `.ods` readers panic or allocate without bound on crafted files, fixed in 0.39). With `calamine` 0.41 (`zip` 9.1 and `quick-xml` 0.42, as it pins them): advisories, bans, licences and sources ok; the `license lists` and `npm licenses` steps pass (`jszip` included, with `prismjs`, `pdfjs-dist` and `docx-preview` installed); `notices` passes after `cargo xtask notices` |
| V8 a `.parquet` with a codec left out | — | — | — | with `parquet` 57.3 built without brotli, `epsilon-brotli.parquet` opens, and its row iterator answers "Parquet error: Disabled feature at compile time: brotli" for the first row and then the same error for every later call (still after 100,000), so a loop that skips errors never ends; the other four fixtures read |
| V9 virtual list exports | — | — | — | the first chunk already holds the whole list library, `TableVirtuoso` and `VirtuosoGrid` included (their `thead`, `tfoot`, `fixedHeaderContent` and `virtuoso-grid` strings are in it): the library builds every component at the top of its one module, which the bundler keeps. Initial JS with a lazy chunk importing nothing 173,784 B, importing `Virtuoso` 173,783 B, importing `TableVirtuoso` 173,795 B (+12 B) |
| V9 a lazy slot | — | — | — | one `lazy(() => import(…))` with its `Suspense` in `App` adds 41 B of initial JS (173,743 to 173,784 B) |
| V10 chunk list, groups as planned | — | — | — | `codeSplitting.groups` for `viewerShared`, `pdfLibrary`, `docxLibrary` and `viewerApi`: the groups capture their dependencies, so `react-markdown`, the IPC core and `react` move into `viewerShared` and `viewerApi`, which become initial: initial JS 177,182 B in six files (over the 174,080 B gate). Without that capture (`includeDependenciesRecursively: false`), or with only the two library groups, the first chunk splits into seven files (`core`, `event`, `jsx-runtime`, `react`, `preload-helper`, `rolldown-runtime`, `index`): 175,805 to 175,822 B, also over |
| V10 chunk list, names instead of groups | — | — | — | no groups; a `chunkFileNames` function names a chunk holding `pdfjs-dist/build/pdf.mjs` `pdfLibrary`, one holding `docx-preview` `docxLibrary`, and a shared chunk made only of `viewer/{tokens,markdown,frame}/` and `changes/{visible,wordPairs,HunkView}` modules `viewerShared`: initial JS 173,970 B in one file (+227 B over `main` for the slot and its import in `App`). Lazy JavaScript: `ViewerView` 854 B (with `viewerApi` folded in: no chunk of its own), `CodeView` 279, `TableView` 211, `ImageView` 158, `PdfView` 370, `MarkdownView` 253, `HtmlView` 260, `NotebookView` 252, `DocxView` 410, `PptxView` 167, three `viewerShared-<hash>.js` (tokens client and `CodeBlock` 427, `HunkView` with `visible` 1,288, `MarkdownBody` with the frame 369; 2,084 B together), `codeTokens` 28,309, `pdfLibrary` 131,570, `pdf.worker.min-<hash>.mjs` 378,377, `docxLibrary` 48,190 B, plus the decoders as copied files; and today's lazy chunks without budgets: `xterm` 81,495, `sessionMeta` 683, `closedTabs` 641, `addon-fit` 494, `field` 279, `dist-js` 160 B |

## Findings from making the fixtures

- `calamine` 0.31 reads an `.ods` error cell (`calcext:value-type="error"`) as its cached
  `office:value` (`0`), not as `#DIV/0!`; `.xlsx` errors read as `Error(Div0)` and `Error(NA)`.
- `calamine` drops trailing repeated empty rows of an `.ods` sheet (`delta.ods` "Data" is 4×4).
- `pdfjs-dist` 6.5 decodes the JBIG2 and JPEG 2000 fixtures in Node with `useWasm: false` and
  the two `*_nowasm_fallback.js` files: it loads them with `import(wasmUrl + name)`, not `fetch`.
