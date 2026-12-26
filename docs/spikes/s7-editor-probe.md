# Spike S7: editor probe (P5-S1)

- Date: 2026-12-26. Machine: macOS 26.7.3 (25G342), arm64; system WebKit 21624.5.1.11.3, which
  the app's webview (`wry` 0.58.2, `tauri` 2.13.1, `tauri-runtime-wry` 2.14.0) uses. Rust
  1.100.1; Node.js 26.7.0; git 2.54.0 (Apple Git-157); Vite 8.4.5; Vitest 5.1.2 with jsdom
  26.1.0; React 19.3.1.
- Test browser driver: Playwright 1.66.1 from a script under `spike/p5/node/`, headless only:
  Chromium (Chrome Headless Shell, revision 1260, the family of the Windows webview) and WebKit
  (Playwright's build 2413, the family of the Linux webview).
- Linux container: Docker 29.7.2 client, 29.5.2 engine, in a Colima VM (aarch64).
- Owner rule, binding during the probe: the active window stays where it is. No app window was
  opened (no `cargo tauri dev`, no launched build), no visible browser, no `open -a`. Every
  webview check ran headless; the checks that need the real app window are P2-T16 rows. No app
  binary ran; M3 read file sizes only.
- Network: none beyond `127.0.0.1`, except package downloads (npm, crates, the language servers
  into `/tmp`).
- Content: synthetic only, from the scripts in `fixtures/editor/README.md`.
- Scratch (ignored by git): `spike/p5/` holds a scratch worktree `spike/p5/scratch` on the local
  branch `scratch/p5-s1` (the M1 import graph and the M3 crates), the size script
  `measure.mjs`, the driver install (`node/`) and the probe pages.

## Measurements

### M1: chunks and room

The scratch branch applies P5-T02's planned import graph to 0.7.0's sources: the three chat parts
lazy, each in `Suspense` with its one-line fallback; `editor/{library,editorApi,dirty,types}.ts`,
`editor/EditorView.tsx` (loading `./library` and `./lsp/editorLanguage` by `import()`, importing
`viewer/code/changes/model.ts`, `viewer/code/lines.tsx` and `changes/HunkView.tsx`),
`editor/lsp/{editorLanguage.ts,LanguageSettingsSlot.tsx,LanguageSettings.tsx}`, the explorer,
search and quick open slots and views (each view importing `editor/editorApi.ts`; the explorer
also `viewer/viewerApi.ts` and `changes/visible.tsx`, search `changes/visible.tsx`),
`ChangesView` importing `editor/editorApi.ts`, a lazy `workspace/UnsavedDialog.tsx`, the two
activity views and `files` icon, `Shell`'s kept views, `showView` and `onView`, the viewer's edit
mode, the two initial wrappers in `api.ts`, `Workspace` following `dirty.ts`, and the chunk-naming
rules of P5-T02 in `vite.config.ts`. The library file re-exports what the editor tasks name from
the six packages at the M2 versions. Sizes are `zlib` gzip level 9 of the files on disk (the
size script reproduces the spec's 173,188 B for 0.7.0 exactly). "Initial" is what `index.html`
references, as the gate reads it.

| Build | Initial JS | Change |
| --- | --- | --- |
| 0.7.0 (`fe7d7de`, whose UI sources equal `v0.7.0`) | 173,188 B | — |
| the three chat parts lazy | 171,212 B | −1,976 B (spec: −2,013 B; at least 1,792 B needed) |
| and P5-T02's placeholders | 171,818 B | +606 B (guidance 0.4 KiB, 410 B) |

The placeholders' 606 B: `Workspace` (three slots, the dialog's `lazy`, the shown view, the
registry's subscription) 401 B, `Shell` 136 B, the icon 38 B, `ActivityBar` 17 B, the rest
(wrappers, `kinds.ts`) 14 B. The registry costs only what the first chunk calls (71 B here); the
rest of `dirty.ts` is tree-shaken until P5-T10 uses it.

New and changed chunks (bytes, gzip -9):

| Chunk | Size | Budget |
| --- | --- | --- |
| `QueueList` | 1,018 | 2 KiB |
| `QuestionCard` | 969 | 2 KiB |
| `DiffView` | 1,183 | 3 KiB |
| `wordDiff` | 390 | 2 KiB |
| `editorLibrary` | 118,719 | 118 KiB (120,832 B) |
| `editorShared` (two files: the change model and line parts 1,624, the lazy wrappers 128) | 1,752 | 6 KiB |
| `EditorView` | 435 | 16 KiB |
| `editorLanguage` | 128 | 7 KiB |
| `ExplorerPanel` | 217 | 6 KiB |
| `SearchPanel` | 197 | 5 KiB |
| `QuickOpen` | 169 | 3 KiB |
| `LanguageSettings` | 169 | 3 KiB |
| `UnsavedDialog` | 66 | 2 KiB |
| `viewerApi` (new: `viewer/viewerApi.ts` leaves the `ViewerView` chunk once `ExplorerPanel` imports it) | 548 | none: ruling 2 |
| `CodeView` (was 5,931: the change model and line parts moved to `editorShared`) | 4,811 | 14 KiB |
| `ChangesView` | 1,984 | 16 KiB |
| `ViewerView` (was 4,199) | 3,969 | 6 KiB |
| `SettingsView` (was 2,645) | 2,785 | 3 KiB |

`editorLibrary` holds `@codemirror/language`, `@lezer/common`, `@lezer/highlight`, `@lezer/lr`,
`@codemirror/streamparser`, `style-mod`, `w3c-keyname`, `crelt` and `@marijn/find-cluster-break`
besides the six packages. With every name `library.ts` re-exports it is 115.9 KiB, 2.1 KiB under
its budget; the spec's 112.3 KiB bundled fewer names.

Every emitted JavaScript file of the build with the placeholders:

| File | Gzip -9 (B) | Loads |
| --- | --- | --- |
| `pdf.worker.min-[hash].mjs` | 378377 | lazy |
| `index-[hash].js` | 171818 | initial |
| `pdfLibrary-[hash].js` | 131570 | lazy |
| `editorLibrary-[hash].js` | 118719 | lazy |
| `pdf-decoders/openjpeg_nowasm_fallback.js` | 89512 | lazy |
| `xterm-[hash].js` | 81495 | lazy |
| `docxLibrary-[hash].js` | 48186 | lazy |
| `pdf-decoders/jbig2_nowasm_fallback.js` | 41678 | lazy |
| `codeTokens-[hash].js` | 28702 | lazy |
| `ExtensionsView-[hash].js` | 19526 | lazy |
| `CodeView-[hash].js` | 4812 | lazy |
| `TableView-[hash].js` | 4802 | lazy |
| `PdfView-[hash].js` | 4273 | lazy |
| `ViewerView-[hash].js` | 3964 | lazy |
| `SettingsView-[hash].js` | 2785 | lazy |
| `viewerShared-[hash].js` | 2382 | lazy |
| `NewSessionDialog-[hash].js` | 2224 | lazy |
| `ProfileForm-[hash].js` | 2136 | lazy |
| `ImageView-[hash].js` | 2106 | lazy |
| `DocxView-[hash].js` | 2053 | lazy |
| `ChangesView-[hash].js` | 1987 | lazy |
| `TasksPanel-[hash].js` | 1969 | lazy |
| `SessionMenu-[hash].js` | 1812 | lazy |
| `editorShared-[hash].js` | 1624 | lazy |
| `NotebookView-[hash].js` | 1561 | lazy |
| `attaching-[hash].js` | 1555 | lazy |
| `dropping-[hash].js` | 1410 | lazy |
| `PptxView-[hash].js` | 1272 | lazy |
| `DiffView-[hash].js` | 1183 | lazy |
| `QueueList-[hash].js` | 1017 | lazy |
| `TranscriptView-[hash].js` | 985 | lazy |
| `MarkdownView-[hash].js` | 968 | lazy |
| `QuestionCard-[hash].js` | 967 | lazy |
| `viewerShared-[hash].js` | 944 | lazy |
| `library-[hash].js` | 877 | lazy |
| `viewerShared-[hash].js` | 848 | lazy |
| `viewerShared-[hash].js` | 842 | lazy |
| `closedTabs-[hash].js` | 709 | lazy |
| `terminalAttach-[hash].js` | 695 | lazy |
| `sessionMeta-[hash].js` | 685 | lazy |
| `viewerShared-[hash].js` | 610 | lazy |
| `HtmlView-[hash].js` | 581 | lazy |
| `viewerApi-[hash].js` | 548 | lazy |
| `ImagePreview-[hash].js` | 495 | lazy |
| `addon-fit-DIOBYJe3.js` | 494 | lazy |
| `EditorView-[hash].js` | 435 | lazy |
| `wordDiff-[hash].js` | 390 | lazy |
| `field-[hash].js` | 282 | lazy |
| `ExplorerPanel-[hash].js` | 217 | lazy |
| `SearchPanel-[hash].js` | 197 | lazy |
| `LanguageSettings-[hash].js` | 169 | lazy |
| `QuickOpen-[hash].js` | 169 | lazy |
| `dist-js-DiHr4VS-.js` | 161 | lazy |
| `editorLanguage-[hash].js` | 128 | lazy |
| `editorShared-[hash].js` | 128 | lazy |
| `UnsavedDialog-[hash].js` | 66 | lazy |

### M2: library versions

The newest release at least 14 days old on 2026-12-26 (released on or before 2026-12-12), from
the registry's `time` field; all MIT.

| Package | Pin | Released | Newest | Note |
| --- | --- | --- | --- | --- |
| `@codemirror/state` | 6.7.6 | 2026-09-22 | 6.7.6 | |
| `@codemirror/view` | 6.44.3 | 2026-12-10 | 6.44.5 (2026-12-24) | 6.44.4 (2026-12-22) may be taken from 2027-01-05 |
| `@codemirror/commands` | 6.11.2 | 2026-11-25 | 6.11.2 | |
| `@codemirror/search` | 6.7.3 | 2026-11-25 | 6.7.3 | |
| `@codemirror/autocomplete` | 6.20.4 | 2026-10-19 | 6.20.4 | |
| `@codemirror/lint` | 6.9.8 | 2026-11-13 | 6.9.8 | |
| `@codemirror/language` (pulled) | 6.13.1 | 2026-10-07 | 6.13.1 | |
| `@codemirror/streamparser` (pulled, not in the spec's list) | 6.0.0 | 2026-10-07 | 6.0.0 | by `@codemirror/language` |
| `@lezer/common` (pulled) | 1.5.7 | 2026-11-25 | 1.5.7 | |
| `@lezer/highlight` (pulled) | 1.2.5 | 2026-09-28 | 1.2.5 | |
| `@lezer/lr` (pulled, not in the spec's list) | 1.4.13 | 2026-11-25 | 1.4.14 (2026-12-14) | `^1.0.0` resolves to 1.4.14, 12 days old: ruling 3 |
| `style-mod` (pulled) | 4.1.5 | 2026-11-17 | 4.1.5 | |
| `w3c-keyname` (pulled) | 2.2.8 | 2023-06-07 | 2.2.8 | |
| `crelt` (pulled) | 1.0.7 | 2026-06-27 | 1.0.7 | |
| `@marijn/find-cluster-break` (pulled) | 1.0.4 | 2026-08-21 | 1.0.4 | |

The chosen set at these versions, as bundled in M1: 118,719 B (115.9 KiB) for everything the
library file re-exports. The 118 KiB budget holds, with 2.1 KiB to spare; ruling 4.

A transitive pin holds through the lock alone: `npm install -E @lezer/lr@1.4.13 -w app/ui`, then
`npm uninstall @lezer/lr -w app/ui`, leaves `node_modules/@lezer/lr` at 1.4.13 in
`package-lock.json` and no direct dependency (checked on the scratch branch).

### M3: binary growth

`cargo build --release -p peroun --features tauri/custom-protocol` on the scratch branch (Rust
sources as `fe7d7de`, which equal 0.7.0's, and the M1 interface build embedded in both), first as
is, then with `crates/peroun-edit` (`sha2` 0.10, `tempfile` 3 as a normal dependency, `peroun-git`
by path; a hash and a temporary-file replace) and `crates/peroun-lsp` (`serde`, `serde_json` with
`raw_value`, `url` 2; `process-wrap` 11.1.0 without default features, with `std` and
`job-object` on Windows and `std` and `process-group` on Unix; a borrowed-raw-value decode, a file
URI and a grouped spawn), both by path in the app and `peroun-lsp` in `xtask`, every function kept
alive by `std::hint::black_box` in `run()`. Only file sizes were read.

| Build | `target/release/peroun` | Change |
| --- | --- | --- |
| as 0.7.0 | 13,003,008 B | — |
| with both crates | 13,052,688 B | +49,680 B (+48.5 KiB) |

The 0.7.0 release measured 12,887,424 B; the difference is the larger embedded interface of M1.
New lock entries: `peroun-edit`, `peroun-lsp`, `process-wrap` 11.1.0 (2026-12-09, Apache-2.0 OR
MIT), `nix` 0.32.0 (2026-11-14, MIT, by `process-wrap`'s `std` feature; 0.28, 0.29 and 0.30 are
already in the lock) and, for Windows only, `windows` 0.101.0 with `windows-collections`,
`-core`, `-future`, `-implement`, `-interface`, `-numerics`, `-reference`, `-result`,
`-strings`, `-threading` and `-time` 0.101.0 (2026-11-30, MIT OR Apache-2.0). `sha2` 0.10.9,
`tempfile` 3.27.0, `url` 2.5.9, `serde_json` 1.0.157 and `indexmap` 2.15.0 were in the lock
already. `cargo deny check`: advisories, bans, licences and sources ok.
