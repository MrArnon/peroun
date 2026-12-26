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
  branch `scratch/p5-s1` (the M1 import graph, the M3 crates, the E1 probe test and the E2 probe
  page), the size script `measure.mjs`, the driver install and its scripts (`node/`), the save
  program (`e5/`), the language-server clients (`lsp-client.mjs` for the fake server,
  `lsp-real.mjs` and `lsp-runs.mjs` for installed ones), the `git grep` timer (`e8.mjs`) and the
  Linux container's copy of them (`linux/`). Servers, samples and repositories lived in `/tmp`.
- Language servers: `basedpyright` 1.40.2, `typescript-language-server` 6.1.0 with `typescript`
  6.0.3, `vscode-langservers-extracted` 4.10.0, `csharp-ls` 0.16.0 on .NET SDK 8.0.424,
  `rust-analyzer` 1.100.1 (the `rustup` component), `clangd` (Apple 21.0.0 on macOS; Debian
  14.0.6 in the container). Docker images: `peroun-linux` (Debian 12, git 2.39.5, Node.js
  24.24.0) and `peroun-windows-check`.

## Rulings

Each ruling names the documents it changes; the spec lists them under "Amendments from P5-S1".

1. **M1: the moves stand; the cap is the moves' result plus 1,536 B.** The three chat parts free
   1,976 B (at least 1,792 B needed), to 171,212 B; the placeholders then add 606 B, over the
   0.4 KiB guidance, mostly the three slots in `Workspace` (401 B) and `Shell` (136 B). The
   shares stay guidance and become 0.6 KiB for P5-T02 and 0.9 KiB for P5-T10; the binding cap is
   P5-T02's measured moves result plus 1,536 B (172,748 B in this build, 172,711 B in the
   spec's). Changes the spec (Constraints), the plan (Global Constraints), P5-T02 and P5-T10.
2. **M1: `viewer/viewerApi.ts` is named `viewerShared`.** Once `ExplorerPanel` imports it, the
   bundler splits it from `ViewerView` into a lazy chunk of its own (548 B) that no budget names.
   `SHARED_VIEWER` in `vite.config.ts` gains `viewer/viewerApi.ts`, so it counts under the
   `viewerShared` budget (6,181 B of 8 KiB with it). The other planned names hold: `editorLibrary`
   by `@codemirror/view`, `editorShared` (two files, 1,752 B of 6 KiB), and `editorLanguage`,
   `EditorView`, the slots' views and `UnsavedDialog` by the bundler's own rule. Changes the spec
   (Constraints) and P5-T02.
3. **M2: the pins.** `@codemirror/state` 6.7.6, `view` 6.44.3, `commands` 6.11.2, `search` 6.7.3,
   `autocomplete` 6.20.4, `lint` 6.9.8; pulled: `@codemirror/language` 6.13.1,
   `@codemirror/streamparser` 6.0.0, `@lezer/common` 1.5.7, `@lezer/highlight` 1.2.5,
   `@lezer/lr` 1.4.13, `style-mod` 4.1.5, `w3c-keyname` 2.2.8, `crelt` 1.0.7,
   `@marijn/find-cluster-break` 1.0.4. `@codemirror/streamparser` and `@lezer/lr` (both MIT) join
   the pulled list. `@lezer/lr` resolves to 1.4.14 (12 days old), so P5-T02 pins 1.4.13 in the lock
   (`npm install -E @lezer/lr@1.4.13 -w app/ui`, then `npm uninstall @lezer/lr -w app/ui`) if it
   starts before 2026-12-28; `@codemirror/view` stays at 6.44.3 until 2027-01-05. Changes the spec
   (Constraints) and P5-T02.
4. **M2: the `editorLibrary` budget of 118 KiB stands.** The set at these versions, with every name
   the editor tasks use, is 115.9 KiB. No change.
5. **M3: the crates.** `process-wrap` 11.1.0 without default features: `std` and `job-object` on
   Windows, `std` and `process-group` on Unix (ruling 10). New in the lock: `process-wrap`,
   `nix` 0.32.0 and the `windows` 0.101.0 family (twelve crates, Windows only); `cargo deny`
   passes. The release binary grows by 49,680 B (48.5 KiB; 33,088 B without the Unix group).
   Changes the spec (Constraints) and P5-T02.
6. **E1: one test helper, and no layout in tests.** P5-T02 adds `app/ui/tests/helpers/editor.ts`:
   `stubLayout()` (gives `Range` empty `getClientRects` and a zero `getBoundingClientRect`, without
   which the library throws from its measure cycle), `key(view, name, mods)` (a `keydown` through
   `runScopeHandlers`; the test DOM's empty `navigator.platform` makes the library read `Mod` as
   Ctrl), and `awaitLibrary()` (resolves when `./library` has loaded). Tests read decorations,
   gutter markers, widgets, panels and the completion list from the DOM, change text with
   `dispatch`, and call hover, go to definition and anything positional through the functions
   behind them, never by pointer or coordinates; only the first screen of a document is in the
   DOM. Changes P5-T02, P5-T08 and P5-T09.
7. **E2: lines up to 1,000,000 characters are edited.** The library draws only a window of a long
   line, so no length stalled either engine (10 MiB in one line: first paint under 25 ms, no frame
   over 20 ms, wrapped or not). `MAX_EDIT_LINE_CHARS` becomes 1,000,000: it now guards Peroun's
   own per-line work (word changes, find marks), which no row measured past that. Changes the spec
   (Editing; decision 49) and P5-T08.
8. **E3: tokens as P5-T08 has them.** Whole-document decorations at 50,000 lines take 15 ms and
   the viewport's 0.1 ms; mapping keeps tokens in place between answers. The test DOM holds only
   the first screen whatever the plugin builds, so `tokens_build_only_for_the_viewport` reads the
   plugin's decoration set, not the DOM. Changes P5-T08.
9. **E4: the editor drops these bindings.** `Mod-i` (P5-T09's hover), `Mod-g` off macOS (P5-T08's
   go to line), `Mod-Alt-g` (AltGr), and on macOS `Alt-i` and `` Alt-` `` (dead keys) and
   `Shift-Alt-m` (types Â). `Mod-l` is not a library binding anywhere, so dropping it changes
   nothing and the test stands. On macOS the Tab focus key is Escape, then Tab, and the toolbar
   says so. Changes P5-T08.
10. **E6: a process group on Unix, through `process-wrap`.** No real server left a child behind,
    but a child that ignores its input (the fake's) outlives a killed or abandoned server on macOS
    and Linux, and only a group kill ends it. Each server starts as its own group's leader and a
    stop ends with a kill of the group; no `unsafe` in Peroun's code. Changes the spec (Language
    servers, Stopping; Constraints) and P5-T06.
11. **E7: the client also pulls diagnostics.** `csharp-ls` 0.16.0 (the newest on SDK 8) only
    answers `textDocument/diagnostic`, empty until its project has loaded, and sends no refresh;
    `rust-analyzer` with P5-T17's `checkOnSave: false` publishes nothing and gives its own
    diagnostics only on request.
    For a server whose capabilities hold `diagnosticProvider`, the client pulls a document's
    diagnostics after `didOpen`, after each `didChange` (on the push events' coalescing clock),
    on `workspace/diagnostic/refresh` and once when the server's last work-done progress ends,
    and sends the answer as the same `Diagnostics` event; it declares
    `textDocument.diagnostic` and `workspace.diagnostics.refreshSupport`. A standard request, so
    the cheap rule's "no custom request" holds. Changes the spec (Language servers) and P5-T06; the
    C# and Rust tasks get the records.
12. **E7: document URIs come from canonical paths.** A server that loaded `/private/tmp/x` lost
    `/tmp/x`. The core builds every `file:` URI from the canonical path of the granted file and
    of the root. Changes P5-T07.
13. **E8: `-o` gives match texts, not columns.** After the first match on a line git's `--column`
    with `-o` is wrong (git 2.54.0 and 2.39.5). For a regular expression the core takes the first
    match's column from `--column` and places each later `-o` text by a forward byte search from
    the end of the previous match, checking word bounds under "Whole word". Changes P5-T04.
14. **E10: Quit on macOS becomes a plain item.** The predefined Quit (⌘Q, the app menu) sends
    `terminate:`, which `tao` ends with `RunEvent::Exit` only, so the guard could never hold it.
    P5-T10's menu replaces it with a plain item `quit` ("Quit Peroun", ⌘Q) that calls
    `app.exit(0)`, so every quit Peroun offers reaches `ExitRequested`; the Dock's Quit and logging
    out still send `terminate:` and are a known limit (a P2-T16 row). The page-load hook resets the
    count on `PageLoadEvent::Started` only. The mock runtime cannot run `app.exit`
    (`request_exit` is `unimplemented!()`), so P5-T10 tests the guard's decisions on `GuardState`
    and the window close through the mock's `close()`. Changes the spec (Editing, close and quit
    guards; decision 16) and P5-T10.
15. **E5: a read-only file is refused on Unix too; E9: the status reader stands.** A rename in a
    writable folder replaces a 0o444 file without an error, so the save checks
    `Permissions::readonly()` on every system before writing. The link refusal and the folder
    flush stay Unix-only (`std` has no stable link count on Windows, and `File::open` on a folder
    fails there). The status records and their order are as P5-T05 reads them. Changes the spec
    (The write rule, Atomic replace) and P5-T03; the Windows rows go to P2-T16.
16. **E7 records for the language tasks.** Pins for `cargo xtask lsp`: `basedpyright` 1.40.2,
    `typescript-language-server` 6.1.0 with `typescript` 6.0.3, `vscode-langservers-extracted`
    4.10.0, `csharp-ls` 0.16.0 (runs on every SDK from 8; the CI runner has 8 to 11), the
    pinned toolchain's `rust-analyzer` and `rust-src` components, and `clangd` from the system
    (`apt-get install clangd` on the CI runner). Changes P5-T14 to P5-T18.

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

## Results

### E1: the library in the test DOM

A probe test in the scratch tree's `app/ui/tests/probe/` (jsdom 26.1.0, the UI tests' setup),
the chosen set at the M2 versions:

| Path | Result |
| --- | --- |
| Mount an `EditorView` with line numbers, history, search, completion, the lint gutter, a hover source, a gutter, line decorations and a block widget | works |
| `view.dispatch` edits; reading `state.doc` | works |
| `runScopeHandlers(view, keydown, "editor")` | works: `Mod-z` undoes. jsdom's `navigator.platform` is empty, so the library reads every `Mod` as Ctrl (its platform is read once, when the module loads) |
| A `keydown` dispatched on `contentDOM` | works the same (handled keys are default-prevented) |
| Line decorations (`.cm-line.<class>`), gutter markers, block widgets, line numbers in the DOM | rendered and readable |
| The content element | `role="textbox"`, `aria-multiline="true"`, the `contentAttributes` label |
| `openSearchPanel` and `Mod-f` | the panel opens with its five fields |
| `startCompletion` with a source that answers at once | `completionStatus` is `active`, two options, two `li` in the tooltip after 100 ms |
| `setDiagnostics` | one diagnostic, its range mark and its gutter marker in the DOM |
| `coordsAtPos` | throws `textRange(...).getClientRects is not a function`; the library's measure cycle throws the same from a `requestAnimationFrame` as an uncaught error (the test still passes). With `Range.prototype.getClientRects` and `getBoundingClientRect` stubbed to empty, nothing throws and `coordsAtPos` answers `null` |
| `posAtCoords` | answers a position, but not one a layout would give: never use it in tests |
| `scrollIntoView` effect | no throw, no effect |
| Hover by `mousemove` | the hover source is never called (no layout) |
| A 5,000-line document | 35 lines rendered (viewport 0 to 269): only the first screen is in the DOM |

So tests use the paths that work and drive hover, definition by click and anything measured
through the functions behind them (ruling 6).

### E2: the library in both engines under the CSP

A probe page built by the app's bundler from the scratch tree (`probe.html`, `src/probe/main.ts`:
the chosen set, the tokens worker of Plan 4, `EditorView.lineWrapping` on request) and served on
`127.0.0.1` with the app's CSP and a `report-uri`; the driver typed with the driver's keyboard.
Chromium 161.0.8219.4 and WebKit 27.2 (Playwright's builds), headless.

| Check | Chromium | WebKit |
| --- | --- | --- |
| Styles injected, no CSP report and no `securitypolicyviolation` event | yes | yes |
| Typing, Shift+End selection | works | works |
| `beforeinput` with `historyUndo` (the event the menu's Undo sends) | default-prevented, one step undone | the same |
| `Mod-f` | panel, focus in its search field | the same |
| The accessibility tree | `textbox "beta.ts editor"` | the same |
| 10 MiB of 80-character lines: built, first paint, then 60 scroll steps of 2,000 px | 11 ms, 18 ms; longest frame 16.8 ms | 11 ms, 28 ms; longest 19 ms |
| 10 MiB, one line | first paint 3 ms; longest frame 16.8 ms; typing at its end 14 ms | 14 ms; 19 ms; 18 ms |
| 10 MiB of ten 1 MB lines | 4 ms; 16.8 ms; 18 ms | 7 ms; 19 ms; 15 ms |
| Long lines, wrapped (`lineWrapping`) | no frame over 17 ms; the DOM holds about 13,000 characters of the line | the same, 19 ms |
| Find the next match in a 10 MiB line | 387 ms | 199 ms |

The library draws only a window of a long line (about 2,100 characters unwrapped, 13,000
wrapped), so no line length stalled either engine (ruling 7). The real webviews, menu Undo and
Redo, composition and the screen reader are P2-T16 rows (E11).

### E3: tokens as decorations

A 1.49 MB TypeScript text of 50,000 lines (synthetic), tokens from Plan 4's `tokenize()` worker as
`Decoration.mark` ranges in a state field mapped through changes:

| Check | Chromium | WebKit |
| --- | --- | --- |
| Tokenize the whole text in the worker | 201 ms | 304 ms |
| Build the decorations of the whole document | 14.6 ms | 15 ms |
| Build the viewport's decorations (36 lines) | 0.1 ms | under 1 ms |
| Apply and paint | 3.7 ms | 3 ms |
| An edit (a line inserted at the top) to new tokens painted | 181 ms | 282 ms |
| Tokens mapped through the edit before the new tokens arrive | line 7 holds line 6's tokens: kept their places | the same |
| 120 scroll steps of 1,500 px with tokens | longest frame 16.8 ms | 19 ms |

The whole-document build stays under one frame at 50,000 lines, so P5-T08 builds once per worker
answer and maps between answers; no viewport-only rebuild is needed (ruling 8).

### E4: key collisions

The bindings of `defaultKeymap`, `historyKeymap`, `searchKeymap`, `completionKeymap`, `lintKeymap`
and `indentWithTab` at the M2 versions (83 entries), against the app's keys (`keyboard.ts`; the
native menu's accelerators in `menu.rs`; the keys P5-T08, P5-T09 and P5-T10 add) and the systems'
own keys. The app's handler skips a default-prevented `keydown`, so any key the editor handles
never reaches the app: the list below is what the editor must leave alone.

| Binding (library) | Where | Collides with | Ruling |
| --- | --- | --- | --- |
| `Mod-i` `selectParentSyntax` | all | P5-T09's hover at the cursor (⌘I, Ctrl+I) | dropped; P5-T09 binds `Mod-i` |
| `Mod-g` find next | Windows, Linux | P5-T08's `Ctrl-g` go to line | dropped off macOS; F3 and Enter in the panel find next |
| `Mod-Alt-g` `gotoLine` | all | Ctrl+Alt is AltGr off macOS | dropped; `Ctrl-g` everywhere |
| `Alt-i`, `` Alt-` `` `startCompletion` | macOS only | dead keys for the circumflex and the grave accent on common layouts (Option with I or with the grave key), so î and è could not be typed | dropped; completion opens as one types and with Ctrl+Space |
| `Shift-Alt-m` `toggleTabFocusMode` | macOS only | types Â on a US layout | dropped on macOS: Escape, then Tab leaves the text there; `Ctrl-m` stays elsewhere |
| `Ctrl-Space` `startCompletion` | macOS | the system's input-source switch when two sources are on | kept; a P2-T16 row |
| `Mod-l` | — | no library binding on any system (`selectLine` is `Alt-l`, ⌃L on macOS) | nothing to drop; `APP_KEYS` keeps it so the test stands |
| `Shift-Mod-k` delete line, `Mod-Shift-l` select matches, `Shift-Mod-\` matching bracket, `Mod-Alt-\` indent | all | none: the app's ⌘K, ⌘L and ⌘\ take no Shift or Alt | kept |
| `Mod-z`, `Mod-y`, `Mod-Shift-z` | all | macOS's Edit menu Undo (⌘Z) and Redo (⇧⌘Z) | kept; the page handles the key first and the menu item sends `historyUndo`, both reaching the same history; one press, one step is a P2-T16 row |
| `Mod-Alt-ArrowUp`/`Down` add cursor | Windows, Linux | some graphics drivers rotate the screen on Ctrl+Alt+arrows | kept; a P2-T16 row |
| `F3`, `F8`, (P5-T09's) `F12` | macOS | media keys without Fn | kept; ⌘-click and the strip reach definition and diagnostics |
| Mod-click (the library's default `clickAddsSelectionRange`) | all | P5-T09's go to definition | already Alt-click in P5-T08 |
| Alt-click, Alt+Shift-drag | Linux | window managers that move windows with Alt and a button | kept; `Mod-Alt-ArrowUp`/`Down` and `Mod-d` add cursors from the keyboard; a P2-T16 row |
| ⌘S, ⌥⌘S, ⌘P, ⌘⇧E, ⌘⇧F, ⌘E, ⌘W, ⌘N, ⌘O, ⌘B, ⌘K, ⌘L, ⌘\, ⌘1–4, ⌘⇧T, Ctrl+Tab, Ctrl+` | all | no library binding (macOS's Ctrl-p, Ctrl-e and the other Emacs keys use Ctrl, not ⌘) | nothing to drop |

### E5: atomic replace

A scratch program (`spike/p5/e5`) doing the planned save: resolve the link, refuse a file with
several links (Unix), refuse a read-only file, a `tempfile` temporary file in the target's
folder with the old mode, write, `sync_all`, `persist` (rename), then `sync_all` on the folder.
Run on macOS (APFS) and in the Linux container (`peroun-linux`, Debian 12, kernel 6.8, aarch64,
as a non-root user; a 1 MiB `tmpfs` for the full disk); cross-checked for Windows in the
`peroun-windows-check` image (compiles; cannot run).

| Case | macOS | Linux |
| --- | --- | --- |
| Rename over a file another process holds open | saved; the holder still reads the old bytes | the same |
| Mode bits (0750) | kept | kept |
| A symbolic link | still a link; its target holds the new bytes | the same |
| A second hard link | refused; both names keep the old bytes | the same |
| A read-only file (0444) in a writable folder | the planned check refuses it; a bare rename would replace it silently | the same |
| A read-only folder | the temporary file cannot be made; the old file stays; no temporary file | the same |
| A full disk | not run (a disk image would mount a volume on the desktop) | `write` fails with `ENOSPC`; the old file stays; the temporary file is removed when dropped |
| The folder flush (`File::open(dir)?.sync_all()`) | works | works |
| Leftover temporary files | none | none |

Windows: `std` has no stable link count there (`MetadataExt::number_of_links` needs the unstable
`windows_by_handle`), and opening a folder with `File::open` fails, so the link refusal and the
folder flush are Unix-only (ruling 9). A rename over a file held open without delete sharing, the
read-only attribute and a hard-linked file are P2-T16 rows.

### E6: server processes (Unix)

A scratch client (`spike/p5/lsp-real.mjs`) started each server with its table arguments in a new
process group (as `process-wrap`'s process group would), opened the sample's calling file, then
ended the session one of four ways and listed, 3 s later, every process still in the group.

| Server (processes in its group) | `shutdown` and `exit` | the server killed | its input closed (the client gone) | the group killed |
| --- | --- | --- | --- | --- |
| fake server, `child: true` (2) | the child remains (parent 1) | the child remains | the child remains | none |
| `basedpyright-langserver` from npm (1) | none | none | none | none |
| `basedpyright-langserver` from pip (2: a Python wrapper and Node) | none | none | none | none |
| `typescript-language-server` (3: it and two `tsserver`) | none | none | none | none |
| `vscode-css-`, `-json-`, `-html-language-server` (1 each) | none | none | none | none |
| `csharp-ls` (1) | none | none | none | none |
| `rust-analyzer` (3: it and two `rust-analyzer-proc-macro-srv`) | none | none | none | none |
| `clangd` (1) | none | none | none | none |

macOS for every row; the Linux container (Debian 12, `peroun-linux`) for the fake server,
`basedpyright-langserver` (npm), `typescript-language-server`, `rust-analyzer` (through the
`rustup` proxy, which `exec`s) and `clangd` 14.0.6, with the same results. Every real server's
children watch their input and leave with it; a child that does not (the fake's, its standard
streams ignored) outlives anything but a group kill. Ruling 10.

### E7: servers start

Installed into `/tmp` only (`npm --prefix`, a `uv` virtual environment, `dotnet tool install
--tool-path`, a `rustup` home under `/tmp`); the owner's global tools were not touched. Each
sample is two synthetic files (one defining a function, one calling it with one error) under
`/tmp`; times from `didOpen` to the first diagnostic for the calling file, memory as the
resident size of the server's process group after it.

| Program and version (newest at least 14 days old) | Install | First diagnostic | Definition at the call | Resident memory |
| --- | --- | --- | --- | --- |
| `basedpyright-langserver` 1.40.2 (npm; 1.40.3 is 3 days old) | 2 s | 177 ms (Linux 156 ms) | `alpha.py` line 0 | 143 MiB |
| the same from pip (`uv pip install basedpyright==1.40.2`) | 4 s | 195 ms | `alpha.py` line 0 | 204 MiB |
| `typescript-language-server` 6.1.0 with `typescript` 6.0.3 | 1 s | 361 ms (Linux 383 ms) | `alpha.ts` line 0 | 518 MiB |
| `vscode-css-language-server` 4.10.0 (`vscode-langservers-extracted`) | 2 s | 511 ms (an unknown property) | none offered | 87 MiB |
| `vscode-json-language-server` 4.10.0, `handledSchemaProtocols: ["file"]` | (same package) | 508 ms (a trailing comma) | none offered | 66 MiB |
| `vscode-html-language-server` 4.10.0 | (same package) | 513 ms (from the embedded style) | none offered | 152 MiB |
| `csharp-ls` 0.16.0 on SDK 8.0.424 | 9 s | none pushed; pulled: 0.6 s after the project loaded (1.4 s after start) | `Alpha.cs` line 4 | 228 MiB |
| `rust-analyzer` 1.100.1 (the `rustup` component, with `rust-src`) | 9 s (a whole minimal toolchain) | 3.2 s (Linux 1.4 s), `cargo check`'s errors; with `checkOnSave: false` none pushed, its own pulled | `alpha.rs` line 0 | 583 MiB |
| `clangd` (Apple 21.0.0 from the system's tools; Debian 14.0.6 by `apt`) | present (Linux 19 s) | 51 ms (Linux 16 ms) | `alpha.h` line 0 | 35 MiB (Linux 90 MiB) |

- `csharp-ls`: 0.17.0, 0.20.0 and 0.21.0 refuse to install on SDK 8 ("Settings file
  'DotnetToolSettings.xml' was not found"), so 0.16.0 is the newest here. It publishes no
  diagnostics: it announces `diagnosticProvider` (document pull) and answers
  `textDocument/diagnostic`, empty until its project has loaded (its work-done progress ends), and
  it sends no `workspace/diagnostic/refresh`. It needs no `dotnet restore` for a project without
  packages. Ruling 11.
- `csharp-ls` lost the document when its URI named `/tmp/...` while it had loaded the project from
  `/private/tmp/...` (macOS's `/tmp` is a link): no diagnostic and no definition. Ruling 12.
- The CI runner (`ubuntu-latest`, image 20261129) has .NET SDKs 8.0, 9.0, 10.0 and 11.0, and
  Clang 16 to 18 but no `clangd`; `apt-get install clangd` brings Ubuntu 24.04's 18.
- `typescript-language-server` with a project whose own `node_modules/typescript` is 7.1.2 (no
  `tsserver.js`): it shows a warning ("The TypeScript of the workspace … provides no tsserver.js.
  Using (bundled) …"), runs its own 6.0.3, reports the diagnostic as usual and sends its own
  notification `$/typescriptVersion`, which the client ignores.
- `rust-analyzer` announces `diagnosticProvider`: its own diagnostics ("expected 2 arguments,
  found 1") come only through `textDocument/diagnostic`, and it sends
  `workspace/diagnostic/refresh` when ready; it pushes only `cargo check`'s errors, which
  `checkOnSave: false` turns off.
- Requests the servers sent: `workspace/configuration` (Python, TypeScript, CSS, HTML, C#),
  `client/registerCapability` and `window/workDoneProgress/create` (C#).

### E8: `git grep`

On the 100,000-file repository (`make-large-repo.sh`, 792 MB on APFS), with the spec's flags and
environment (`-c core.fsmonitor=false -c core.quotePath=false grep --no-color --no-textconv -I -z
-n --column --untracked --exclude-standard`, `GIT_OPTIONAL_LOCKS=0`, `LC_ALL=C`), git 2.54.0:

| Check | Result |
| --- | --- |
| Time to 2,000 matches (the reader stops and kills `git`) | 0.83 to 1.07 s with `-F`; 0.89 s with `-E`; 0.87 s with `-F -i` |
| The whole repository, 2,001 matches / no match | 1.76 s / 1.82 s |
| Record shape | `path NUL line NUL column NUL text LF`; `column` is 1-based and counts bytes (`aé fake-needle`: 5) |
| `-o` | one record per match, the match text in place of the line; the **first** match's column is right, later ones are not (`xx ab yyyy ab z ab`: git says 4, 9, 17 for 4, 12, 17), the same in git 2.39.5 on Linux. Ruling 13 |
| `--no-index --exclude-standard` outside a work tree | searches and honours the folder's `.gitignore` (an ignored folder's match is left out; without `--exclude-standard` it is found) |
| Ignored files with `--untracked` in a work tree | never searched, with or without `--exclude-standard` |
| `:(glob)d5?/*.txt`, `:(glob)**/f50.txt` | 1,000 and 1 matches, as expected, in a work tree and with `--no-index` |
| `-e -dash`, `-e --version` | searched as text |
| The hostile repository | no marker ran (a plain `git grep` ran `fsmonitor` twice, and `--textconv` the textconv driver) |

### E9: `git status`

`-c core.fsmonitor=false -c core.quotePath=false status --porcelain=v2 -z --branch
--untracked-files=all --ignored=matching --find-renames` with `GIT_OPTIONAL_LOCKS=0`:

| Case | Record |
| --- | --- |
| staged | `1 M. N... <modes> <hashes> staged.txt` |
| unstaged | `1 .M …`; a deleted file `1 .D …` |
| both | `1 MM …` |
| added | `1 A. …` (`1 AM …` when changed again) |
| renamed | `2 R. N... <modes> <hashes> R100 new-name.txt NUL old-name.txt` |
| copied | `2 C. … C100 copied.txt NUL source.txt`, only with the owner's `status.renames=copies` and a changed source; otherwise `1 A.` |
| conflicted | `u UU N... <four modes> <three hashes> conflict.txt` |
| untracked | `? newdir/n.txt` (every file, `--untracked-files=all`); `? odd name.txt` unquoted |
| ignored | `! ignored-dir/` (one entry for the folder, ending in `/`), `! run.log` |
| before the first commit | `# branch.oid (initial)`, `# branch.head main`, then `1 AM …` and `? b.txt` |

Order: the `# branch` headers, then the ordinary and renamed records in path order, then every
unmerged record (`u`, after all of them, not in path order with them), then untracked, then
ignored. So P5-T05's cut, which only ever drops untracked and ignored entries, stands.
`GIT_OPTIONAL_LOCKS=0` left `.git/index`'s time unchanged after a touched file; without it the
same `git status` rewrote the index. The large repository: 121 to 139 ms (three runs).

### E10: quit and close

From `tauri` 2.13.1, `tauri-runtime-wry` 2.14.0, `tao` 0.38.0 and `muda` 0.22.3 sources and
`tauri::test`'s mock runtime:

| Path | Reaches |
| --- | --- |
| The window's close button (all systems), Alt+F4 (Windows; Linux through the window manager's close) | `WindowEvent::CloseRequested`; `prevent_close()` keeps the window |
| The last window closing (after `CloseRequested` was not prevented) | `RunEvent::ExitRequested { code: None }` once the window is destroyed: too late to keep the window |
| The plain "Quit" item (Windows, Linux: `menu::on_event` calls `app.exit(0)`) | `RunEvent::ExitRequested { code: Some(0) }`; `prevent_exit()` holds it |
| ⌘Q and the app menu's Quit on macOS (`PredefinedMenuItem::quit`, the selector `terminate:`) | neither: `tao`'s delegate has no `applicationShouldTerminate:`, so `applicationWillTerminate:` ends the loop with `RunEvent::Exit` only, which cannot be prevented. Ruling 14 |
| The Dock's Quit, logging out (macOS) | the same `terminate:` path |
| `Builder::on_page_load` | runs for every webview navigation, reloads included, twice each (`PageLoadEvent::Started`, then `Finished`), from `wry`'s page-load handler |
| Mock runtime | `WebviewWindow::close()` gives `CloseRequested` (and `ExitRequested { code: None }` after the last window); `request_exit` is `unimplemented!()`, so `app.exit` panics there; no page loads fire |

### E11: real-app rows

Added to `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md` (with the app rows of E2, E4, E5
and E10): menu Undo and Redo reaching the editor's history, one step per ⌘Z, composition (a
Japanese input method) and dead keys, the screen reader on the editor and the file tree, on the
three systems; ⌘Q, the Dock's Quit and the close button with unsaved text; Ctrl+Space with two
input sources on macOS; Alt-click on Linux window managers; a rename over a file held open, the
read-only attribute and a hard-linked file on Windows.
