---
id: P4-S2
title: "Viewers follow-up probe"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P8-T12]
test_commit: null
feat_commit: ffbe186c174782e12aff25abefe7f80f57df68c1
---

# P4-S2: Viewers follow-up probe

Lane 0, first. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec
`docs/specs/2026-12-31-viewers-follow-up.md`. Plan 4b leans on facts no document states well
enough to write blind tests from: what memory limits each system enforces on a child process,
how the bundler ships a second program, how the owner's query tool behaves once locked, how the
PDF library takes a map reader, what the webview's inert parser loads, what slide decks and
widget states hold, and what the Windows shell and the Linux previewer answer. Plan 4b also needs
room in the first chunk. This probe measures first, then checks each fact in isolation, makes
the synthetic fixtures the lanes share, and applies its rulings.

**Files:** `docs/spikes/s10-viewers-follow-up-probe.md`; `fixtures/viewers-4b/**` with
`fixtures/viewers-4b/README.md` (what each file is and the script that made it); throwaway scripts
under `spike/p4b/` (ignored by git) or `/tmp/peroun-p4b/`; with the rulings, the spec's
"Amendments from P4-S2", the plan and the task files they touch; the rows that need a real app
window in `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`.

## Rules

1. Synthetic content only. Every fixture is made by a script whose source goes into the fixtures
   README; names, values and texts are invented (`alpha.parquet`, `beta.xls`, `gamma.pptx`); each
   committed file under 200 KB, except the hostile files, which are small by design.
2. **Measurements first** (M1, M2), before any check, so a ruling on room or size reaches P4-T21
   before anything is built on it.
3. **The owner's home and configuration are never read or written.** Every process the probe
   starts sets `HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME`, `APPDATA`,
   `LOCALAPPDATA` and `USERPROFILE` under `/tmp/peroun-p4b/<case>`, deleted after the case.
4. **The query tool** is downloaded once by the probe into `/tmp/peroun-p4b/tool/` (its release
   archive, its checksum recorded; never installed, never on the PATH), at the newest release and
   at the oldest release the floor is tested against. Its runs have the temporary home; on macOS
   each runs under a deny-network sandbox profile (`sandbox-exec` with `(deny network*)`), so a
   connection attempt fails and is logged, with `lsof -i` polled every 100 ms as a second record;
   the Linux cases run in a container with `--network none`. The network is used only for
   three downloads into `/tmp`, all made before any case runs: the tool's release archives (E3,
   with its Windows archive for the hosted runner), the tool's spreadsheet extension into E3's
   temporary home, and the agent's documentation pages for E11. No case reaches the network.
5. **No window.** Nothing the probe runs opens a window or a visible browser, and no built app
   binary runs (the owner's window rule): browser checks are headless; the Linux previewer runs in
   a container under a virtual display; the Windows rows run as `#[cfg(windows)]` probe tests on
   the hosted Windows runner through a `ci/p4b-probe` branch, as P8-S1's runner test did. P4-T21
   does not write a manifest until E1's and E8's Windows results are in the spike.
6. Record the versions: system, `node`, `rustc`, the bundler, `pdfjs-dist`, the test DOM, the query
   tool, git.

## Checklist

Each line is a row in the results table: check, result per system, evidence.

### Measurements (first)

- [x] M1 **Chunks and room.** 0.11.0's initial JS and CSS (gzip -9, the gate's measure). A scratch
  build of P4-T21's planned graph on a scratch branch: `sendToSession` and `reviewSessions` on the
  `OpenFile` context, the `PaneDropTarget` mount with a minimal listener, the `SystemPreviewSlot`,
  `ReviewSlot`, `SlideViewSlot`, `SqlBarSlot` and `QueryToolSetting` mounts. The initial growth
  against the plan's 512 B; if over, the first-chunk parts that could move to a lazy chunk with
  what each frees. Then placeholder builds of `ReviewParts`, `SqlBar` and `SlideView` and the grown
  views (`ViewerView`, `SettingsView` with `QueryToolSetting` and `viewerApi.ts` in its graph, and
  `ImageView` with its slot included), listing every emitted chunk, so P4-T21's budgets cover the
  graph.
- [x] M2 **Binary.** A release build of `peroun-reader` (with `cap`, `peroun-tables/reader` and
  `parquet`) per host target the probe can build (macOS arm64, Linux x64 in the container): its
  size, stripped. The app's growth from the embedded character maps (the `cmaps/` folder's size
  packed and in the binary) and from the `windows` and `png` crates in `peroun-winproc` (Windows,
  from the runner's build log). Recorded for P4-T37's binary table.

### Checks

- [x] E1 **Reader memory.** A scratch program with `cap::Cap<System>` as its global allocator and a
  limit of 64 MiB: an allocation past it fails and the program ends with a non-zero status, on
  macOS and in the Linux container; time to end. `setrlimit(RLIMIT_AS)` through `nix`'s `resource`
  feature: on Linux a 256 MiB limit ends a program that maps more; on macOS whether the call
  succeeds and whether it is enforced (expected: not), recorded as the reason the allocator is the
  bound there. The real Parquet and `calamine` bombs of Plan 4's hostile fixtures, opened in the
  scratch program with a 1 GiB cap: each ends the program or answers an error, never a hang past
  60 s. Windows (runner test): a job with `JOB_OBJECT_LIMIT_PROCESS_MEMORY` of 256 MiB ends a child
  that commits more; the exit code it shows. Rulings: `READER_HEAP_MAX`, `READER_AS_MAX`,
  `READER_JOB_MAX` and whether 1 GiB leaves the honest fixtures room. The seal: after a scratch
  reader has opened an honest fixture, `RLIMIT_FSIZE` 0 and `RLIMIT_NOFILE` at its highest
  descriptor + 1 (macOS and Linux) and `PR_SET_NO_NEW_PRIVS` (Linux): the table still pages,
  sorts, finds and filters; opening a file and a socket both fail; a write to a file ends it.
  Windows (runner test): a job with `JOB_OBJECT_LIMIT_ACTIVE_PROCESS` of 1 stops its process from
  starting a child. Ruling: the seal's order and limits.
  Sealed Parquet: the probe makes `fixtures/viewers-4b/tables/wide.parquet` (synthetic, 40
  columns, 4 row groups) and `fixtures/viewers-4b/tables/bomb.parquet` (a dictionary page that
  inflates past 64 MiB), then seals a scratch reader over `wide.parquet`, first with Plan 4's
  reader (expected: `EMFILE` on the first page) and then with a positional `ChunkReader` over the
  one handle (`read_at` / `seek_read`; pages, sorts and filters work). It records both read times
  of all four row groups, for decision 51's cost.
- [x] E2 **Shipping a second program.** With `bundle.externalBin: ["binaries/peroun-reader"]` on a
  scratch branch: whether `tauri-build` requires the file to exist for a plain `cargo build` of the
  app (and so for `cargo xtask check`), and the order xtask must follow; where the bundle puts it
  on macOS (inside the app's `Contents/MacOS/`), Windows (beside the executable, in the installer)
  and Linux (deb, rpm, AppImage), read from a `--no-bundle` build's layout and the bundler's
  source, not by running the app; whether the macOS signing step signs it; whether one cargo
  invocation for the workspace unifies `peroun-tables/parquet` into the app (expected: yes), and
  the invocations the release and the gate must use: that `cargo nextest list --workspace --exclude
  peroun-reader` lists `parquet_off` and `cargo nextest list -p peroun-reader -p peroun-tables`
  lists the Parquet tests, and that `cargo tree -p peroun -e features` with `peroun-reader-protocol`
  holds no `parquet`. Ruling: P4-T21's wiring of `tauri.conf.json`, xtask and the
  two workflows, and `reader_program()`'s lookup.
- [x] E3 **The query tool locked.** For the newest release and the oldest one that passes, each
  from `/tmp`: the arguments `-init <empty> -json` with the planned standard input (spec Section 3);
  that the prelude prints nothing, the owner's query prints one JSON array, and errors go to
  standard error with a non-zero status. After the lock, each must fail: `COPY t TO '<granted
  path>'`, `COPY t TO '/tmp/x.csv'`, `SELECT * FROM read_csv('/tmp/other.csv')`, `ATTACH`,
  `INSTALL httpfs`, `LOAD httpfs`, `SELECT * FROM 'https://127.0.0.1:9/x.csv'`,
  `SET enable_external_access = true`, `RESET lock_configuration`, `.shell echo x`, `.system echo x`,
  `.read /tmp/x.sql`, `.output /tmp/out`, `.open /tmp/db`, `.import`; with and without the
  `.safe_mode` line (whether the release has it, and whether it can follow the load). `-bail`:
  that the release takes it, and that with a deliberately failing lock line (an unknown setting)
  the run stops there, prints no sentinel and runs no later line; without `-bail`, that it would
  go on (the reason for the flag). The sentinel's output shape. A scratch folder whose path holds
  `'`, quoted by doubling, accepted by `temp_directory`. A spill:
  a query over a CSV larger than `memory_limit` writes only under `temp_directory` and finishes or
  fails cleanly. `LOAD excel` with the extension absent (fails, no connection) and present (installed
  into the temporary home before any case, as rule 4 says). No connection by any
  run. `--version`'s output shape. Windows (hosted runner, the tool's Windows archive downloaded
  with the others): `read_csv` with a plain `C:\…` path and with the verbatim `\\?\C:\…` form
  the viewer's canonical path has, recorded for P4-T25's prefix rule. Rulings: the version floor,
  the exact prelude, `.safe_mode` or not, the result parser's shape.
- [x] E4 **PDF maps.** In `pdfjs-dist` 6.5.438: the option that takes a map reader (its name and the
  shape of what `fetch` must answer), with `useWorkerFetch: false`, `cMapPacked: true`, on a
  synthetic PDF that needs a standard map (made with an embedded-font-free Japanese string through a
  script); the text layer shows the right characters in the headless engines; no request leaves
  the page. The `cmaps/` folder's licence file and size. The framework's asset resolver: that a
  command can read `assets/pdf-cmaps/<name>.bcmap` from the embedded frontend files (from the
  framework's source and a unit test with its mock runtime). The outline API (`getOutline`,
  `getDestination`, `getPageIndex`) on a synthetic PDF with nested items and a URL item.
- [x] E5 **Inert parse.** In the headless engines (the browser driver's `chromium` and `webkit`)
  with the
  probe's recording server: `new DOMParser().parseFromString(html, "text/html")` of Plan 4's hostile
  HTML plus `<link rel=stylesheet>`, `<img srcset>`, `<video poster>`, `<base href>` and CSS
  `@import` with remote and relative addresses makes no request and runs no script; the
  serialized result with `data:` URLs in the sandboxed frame shows the styles and images and makes
  no request. Which CSS `url()` forms the rewriter must handle (quoted, unquoted, escaped).
- [x] E6 **Slide layouts.** Synthetic decks made by a script in `/tmp` with an allowlisted library
  (its licence recorded), saved under `fixtures/viewers-4b/slides/`: placeholders that inherit
  position from the layout and the master, theme colours with `lumMod` and `lumOff`, a group with
  its own offset and extents, a table with merged cells, a picture with a crop, a background
  picture, alternate content with a fallback, a chart. For each, the XML paths the core reads,
  recorded in the spike as the layout model's source table, and the expected layout written by
  hand in the spec's `SlideLayoutDeck` shape as `<deck>.layout.json` beside the deck (lane E's mocks
  and lane D's checks share it).
- [x] E7 **Widget state.** Synthetic notebooks with `metadata.widgets` in the documented widget
  state schema (version 2), one per listed model, a container, an output widget, an image with a
  buffer, a loop, a missing state; under `fixtures/viewers-4b/notebooks/`. Synthetic outputs with
  SGR codes (16, 256 and true colours, bold, reset, cursor moves).
- [x] E8 **System previews.** Windows (runner test): the shell's image factory
  (`IShellItemImageFactory::GetImage`) on a synthetic `.txt`, `.pdf` and `.png` from a child
  process started exactly as the pool will start the reader (`env_clear()`, in a job with
  `JOB_OBJECT_LIMIT_ACTIVE_PROCESS` of 1 and kill-on-close), through the `windows` crate 0.62
  (the plain bindings crate has no COM interfaces). First with an empty environment, then adding
  `SystemRoot`, `windir`, `TEMP`, `TMP` and `USERPROFILE` one at a time until both the child's
  start and the image factory answer; ruling: `READER_WINDOWS_ENV`, the smallest set that works
  (`["SystemRoot"]` until then). Also:
  whether it answers, the bitmap's format, time, the features it needs, and whether a handler runs
  in the calling process or in the system's surrogate (recorded for the known limits). Linux
  (container with a session bus and the
  previewer installed, a virtual display): the bus name, whether it is activatable, the exact
  `gdbus` arguments and URI form that open a file, and what `gdbus` answers when the name is
  absent. Windows also: a file with `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` or
  `FILE_ATTRIBUTE_OFFLINE` where the runner can set it (else the attribute check by unit), and
  that `GetFileAttributesW` answers them without reading the file; the PNG from the `png` crate.
- [x] E9 **Changes.** Synthetic repositories (CRLF, UTF-16 with a BOM, no final line end, a change
  at the first and at the last line, an added file, two changes one line apart, and a file of
  three changes that `file_diff_full` gives as one whole-file hunk): `file_diff_full`'s hunk for
  each; its changes by Plan 4's `runs()` rule (`model.ts`: each run's first line index, old and
  new start, removed and added counts) and each change's fingerprint (SHA-256 over the run's old
  start, then each of its removed and added lines with its op, joined by `\n`), written into
  `fixtures/viewers-4b/hunks/*.json` with the expected text after a reject of each change
  alone. Whether `DiffLine.text` holds `\r` and how the missing final line end shows. The UTF-16
  file both with `*.txt working-tree-encoding=UTF-16LE-BOM` in `.gitattributes` (expected: text
  hunks) and without it (expected: git reports it binary), recorded for P4-T27. The fixture shape
  is the host's, named in `fixtures/viewers-4b/README.md`: each file is the JSON of
  `git_file_diff_full`'s `FileDiff` (`app/src-tauri/src/changes.rs`, `op` as `" "`, `"-"` or
  `"+"`) with each hunk's `changes`, and a top-level `reverts` list of `{ fingerprint, after }`, one
  per change (`after`: the file's text after a reject of that change alone). The core test
  (`peroun_git`, `op: char`) maps `op` by hand; the UI test reads it as `api.ts`'s `FileDiff`.
- [x] E11 **Mention ranges.** From the agent's own documentation for its installed version
  (`claude --help` and its docs pages saved under `/tmp`, never a model call): whether a file
  mention takes a line range, in which form (`@path#12-14`, `@path#L12-14`), and how a quoted path
  takes it (`@"a b.ts"#12-14`). Ruling: the review text's mention form (spec Section 1,
  P4-T28); with no documented form, the quoted lines carry the meaning and the range stays as
  written.
- [x] E10 **Real-app rows.** The rows that need a real window, to P2-T16: the Linux previewer on a
  desktop, the Windows preview with installed handlers, dropping files on panes, the query tool's
  path in Settings.

## Done

- [x] The spike document with the results table, versions, rulings and every measured number.
- [x] `fixtures/viewers-4b/**` and its README; every lane's fixtures there.
- [x] Rulings applied to the spec ("Amendments from P4-S2"), the plan and the task files; the
  P2-T16 rows.
- [x] `cargo xtask check` green; commit `docs(P4-S2): viewers follow-up probe`, then
  `chore(P4-S2): mark done`.
