# Plan 4 verification (0.7.0 viewers)

- Date: 2026-12-26
- Machine: an Apple-silicon Mac, macOS 26.7.3; Linux in the `cargo xtask linux` container; the
  Windows build through `cargo xtask windows-check`; the demo build in the test browser driver's
  headless engines for the scene check, with no visible browser and no app window
- Commit range: the 0.6.1 release commit (`7a007e701a48d3e1521ca082101f9fca58faab72`) through
  the 0.7.0 release commit; the plan's work starts at the design
  `67f2e2bb8f6c645972bb640fdc33912b951dfdd9`, and every gate below ran on
  `efcf53e091b091bfa6ee697f92c8382e646734e9`
- Plan: [plan-4-viewers.md](../plans/plan-4-viewers.md); spec:
  [viewers](../specs/2026-12-26-viewers.md); tasks P4-S1 and P4-T01 to P4-T19
- The owner's rule held throughout: the active window stays where it is. No app binary was run,
  no browser window opened and no `open -a` used; checks that need a real window are rows of
  [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md). Screenshots stay outside the
  repository.

## Features

| Group | Tasks | What the user gets |
| --- | --- | --- |
| Opening files | P4-T03, P4-T04, P4-T10, P4-T11 | A viewer tab opened from a chat file link at its line, from the Changes view or from File → Open File…; a header with the default app, the folder, Reload and, on macOS, the quick preview |
| Code and changes | P4-T07, P4-T12, P4-T13 | Code with syntax colours, find and go to line; the file's changes against the last commit in place, and as a whole-file diff inline or side by side |
| Tables | P4-T05, P4-T06, P4-T14 | CSV, TSV and `.xlsx` in a paged grid with counting, sort, find and a cell bar |
| Images and PDF | P4-T15 | Images with zoom; PDF with zoom, page jump and find |
| Markdown, HTML and notebooks | P4-T08, P4-T16, P4-T17 | Rendered Markdown, HTML in a sandboxed frame with its source a click away, notebook cells and outputs; nothing runs and nothing loads from outside |
| Office documents | P4-T09, P4-T18 | DOCX as pages, PPTX as a slide outline with notes |

P4-T02 added every interface as types, stubs and slots, moved the settings view to a lazy chunk
to make room, and gave every lazy chunk a budget, before the ten lanes started.

## Tasks

Blind tests came first for P4-T03 to P4-T18, each on its own branch; the lanes then built against
them. "Fix rounds" counts the review rounds a lane needed before its review was clean.

| Task | Test commit | Feature commit | Fix rounds |
| --- | --- | --- | --- |
| P4-S1 Viewer webview probe | `9eca99cab70d5193a6486b3b8bd293c76c8d63e8` | through `19cf39b307e122888f9b41c68d1eb1734bf175cf` | none |
| P4-T02 Interfaces, room and slots | `b8307c077c38bb3c52585228972dc8e089f467f2` | `350b79dded637c6f74316dd702b163bd7aa1d79f`, `688f80fc8e849c78c6ab4336bb947a24b982b373` | 1, to `58622e16ff298be0d850564795ef5d8581fcc780` |
| P4-T03 File access, kinds and reads | `b375d44f969bdc04157f1fdd279413ae64721cb1` | `b89d056f4c7cfc340a414910f49e2cbcfbaf5d3e` | 1, to `0bf614003a3e6ee5bb60bad695042a21dc609eaa` |
| P4-T04 Quick preview on macOS | `7fe55f88d18fe41d6154249a18e55fa18568ba80` | `b72a255fbf521b86ba4f2e1b99daeb8a117dcda7` | 1, to `11c24a0b4923423b2fecd9bfa88dc6531bd1c0b6` |
| P4-T05 Tables: CSV and spreadsheets | `aad801e576a8d0f2c529d4b7a9b40dbddcde1f5d` | `00e8363c8d09d5a6a420df6e5f6046d97a8806c1` | 1, to `20133583343abbec812575c4f413fe45e7b861b2` |
| P4-T06 Tables: Parquet, sort, find and commands | `09fdd356e22dbb19559f78eb84af96eb8a2e5da2` | `7edf549170388a406d8004d9dd025a3cbab96c38` | 3, to `7f3a6d4e0b9bc0e3a40aeb4a4e634a5bfbec4d40`; then the page bound `adb8a2c6df79b22f67f9f856e2f256c3d937f732` |
| P4-T07 Whole-file diff | `94195b56d722544ea6658deec15dd07c72852918` | `5f5347ac9137b176d0f9a7fadeabee00ad74e291` | none |
| P4-T08 Notebooks in the core | `d547eb4d76f364d4689021ff7928a43d6657a72b` | `382bb5ae8d4f90b0d21bfbee5b546ba2d9693120` | 1, to `bd23f32b0d23d74e892c3b670801200b9f21caa5` |
| P4-T09 Slide outlines in the core | `dac1d5ecdda9c8ecc0bc415861e6456b6440dce3` | `34d4a08b3999e1353e67af9978ac817b1e0cdac4` | 1, to `79a1416d4a5f64ac6321f1f2ab0ef0e334ca76b4` |
| P4-T10 Viewer shell | `6a0055e69fef968f17f3673f1bcb9b7c5dc4375c` | `ec496fd4629ba79bb3407075394499485b03d96d` | 1, to `bcbe20383136e839db626e88e020fddef6792641` |
| P4-T11 Opening files from links, Changes and the menu | `d4c9c0251c72ac3c95cf4125de07c22ce98f9c22` | `55c6056524aea8df3a13f5017573ab619d75114b` | 1, to `84d74a8ed58e258decd699acd26a918f25603e08` |
| P4-T12 Code viewer | `aa35a7482396e72ea00d06bb60e9148dfe32f929` | `00d316b9ea2081977d1c11063865ac7f94d6ca17` | 1, to `ee5f8087ac59c9aa63a5f043ef01e42b08c92d23` |
| P4-T13 Changes in the code viewer | `e0e583752552d69a251e8230e5c1c987f9f375c1` | `ace84ad123eda46ef416e78be06043f531dce97d` | 1, to `1543e5d22d290cce6a7fb1f6f19cac3ec7c9e790` |
| P4-T14 Table grid | `1282436e5ff28588c4c8e87648a1bf87611f545f` | `99c348c179470d849e6e5d739724de69f81ffa27` | 1, to `366f65069e537ff749645db628dbeca2244463a8` |
| P4-T15 Images and PDF | `b3660d6f87e521bb2d36d38ba84515a77d4a54b4` | `75e38dcf9825c2a579aa9c3d312702f72fbd8b5c` | 1, to `511b8e384247e5c973184f5edd2258403e088a85` |
| P4-T16 Markdown and HTML | `82273c1efc05ba17b41cb18506ef9f1321b6ebe9` | `63bbf11a36a4886bd9083415b4e041ae04c2d470` | 2, to `80c74856e684f3dcef461d2ddfb7a85d77d2ca43` |
| P4-T17 Notebooks | `1708a5f023ed47505576d4a0369e14e049d8a1e8` | `bc4bdd96401ca51c1e6536d06cd0233e0708e1e5` | none |
| P4-T18 DOCX and PPTX | `6e180d9158aea1afc7ad6b7745a5abe692d89bf0` | `e12bb4fadef7c65901b89f048383f7f9dfd14e95` | 2, to `5f29369b3f33b7242a2c366a2123287917842f32` |
| P4-T19 Verification and 0.7.0 | the scene keys in `3ef0192433f14063f3cf6ff33b87c8c1245af7b7` | `3ef0192433f14063f3cf6ff33b87c8c1245af7b7` (scenes), `52088ce9ae066d569d966375c3ab9e3a719e27b4` (visual fixes), the fix waves below, this record | — |

P4-T01 is the umbrella: the spec, plan and tasks (`67f2e2bb8f6c645972bb640fdc33912b951dfdd9`)
and the two design review rounds (`20cbe3686ac72aec3f4e6695338cccd9965a35d7`,
`d3aab20977ca90c0dd460529baf53836b430f565`).

The ten lanes started from `lane/p4-0` at `82f93b5b26456da850d181952e3af13dc274d798` and merged
into `lane/p4-int`; all of them were in at `22eccc0dfac2bb8e827b628b8baa1e45baf6eec5`. Controller
rulings on frozen tests kept what they check: ten earlier UI tests wait for the lazy settings view
and the lazy-budget tests follow the stricter gate (`d066027cf784c28c3d9c91f6968a0e97a4367032`);
the fake PDF document's `destroy` gained its type (`f18294245fd2e839e1b0c21fbcf703ec15d33309`); and
the workspace-feature test reads the host system's features only
(`5c596c1fe9605405c16f75052408e58b75689c31`). Assertions changed only where a later ruling
changed the behaviour they pin; each such change is listed in the fix-wave reports and below.

## Probe facts

P4-S1 ran before any lane, headlessly, in the test browser driver's two engines (one of the
Windows webview's family, one of the macOS and Linux webviews' family) and in scratch release
builds ([spike S6](../spikes/s6-viewer-probe.md)). Its rulings, in short:

1. The app's inherited CSP alone keeps a sandboxed frame from loading or navigating; the frame's
   own CSP meta stays for defence in depth.
2. The PDF options stand. Each document starts its own worker; the image decoders load inside
   it from the app's origin, and the dev server serves the same two decoder paths.
3. The CSP reaches only HTML files, so the PDF and tokenizer workers run without one. Nothing in
   them evaluates code, and a test reads the installed worker file to keep it so.
4. Raw bytes over IPC need `blob:` in `img-src`, and that is enough.
5. Image types: the Windows-family engine fails TIFF and HEIC, which the view turns into "This
   image type cannot be shown here"; the other decodes all eleven. A hostile SVG shown as an
   image does nothing.
6. The tokenizer worker reads 1 MB of code in about 0.1 s off the main thread; its flag module
   must load first, or a foreign message is answered with HTML.
7. The DOCX options stand: styles in a shadow root, images as `data:` URLs, links held, fonts
   skipped and no unsandboxed frame.
8. The quick preview command never ends on a missing path, so the preview is stopped on replace
   and on quit.
9. Newer reader crates than planned: the planned versions fail `cargo deny` with ten advisories.
   The readers in use grow the binary by 1.83 MiB.
10. A Parquet read stops at its first error, since the reader repeats a failed column forever.
11. The grid keeps the chat's list library: the first chunk already holds all of it.
12. No chunk groups, which made shared chunks initial; a naming function names `pdfLibrary`,
    `docxLibrary` and the shared `viewerShared` files instead.
13. The plan's initial share is 1.2 KiB: 0.3 KiB for P4-T02, whose slot import makes the viewer
    chunks exist, and 0.9 KiB for P4-T11.
14. `.ods` error cells read as their cached value (moot now: `.ods` opens in the default app).

## Bundle

Measured as the plan cap was set: `cd app/ui && npx vite build` on
`efcf53e091b091bfa6ee697f92c8382e646734e9`, then `gzip -9` of each built file through the
standard library's `gzip.compress(data, 9)` in `python3 -I`. 0.6.1 is P4-S1's figure by the same
measure. The hard gate is the bundle step of `cargo xtask check`, 170 KiB by its own deflate
measure, which also fails any lazy chunk without a budget.

| Part | Budget | 0.6.1 | 0.7.0 |
| --- | --- | --- | --- |
| Initial JavaScript | 170 KiB, plan cap 173,194 B | 173,743 B | 173,188 B (169.1 KiB), −555 B, 6 B under the cap; 169.4 KB by the gate |
| Initial CSS | 20 KiB | 9,226 B | 9,404 B, +178 B (the syntax colour tokens) |
| `SettingsView` | 3 KiB | in the first chunk | 2,639 B |
| `ViewerView` | 6 KiB | new | 4,178 B, plus 456 B CSS |
| `viewerShared`, five files | 8 KiB | new | 5,611 B (946, 841, 612, 2,368 and 844 B), plus 335 and 706 B CSS |
| `CodeView` | 14 KiB | new | 5,926 B, plus 1,411 B CSS |
| `TableView` | 10 KiB | new | 4,813 B, plus 759 B CSS |
| `ImageView` | 4 KiB | new | 2,091 B, plus 514 B CSS |
| `PdfView` | 8 KiB | new | 4,259 B, plus 910 B CSS; its loader `library` 878 B of 2 KiB |
| `MarkdownView` | 4 KiB | new | 955 B |
| `HtmlView` | 2 KiB | new | 565 B, plus 301 B CSS |
| `NotebookView` | 6 KiB | new | 1,544 B, plus 515 B CSS |
| `DocxView` | 4 KiB | new | 2,049 B, plus 666 B CSS shared with `PptxView` |
| `PptxView` | 4 KiB | new | 1,272 B |
| `codeTokens`, the tokenizer worker | 34 KiB | new | 28,702 B |
| `pdfLibrary` | 145 KiB | new | 131,570 B |
| `docxLibrary` | 56 KiB | new | 48,186 B |
| The PDF worker, `pdf.worker.min` | 385 KiB | new | 378,377 B |
| JBIG2 decoder | 44 KiB | new | 41,678 B |
| JPEG 2000 decoder | 92 KiB | new | 89,512 B |

`ChangesView` is 1,953 B plus 847 B CSS (2,976 B in 0.6.0): its diff rows moved to
`viewerShared`. The built `index.html` loads only the initial script and stylesheet and preloads
no lazy chunk, and the gate's step passed with a budget for every lazy chunk it built.

The settings view's move freed 1,788 B in P4-T02's own build (173,736 to 171,948 B), and the slot
import added 81 B there, within its 0.3 KiB. P4-T11 measured +868 B over P4-T02's build, within
its 0.9 KiB. The other lanes, the fix waves and the visual fixes added 277 B after that. So the
whole plan is 6 B under P4-S1's cap (173,743 − 1,778 + 1,229 B); against P4-T02's own post-move
build it is 1,240 B, 11 B over 1.2 KiB, and the share after P4-T02 is 237 B over the 0.9 KiB the
plan gave P4-T11. The gate passes; the next feature in the first chunk needs room made first.

## Binary

`cargo build --release -p peroun --features tauri/custom-protocol` on
`efcf53e091b091bfa6ee697f92c8382e646734e9` with the UI build above, as P4-S1 built 0.6.1 (the
feature embeds the built interface). Only the file size was read; the binary was not run.

| Build | `target/release/peroun` | Change |
| --- | --- | --- |
| 0.6.1 (P4-S1, `main` then) | 10,722,160 B | — |
| 0.7.0 | 12,887,424 B | +2,165,264 B (+2.06 MiB) |

The growth holds the two new crates, the viewer core and the larger embedded interface (the PDF
worker, the two libraries and the decoders). The two crates' own share was not measured: no
size-by-crate tool is installed, and P4-S1's figures (+33 KB for the skeletons, +1.83 MiB with
every reader in use) included the Parquet reader, which the shipped build no longer holds. The
installer sizes on the three systems come from the release workflow (see Gates).

## Demo scenes

Fourteen new states in `app/ui/src/demo/viewers.ts`, driven by `viewerSteps.ts` and opened as a
user would (a chat link, File → Open File…, then the views' own controls), on a mocked core
(`fakeViewer.ts`) that answers the viewer, table, notebook and slide commands from
`fixtures/viewers/**`; added in `3ef0192433f14063f3cf6ff33b87c8c1245af7b7`. Each is reachable as
`demo.html?state=<id>` and checked in `app/ui/tests/demo/viewer-scenes.test.tsx` (15 tests: the
index lists every state, each scene shows its key element, no brand names).

| State | Shows |
| --- | --- |
| `viewer-code` | `src/beta.ts` from a chat link at line 17, find "retry" at "2 of 5" |
| `viewer-code-changes` | The same file against a last-commit text: +7 −5, a removed line, changed pairs |
| `viewer-diff-side` | Side by side |
| `viewer-diff-inline` | Inline, three lines of context |
| `viewer-table` | `data/orders.csv`, 1,200,000 rows while counting, sorted by `amount`, a cell selected |
| `viewer-sheet` | A two-sheet `.xlsx` with dates and the `#DIV/0!` cell selected |
| `viewer-image` | A 1600 × 900 PNG at Fit, and a transparent one at 100% in a second pane |
| `viewer-pdf` | `iota.pdf`, find "lantern" |
| `viewer-markdown` | A README with a table, a relative image, an inert remote image, a fence and a task list |
| `viewer-html` | `hostile.html` in its frame, and its source in a second pane |
| `viewer-notebook` | `zeta.ipynb`: Markdown, code, text, image, HTML, error and omitted outputs |
| `viewer-docx` | `eta.docx`'s first page |
| `viewer-pptx` | The `theta.pptx` outline with its thumbnail, notes open on slide 3 |
| `viewer-errors` | A refused file, a 2.4 GB log and an undecodable image, in three panes |

## Browser checks

On the demo dev server, headlessly in the Windows-family engine of the test browser driver, from
`lane/p4-v`, based on the merged lanes before P4-T06's last fix rounds and the fix waves; the
fixes are `52088ce9ae066d569d966375c3ab9e3a719e27b4`. One measuring function in the page checked
each state: no page scroll, `.app` fills the window, no element past its box (the viewers' header,
toolbars, find bars, summary, cell bar, status and slide cards added to the 0.6.0 set), no text
cut without an ellipsis, and the expected number of viewer sections. In `viewer-table`,
`viewer-diff-side` and `viewer-pptx` it also checked every element of the viewer against its
parent unless an ancestor scrolls it, and the viewer against its pane.

- The 14 viewer scenes plus `chat`, `live` and `settings`, in light and dark, at 1280×800,
  900×700 and 1280×1200: 102 measurements, 102 passed before the fixes and 102 after. The
  three defects below were found by eye in the shots and by a probe for controls left in the
  browser's own look, which lists none after the fix.
- No console error but the frame's own refusals (CSP and sandbox lines, expected).
- A fresh load of `chat` and of `live`: 135 and 136 requests, none outside the origin, and none
  of the viewer chunks, `SettingsView`, the tokenizer worker or the two libraries. Of the viewer
  modules only the slot and the open-file context load, with the settings slot.
- With each viewer open, no request left the origin. The engine lists 6 attempts, all from the
  sandboxed frame and all refused by its CSP before leaving: in `viewer-html` a prefetch, a link
  stylesheet, an `@import`, a remote image and a CSS `url()`; in `viewer-notebook` the HTML
  output's remote image. Script, `onload` and `onerror`, the meta refresh, a nested frame, a
  form, a beacon and `top.location` never ran or never made a request.
- The recording server (`node fixtures/viewers/recording-server.mjs 47801`) ran through every
  load: its log has 0 lines.
- A spot check in the other engine (`viewer-errors`, `viewer-image`, `viewer-html`, `viewer-pdf`,
  `viewer-table`): no page scroll and no outside request. It decodes `nu.heic`, so its pane shows
  the image where the first engine says "This image type cannot be shown here": the spec's
  "where the webview decodes them", a manual row rather than a defect.

| Finding | Scenes | Fix in `52088ce9ae066d569d966375c3ab9e3a719e27b4` |
| --- | --- | --- |
| The code viewer's toolbar, find bar, go-to field and summary buttons, and the table's sheet tabs and find bar, kept the browser's own controls | `viewer-code`, `viewer-code-changes`, `viewer-diff-side`, `viewer-sheet`, `viewer-html` (source), by eye | They take the viewers' toolbar look; fields take the PDF find field's |
| Table columns cut dates, names and the sort arrow: widths assumed 7.5 px a character against a 7.8 to 8 px advance | `viewer-table` at 900×700 and wider | 8 px a character, 17 px of padding with the border, and two characters more for a header; the 60 to 400 px clamp holds |
| Notebook stderr and error outputs showed a solid danger bar, not the spec's tint | `viewer-notebook`, both themes | The alert tint tokens |

`app/ui/tests/layout/p4-visual.test.ts` holds five tests for them, red before and green after.
After the fixes the UI tests passed, 1,129 in 288 files, with `tsc --noEmit` and
`cargo xtask check --fast` clean. Accepted as they are: in three panes at 900×700 the header's
four buttons wrap one per line; slide cards show the number alone, with "Slide 3" as the
accessible name, as P4-T18 says; the side-by-side diff shows plain text. The hostile PDF and SVG
fixtures are in no scene, and the demo runs on the dev server, as 0.6.0's did.

Shots, in `/tmp/peroun-4-shots/` (outside the repository): `before-` and `after-`
`viewer-code-light-1280x800.png`, `viewer-table-light-900x700.png` and the notebook pair, with
`after-viewer-sheet-dark-900x700.png` and the second engine's spot checks.

## Final review

Four reviews of the merged lanes on `lane/p4-int` (`c7317a83d8f5f05ac4fbafa2d3a39b6052c9ee74`,
the full check passing there with 1,073 tests): the Rust core, the two reader crates, the UI, and
a security sweep across all of them. Each finding with a test file was measured with a scratch
probe outside the repository; no app binary ran.

| Area | Verdict | Findings |
| --- | --- | --- |
| Core | Not ready: 1 Important, 4 Minor | An `.xlsx` with cells at `A1` and `XFD1048576` and no or a lying dimension opened as 16 billion padded cells; table and document reads reopened the granted path unchecked; the quick preview ran on the main thread; network-share paths had two forms on Windows; a ZIP detection called a table could be refused by the reader's name switch |
| Reader crates | Not ready: 5 Critical, 3 Important | Parquet: one row of a repeated column unbounded, the page bound multiplied by the columns, the footer re-read per row group; `.xlsb` shared strings re-decoding a stale buffer; two ways the `.ods` pre-scan lost track of the reader; the `.xlsx` sheet box unbounded; shared strings held whole with no count bound. The document crate held up |
| UI | Not ready: 5 Important, 4 Minor | A turn end reloaded hidden viewers; the PDF view mounted every page at once; table find missed the first cell; table and PDF find had no button; DOCX pages, slides and Markdown could not scroll by keyboard in one engine; a dead table id, PDF find keys, opening the same line again, and a silent default-app failure |
| Security | Not ready: 4 Important, 3 Minor | Markdown images loaded all at once without a bound, and the burst evicted tabs' ids; a notebook cell could mount 100,000 frames; DOCX unpacked in the webview with no archive bound; readers outside the core's read path opened by path, not as regular files; `viewer_open` resolved a path before refusing it; shared strings again |

The controller's rulings, in three rounds of fix waves of three lanes each (tables, core, UI):

- **Round 1.** `.xlsb` and `.ods` open in the default app, as `.xls` does; the `.xlsx` box is
  bounded, its pages budgeted and its shared strings counted first; detection and the reader
  agree; Parquet row groups are bounded and the footer read once; readers open regular files
  and keep them in their root; DOCX bytes pass an archive check before the webview unpacks them;
  the UI findings and the Markdown image queue; the quick preview off the main thread, one path
  form on Windows, and no resolving before the access rule.
- **Round 2.** Tables were not ready: repeated values had to be bounded per row group, not per
  column (Critical), sorted sheet pages kept the budget, and the handle had to be the path's own
  file. The core was not ready: a DOCX tab reloaded unchecked bytes once its file read as a PDF
  or image ZIP. The UI was not ready only because no lane kept a tab's own id from eviction.
- **Round 3.** Tables were not ready again: the reader library still built Parquet rows and
  pages without a bound Peroun could set (Critical, the fourth round of new cases); see
  [Parquet](#parquet). The core was not ready: a small DOCX whose end record under-counts its
  entries unpacked 200 MiB of XML in the webview. The UI was ready.

Results:

- **Tables**: `c5c5f142e5423dc6209904e56ffbd76936aea4b6` to
  `c70fde9e352fefc96afbbcc1ff64daa99deae34b`, eleven commits, merged at
  `1fb38907193f1007cf90aea4753e33f9d19ef910`. Ready after round 3, with two Minors: a
  wall-clock bound in one sheet test that a fresh link of the feature build can pass, and
  `cargo deny` checking default features only.
- **Core**: `831be1e45f55e6c320a6896d11a4d039acef9696` to
  `5cbbfee6f75894709034b48a85b940c131e0a0ec`, fifteen commits, merged at
  `3d88bf43371805549ad860078479ec55c3ff98c8`. Ready after round 3, with two Nits: the
  webview's ZIP reader folds `.` and `..` in names where the core's does not (no effect on the
  bound), and the page-load hook's wiring has no test.
- **UI**: `a5a6f064fa0d1dcb8d11f7d0767a1ace823dfa6d` to
  `12df5e221785553ee3a20e15d7995b55f265568f`, fifteen commits, merged at
  `9d58cc05ed444129b6bcce815f6a42e093aea6b7`. Ready after round 2, with two Minors on crafted
  PDFs only: pages taller than about 1.3 million px stall the scroll window, and the window move
  during inertial scrolling is unchecked in a real webview.
- The visual lane merged last, at `efcf53e091b091bfa6ee697f92c8382e646734e9`. The spec records
  every ruling under "Amendments from the final review", 1 to 11.

Blind assertions changed only where a ruling changed what they pin: the `.ods` and `.xlsb` tests
now expect "not supported"; `viewer_kinds` gives `other` for `.ods`, a binary workbook ZIP and the
Parquet fixtures; the Parquet test files run only with the `parquet` feature; table find starts
with no cell; four PDF tests follow the mounted-page window; and the PDF toolbar's End key lands
on the new Find button.

## Parquet

The architectural ruling of round 3: 0.7.0 does not read Parquet. Four review rounds each found
new ways for a file of a few kilobytes to make the reader library build rows or pages of
gigabytes (repeated values that copy one dictionary entry, deep nesting, many small row groups
in one page, then row building itself). Peroun's checks run outside that row building and could
not bound it. Before the ruling, P4-T06's lane had already bounded decompressed GZIP and ZSTD
pages (`adb8a2c6df79b22f67f9f856e2f256c3d937f732`: a 16 KB file rose 5 and 4 MiB instead of 517
and 549 MiB) and turned off the old LZ4 frame fallback, which could not be bounded.

- A `.parquet` file, or any file with the Parquet magic, is `other`: the view offers the default
  app, as for `.xls`, `.xlsb` and `.ods`; `Table::open` answers "not supported".
- The reader and its tests stay behind the `peroun-tables` feature `parquet`, off by default
  (`91224cd0a2b3551c948a71cdef1896ced853d945`). The shipped build, `THIRD_PARTY_NOTICES.md` and
  `cargo deny` (now `all-features = false`) hold no Parquet crate; the default build runs 54
  table tests and the feature build 104.
- Cost: Parquet files, which agents read often, are not shown in Peroun.
- Plan 4b reads Parquet, `.xls`, `.xlsb` and `.ods` in a separate reader process with an OS
  memory limit (P4-T20, spec amendment 7).

## Gates

Run on `lane/p4-int` at `efcf53e091b091bfa6ee697f92c8382e646734e9`, after every lane, the
three fix waves and the visual check had merged.

| Check | Result |
| --- | --- |
| `cargo xtask check` on macOS | Pass in 295.8 s: 1,067 Rust tests run, 1,067 passed, 44 skipped; UI 1,155 tests in 303 files; sidecar 272 in 40 |
| Line coverage, macOS | `peroun-cli` 97.9%, `peroun-docs` 92.2%, `peroun-git` 92.5%, `peroun-index` 95.8%, `peroun-paths` 98.0%, `peroun-pty` 96.2%, `peroun-secrets` 91.9%, `peroun-tables` 88.7%, `app/src-tauri` 82.7%, `app/ui` 93.9%, sidecar 98.0%; `xtask` 44.0%, reported, not gated |
| `cargo xtask windows-check` (x86_64-pc-windows-gnu) | Pass; the log gives no total, the cached build took 2.4 s |
| `cargo xtask linux` (a Linux container) | Pass in 556.7 s: 1,066 tests run, 1,066 passed, 44 skipped (one test fewer than on macOS); `app/src-tauri` 82.8%, `peroun-tables` 88.6% |
| CI on macOS, Windows and Linux | `ci/p4-int-efcf53e`: Linux passed; Windows failed the `..` refusal on a verbatim path (fixed in the core and its test) and macOS timed out two UI tests under coverage (wait limits raised). Later runs found one more Linux timing race in a code-viewer test (fixed). `ci/p4-int-90f312f` passes on all three. |
| Release workflow publishes "Peroun 0.7.0", with the installer sizes | Published with 9 files: aarch64 dmg 8,532,736 B, x64 dmg 9,063,648 B, setup.exe 6,848,338 B, msi 9,846,784 B, portable zip 9,848,061 B, deb 11,264,608 B, rpm 11,267,073 B, AppImage 88,963,576 B. |
| Bundle | Pass: 173,188 B initial, 6 B under the plan cap; 169.4 KB by the gate's measure (see [Bundle](#bundle)) |
| Product-name sweep of `app/ui/src`, `sidecar/src` and `app/src-tauri/src` | Pass: 6 hits, all identifiers, none added since 0.6.1 |
| `cargo xtask check --fast` on this record | Pass |

Earlier, the full check passed on the merged lanes at `c7317a83d8f5f05ac4fbafa2d3a39b6052c9ee74`
(1,073 tests; `peroun-tables` 87.8%, `peroun-docs` 90.6%, `app/src-tauri` 82.4%). On
`lane/p4-0` the macOS check failed only on 'no data' coverage for the two skeleton crates, as
expected before their lanes merged, and the first Linux run filled the container disk; the rerun
passed all 891 tests. A Windows coverage run on `main` timed out one noisy git test; its
harness got a 120 s limit with the assertion unchanged.

## Manual checks added

A "Viewers (0.7.0)" list for [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md), in
that file's form, for macOS, Windows and Linux in a release build: a chat file link at its line,
⌘-click or Ctrl-click, and the setting off; each fixture kind, with Parquet and the legacy
spreadsheets offering the default app; a file the agent edits reloading with its changes; the
diff modes; sort and find in a large CSV; zoom in an image and a PDF, with PDF page jump and
find; the hostile HTML fixture in the system's own webview with the recording server; the quick
preview on macOS; File → Open File… and ⌘O or Ctrl+O; the system's screen reader on the grid and
the code view; TIFF and HEIC per system; a PDF of more than 15,000 pages scrolled with momentum;
256 viewer tabs and a UI reload; and About Peroun shows 0.7.0. The window-dependent rows of the
probe (the sandboxed frame, the PDF worker and decoders, raw bytes, the image types, the
tokenizer worker and the live quick preview) were already in the file, under "Viewer webview
probe". The steps for the four that matter most are under [Open: maintainer](#open-maintainer).

## Known limits

- The code viewer's changes compare with the last commit, not with the session's start.
- Viewer tabs do not survive a restart, nor a UI reload.
- HTML shows without its relative files (stylesheets, scripts, images) and starts at its top on
  each reload, since a sandboxed frame does not expose its scroll.
- PDF shows without the character maps Peroun does not ship, and with approximate CMYK colours.
  PDF find reads the page texts one by one through the whole document. A crafted PDF with pages
  taller than about 1.3 million px stalls the scroll window, and pages past 8 million px cannot
  be reached.
- Legacy `.xls`, `.xlsb` and `.ods` files, and `.xlsx` sheets past 10,000,000 cells, or whose
  non-empty cells span a box past it (`A1` and `Z500000` span 13,000,000), open in the default
  app. So do `.xlsx` files with more than 2,000,000 shared strings or 512 MiB of their text.
- `.parquet` files are not read in 0.7.0 and open in the default app, since the reader library
  builds rows without a bound Peroun can set (Plan 4b reads Parquet, `.xls`, `.xlsb` and `.ods`
  in a separate reader process with an OS memory limit).
- In a build with the `parquet` feature: row groups past their bounds are refused, honest ones
  too (more than 4,194,304 list values in a group, or the largest page and dictionary of every
  column past 256 MiB together); old-writer LZ4 frames read as unreadable; and an open `.parquet`
  rewritten in place with its length and modified time kept is not detected.
- On Windows a granted table file is checked by its path only: the standard library gives no
  stable file identity there.
- TIFF and HEIC show only where the webview decodes them.
- Slides are a text outline with notes outside macOS, where the quick preview shows them; slide
  cards show their number, with "Slide N" as their accessible name.
- No filters or SQL on tables. The side-by-side diff shows plain text, without syntax colours.
- At most 256 file ids are open; when tabs hold all of them, a new open says "Too many files are
  open; close some tabs". An id a tab has not read yet can still be evicted.
- Markdown images load four at a time, at most 64 and 64 MiB a document, one fetch per file;
  past that an image shows its alt text. A notebook cell mounts at most 20 HTML output frames and
  shows one "N outputs omitted" line for the rest.
- A DOCX is refused past 10,000 entries, 256 MiB unpacked, 32 MiB of XML a part or 64 MiB of XML
  in all, or when its archive could be listed two ways. A file whose kind changed since it was
  opened answers "The file changed; open it again".
- The quick preview's quit hook and the page-load hook that frees ids are registered at run time
  and are covered by reading the framework's source, not by a test.
- In three panes at 900×700 the viewer header's buttons wrap one per line.
- The initial chunk is 6 B under the plan's cap; the next feature in it needs room made first.

## Follow-ups

One line each, from the reviews, the lanes and the gates; P4-T20 holds the Plan 4b scope.

- Read Parquet, `.xls`, `.xlsb` and `.ods` in a separate reader process with an OS memory limit
  (Plan 4b); until then, keep the feature build's code from drifting.
- Run `cargo deny` a second time with `--features peroun-tables/parquet`, since the main run now
  checks default features only (tables re-review 3, Minor 2).
- Time only `Table::open` in `sheets::ods_repeat_bomb_is_refused`, or loosen its wall-clock bound
  off Linux: a fresh link of the feature build ran it in 13.4 s once (tables re-review 3, Minor 1).
- Start the Open File… dialog in the focused session's folder; it needs a folder argument
  through the frozen `api.ts` (P4-T03, Minor 3).
- Fold `.`, `..` and empty segments in DOCX part names before the duplicate check, as the
  webview's ZIP reader does (core re-review 3, Nit 1).
- Test the runtime plugin wiring of the quick preview's quit hook and the page-load hook with
  the framework's mock runtime, which needs a manifest change.
- Make the PDF scroll window include the page it centres on, and cap the fit scale, so very tall
  pages stay reachable (UI re-review 2, Minor 1).
- Bound PDF find on a hostile many-page file; it reads every page's text in turn.
- Key notebook images by reload as Markdown files do, so a reload during a fetch cannot show the
  old bytes.
- Drop the `TableFormat` values `xlsb`, `ods` and `parquet`, which are never sent now, at the
  next interface change; the UI's header labels for them are unreachable.
- Open `peroun_docs::read_slides(path)` as a regular file too, or remove it: the app reads decks
  from an opened handle and no longer calls it.
- Check a Windows file's identity once the standard library has a stable way.
- Put the hostile PDF and SVG fixtures in a demo scene, and confirm on the production build in
  the app that a fresh start requests none of the viewer chunks (the browser check read the dev
  server).
- Give the viewer header a narrower layout for three panes at 900×700.
- Syntax colours in the side-by-side diff, if the budget allows.
- Measure the two reader crates' share of the binary with a size-by-crate tool.

## Open: maintainer

None of these has been done; each needs a person at a real desktop with a release build of 0.7.0.

1. **The hostile HTML fixture in the system's own webview**, on each system. Start the
   recording server, `node fixtures/viewers/recording-server.mjs 47801 /tmp/peroun-rec.log`,
   open `fixtures/viewers/hostile.html` with File → Open File…, then `zeta.ipynb`. The paragraph
   is styled and the `data:` image shows; Peroun does not navigate; press Source and back. Stop
   the server: `/tmp/peroun-rec.log` is empty.
2. **The quick preview on macOS.** Open `eta.docx`, press Quick preview in the header, then ⌘Y on
   `iota.pdf`: the second preview replaces the first. Quit Peroun with a preview open: the panel
   closes, and `pgrep qlmanage` prints nothing.
3. **The system's screen reader** (⌘F5 on macOS, Ctrl+Win+Enter on Windows, Super+Alt+S on
   Linux where available). Open `fixtures/viewers/alpha.csv` and move through the grid with the
   arrow keys: each cell is read with its row and column, and the cell bar with its value. Open
   a code file, press ⌘F or Ctrl+F, type a word and press Enter: the match count is read.
4. **A large CSV on each system.** Make one with 1,500,000 rows, from a terminal in a scratch
   folder:

   ```sh
   node -e "let s='id,city,amount\n';for(let i=0;i<1500000;i++)s+=i+',c'+(i%97)+','+(Math.random()*1000).toFixed(2)+'\n';require('fs').writeFileSync('big.csv',s)"
   ```

   Open `big.csv` with ⌘O or Ctrl+O: the status counts rows while the first page shows; sort by
   `amount` both ways; find `c42` forwards and back; the window stays responsive throughout.
