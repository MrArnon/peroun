---
id: P4-S1
title: "Viewer webview probe"
plan: plan-4-viewers
status: done
depends_on: [P3-T40]
test_commit: null
feat_commit: ad2d8c795c4b28441e54e4706f1c2b025e5f9501
---

# P4-S1: Viewer webview probe

Lane 0, first. Plan: `docs/plans/plan-4-viewers.md`. The viewers lean on webview behaviour that
differs between the three systems and is not documented well enough to write blind tests from:
sandboxed `srcdoc` frames under the app's CSP, module workers, raw IPC bytes, `blob:` images, the
image types each engine decodes, the PDF library's worker, a library rendering into a shadow root,
and `qlmanage -p` started by the app. This probe records each, makes the synthetic fixtures the
lanes share, and measures the app's binary growth with the new crates.

**Files:** `docs/spikes/s6-viewer-probe.md`; `fixtures/viewers/**` with `fixtures/viewers/README.md`
(what each file is and the script that made it); `fixtures/viewers/recording-server.mjs` (kept for
P4-T19); throwaway pages and builds under `spike/p4/` (ignored by git); with the rulings, the
spec's "Amendments from P4-S1", the plan and the task files they touch; the Windows and Linux rows
in `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`.

## Rules

1. Synthetic content only. Every fixture is made by a script under `spike/p4/` whose source goes
   into the fixtures README: CSV and TSV texts, `.xlsx` and `.ods` with two sheets (dates, an
   error, a formula with its cached value), a `.parquet` file per codec (snappy, zstd, gzip, lz4,
   brotli; the brotli one from a scratch build with that codec), a notebook with every output kind,
   a DOCX with headings, a list, a table, an image, a header, a footnote and an outside link, a
   DOCX holding an altChunk HTML part with a `target=_top` link and a script, a PDF with a JBIG2
   image and one with a JPEG 2000 image, a
   PPTX with three slides (one hidden), a table, a picture, notes and a thumbnail, a two-page PDF
   with text, and one image per type (PNG, JPEG, GIF, WebP, BMP, ICO, AVIF, TIFF, HEIC if a
   synthetic one can be made, SVG). Each file under 200 KB.
2. A **recording server** (`recording-server.mjs`, a script with no dependencies) listens on
   `127.0.0.1:<port>`, answers 204 to everything and writes each request line to a log. The hostile
   fixtures point every external reference at it, so any request is evidence.
3. The engines: the app on macOS (its webview), and the browser demo build served locally to the
   test browser driver's two engines, one of the same family as the Windows webview and one as the
   Linux webview. The stand-ins load over `http://`, not the app's own scheme, and never use the
   app's IPC; the macOS-family engine decodes images with the system's decoders. So V2, V3, V4 and
   V5 count as answers only for the macOS app; for Windows and Linux their rows are added to the
   P2-T16 manual list (run in the real app), and the stand-in results are noted as hints. The
   designed fallbacks hold whatever those rows find: tokens stay plain if the worker fails to load,
   and the PDF library runs its in-page fake worker if its worker cannot start.
4. No network beyond the recording server; nothing in the probe calls a model.
5. Record the versions: system, webview, the test browser driver and its engines, the script
   runtime, the libraries.

## Checklist

Each line is a row in the results table: check, result per engine, evidence.

- [x] V1 **Sandboxed frame.** `fixtures/viewers/hostile.html` (a `<script>` that posts to the
  server, `onerror` and `onload` handlers, `<meta http-equiv="refresh" content="0;url=…">`, a
  remote `<img>`, a CSS `url()` and `@import`, a `<link rel=prefetch>`, a form that submits on
  load, an `<a target=_top>` clicked by a synthetic event, an `<iframe>` to the server) as the
  `srcdoc` of `<iframe sandbox="">` with the spec's CSP meta first, under the app's CSP: the server
  log stays empty; Peroun's page does not navigate; styles and `data:` images render. The same
  without the meta (does the inherited CSP alone hold?).
- [x] V2 **PDF library.** `pdfjs-dist` with its worker as an app file, under the CSP: the fixture
  PDF renders; text layer selection works; `getDocument({ data, ...PDF_OPTIONS })` with P4-T15's
  options (`useWasm: false`, `wasmUrl` the decoders' app folder, `iccUrl: null`,
  `useWorkerFetch: true`; no map or font URLs) makes no request outside the app; the JBIG2 and
  JPEG 2000 fixtures render through the two JS decoders loaded from the app (record how they
  load: script import or fetch, and whether `connect-src` allows it; if not, the ruling changes
  P4-T15 or lists them as known limits); a PDF with an outside link and a script action makes no
  request. Record the names and sizes of the library chunk, its worker and the decoders.
- [x] V3 **Raw bytes.** A command answering `tauri::ipc::Response` with 1, 16 and 64 MB: time to
  an `ArrayBuffer` in the webview and the webview process's peak memory; a `blob:` image under the
  CSP with `blob:` added to `img-src` only.
- [x] V4 **Image types.** Which of the image fixtures each engine decodes through an `<img>` with
  a `blob:` URL; how a failure shows (`error` event); an SVG with script and an external `<image>`
  runs nothing and fetches nothing.
- [x] V5 **Tokenizer worker.** A module worker from the UI build that sets `self.Prism = { manual:
      true, disableWorkerMessageHandler: true }` before importing `prismjs` and its grammars: it
      loads in each engine under the CSP; it does not answer foreign messages by itself; time to
      tokenize a 1 MB TypeScript fixture.
- [x] V6 **Shadow root.** `docx-preview` with P4-T18's options rendering the DOCX fixture into
  elements inside a shadow root: the document's styles stay inside (a `body { color: red }` rule
  in its styles does not reach the page); images are `data:` URLs; a capture-phase click handler
  stops link navigation; with `ignoreFonts: true` no font request is made; the altChunk fixture
  creates no `iframe` with `renderAltChunks: false` (and record what it creates with the
  default).
- [x] V7 **Quick preview.** From the app on macOS, `/usr/bin/qlmanage -p <path>` as an argument
  list with null standard streams: the panel shows the DOCX, PPTX, XLSX and PDF fixtures; it comes
  to the front or not; killing the child closes it; a second spawn while one is open; its exit
  code when the user closes the panel.
- [x] V8 **Binary growth.** A release build of the app with `peroun-tables` and `peroun-docs`
  dependencies added as in P4-T02 (on a scratch branch): the app binary's size against `main`, on
  macOS arm64; `cargo deny check licenses` and `cargo xtask check` licence steps pass.
- [x] V9 **Virtual list exports.** A scratch build where a lazy chunk imports only the `Virtuoso`
  list the chat uses: the initial chunk does not grow (and how much it grows if `TableVirtuoso` is
  imported instead).
- [x] V10 **Chunk list.** A scratch build of the planned import graph (P4-T02's placeholders,
  `viewerApi.ts`, the chunk groups `viewerShared`, `pdfLibrary` and `docxLibrary`, and each view
  importing what its task says: CodeView, MarkdownView and NotebookView the tokens and
  `CodeBlock`; CodeView `HunkView`; the Markdown, HTML and notebook views `MarkdownBody` and
  `SandboxFrame`): list every emitted JavaScript file (`.js` and `.mjs`) with its gzip size and
  whether it is initial. Every non-initial one must match a budget the plan names; any other
  becomes a ruling (a group or a budget) before P4-T02.

## Output

`docs/spikes/s6-viewer-probe.md` in the shape of `s5-composer-probe.md`: versions, the results
table, and one ruling per row that changes the spec, plan or a task ("V1: the inherited CSP alone
holds; keep the meta for notebooks" or "V7: the panel opens behind the window; the button says
so"). Apply each ruling to the documents it names in the same commit, and list them under the
spec's "Amendments from P4-S1".

## Steps

- [x] Fixture scripts and fixtures; the recording server.
- [x] V1–V10 on macOS in the app and in both engines; record results; add the Windows and Linux
  rows of V2–V5 to the P2-T16 list. (Under the owner's rule that no app window opens, the app's
  own rows of V1–V5 and V7's live panel went to the P2-T16 list too; see the spike's header.)
- [x] Write the spike document and the rulings; amend the spec, the plan and the tasks.
- [x] `cargo xtask tasks`; `cargo xtask check --fast`.
- [x] Commit `docs(P4-S1): …` with the fixtures; set this task `done` with the commit.
