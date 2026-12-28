# Spike S10: viewers follow-up probe (P4-S2)

- Date: 2026-12-28. Machine: macOS 26.7.3 (25G342), arm64. Rust 1.100.1; Node.js 26.7.0; git
  2.54.0; Vite 8.4.5 (rolldown 1.5.1); `tauri` 2.13.1, `tauri-build` 2.8.1, `tauri-codegen`
  2.8.1, `tauri-cli` 2.13.1, the bundler's source read at `tauri-bundler` 2.11.1; `pdfjs-dist`
  6.5.438; the test DOM `jsdom` 26.1.0; `cap` 0.1.2; `nix` 0.30.1; `parquet` 57.3.3;
  `calamine` 0.41.
- Linux: Docker 29.7.2 in a virtual machine, kernel 6.8.0 aarch64, the gate's image
  (`peroun-linux`, Debian bookworm) for builds and checks, every case with `--network none`; a
  Debian bookworm image with the desktop previewer for E8.
- Headless browsers: Playwright 1.66.1 from a script under `/tmp` (Chrome Headless Shell build
  1260 and WebKit build 2413), installed with their engines under `/tmp/peroun-p4b/pw`.
- Query tool: `duckdb` 2.0.1 (newest), 1.2.0 (the floor) and 1.1.3 (the release before it),
  each from its release archive under `/tmp/peroun-p4b/tool/` (checksums under
  [Downloads](#downloads)), never installed, never on the PATH.
- Owner rules held: no window, no visible browser, no `open`, no built app binary run (the app
  was built twice for M2 and only its size read); every case ran with `HOME`, `XDG_*`,
  `APPDATA`, `LOCALAPPDATA` and `USERPROFILE` under `/tmp/peroun-p4b/cases/<case>`, removed
  after. One slip, reported: the first macOS cap case ended the scratch reader with the
  default abort, and the system's crash reporter wrote
  `~/Library/Logs/DiagnosticReports/peroun-reader-2026-12-28-011105.ips` in the owner's home.
  It was left for the owner to delete; every later macOS case ended by a plain exit (ruling 3).
- Network: the downloads listed under [Downloads](#downloads), the tool's release notes and
  shell source read from its repository for the floor, and the image packages for the two
  containers. No case reached the network: macOS tool runs were under
  `sandbox-exec` with `(deny network*)` and `lsof -i` polled every 100 ms (nothing found); the
  Linux cases ran with `--network none` and their descriptors polled for sockets (none).
- Scratch (ignored by git): `spike/p4b/` holds the scratch worktree `spike/p4b/scratch` on the
  local branch `scratch/p4b-s2-m1` (M1's graph, M2's builds, E1's scratch reader, E2's
  configuration), the fixture scripts, the query tool harness (`e3/`) and the browser probes
  (`web/`). The scratch reader's source is `spike/p4b/scratch/crates/peroun-reader/src/`.
- Content: synthetic only, from the scripts named in `fixtures/viewers-4b/README.md`.

## Rulings

Each ruling names the documents it changes; the spec lists them under "Amendments from P4-S2".

1. **M1: the plan cap is 173,920 B, the gate's measure of 0.11.0 plus 512 B.** The spec's base,
   173,191 B, is not what the gate measures: the same `index-B0unEdKD.js` is 173,408 B through
   `xtask::budget::measure`. The planned initial graph adds 345 B (251 B for `sendToSession`,
   `reviewSessions` and their context, 94 B for a minimal pane drop target), so no room move is
   needed; P4-T36 has 261 B for the rest of the drop target. 160 B then remain under the gate for
   Plans 5b, 6b and 8b; the parts named under M1 (`tabDrag.ts`, the footnote extension) are their
   first room moves. Changes the spec (Constraints, Decision 36), the plan (Global Constraints),
   P4-T21 (Room) and P4-T37 (the bundle table).
2. **M1: `sendToSession` and `reviewSessions` live on a context of their own;
   `agentBusy` is the existing prop.** Making `OpenFile` a function with members breaks every
   existing test that passes `vi.fn()` as an opener (eight `tsc` errors in the scratch build: an
   intersection with an object type, even an all-optional one, is not assignable from a mock).
   So `viewer/openFile.ts` gains `SessionLinks` and `SessionLinksContext`, which the workspace
   provides beside `OpenFileContext` per tab, and `OpenFile` is unchanged. The workspace already
   passes `agentBusy` to every viewer tab (`ViewerTabProps.agentBusy`, from its busy folders), so
   `agentBusy(path)` is dropped. Changes the spec (Interfaces), the plan (cross-lane facts),
   P4-T21 (UI, Interfaces, Tests) and P4-T28.
3. **M1: the planned budgets stand.** Every new and grown chunk fits (M1's table); no chunk
   appears that the budgets do not name. No change.
4. **E1: the reader ends by an exit, never an abort.** With `Cap<System>` as the global
   allocator, a refused allocation aborts, and on macOS the system's crash reporter then writes a
   report into the user's home, for every bomb and for every test run that ends a reader on
   purpose (this probe left one). `crates/peroun-reader/src/alloc.rs` (P4-T21, real, frozen)
   holds `Bounded`: a `Cap<System>` behind the program's own `GlobalAlloc` that, when the cap
   refuses an allocation, writes "reader: out of memory" to standard error and exits with
   `READER_OOM_EXIT` (86), passing any allocation made while ending straight to the system.
   `main.rs` sets it as the global allocator; `serve::main` and `memory::apply` take
   `&'static Bounded`. It needs one `unsafe impl`, so `peroun-reader` gets an `AGENTS.md`
   unsafe-code row for that file and the exception lints. `testCrash` exits 101 without
   answering; nothing in the reader aborts. Changes the spec (Reader → Memory, Constraints,
   Limits), the plan (Lanes, frozen files), P4-T21 and P4-T22.
5. **E1: the memory numbers stand.** 1 GiB leaves the honest fixtures room (each reads under
   16 MiB) and ends every bomb in under 0.2 s; Linux enforces `RLIMIT_AS` at 4 GiB; macOS refuses
   `RLIMIT_AS` (`EINVAL` at any finite value), so `memory::apply` sets it on Linux only and the
   allocator is the bound there, as Decision 21 says. `READER_JOB_MAX` stays 1.5 GiB; the runner
   file confirmed that the job's memory limit holds ([its results](#the-runners-results)). No
   change but a sentence in P4-T22.
6. **E1: the seal fills holes first, and Linux also caps processes.** In order, on Unix: list the
   open descriptors, open `/dev/null` read-only into every hole below the highest, set
   `RLIMIT_FSIZE` to 0 and `RLIMIT_NOFILE` to the highest + 1 (soft and hard); on Linux then
   `RLIMIT_NPROC` 0 and `PR_SET_NO_NEW_PRIVS`. After the seal the reader closes no descriptor (a
   closed one is a free slot). Without the fill, a descriptor closed before the seal let a file and
   a socket open; with it, none did. Known limits, now stated: macOS can still start a program with
   inherited standard streams (`posix_spawn` needs no new descriptor, and `nix` has no
   `RLIMIT_NPROC` for Apple targets); `RLIMIT_NPROC` does not bind a reader run as root; and on
   every Unix, code running through a memory-safety bug can close a descriptor and open a socket in
   its place, so the seal stops logic bugs (a format naming another file, a library writing a
   temporary file or starting a program), not code execution. Changes the spec (Anti-goals,
   Reader → Sealed after open, Decision 41) and P4-T22.
7. **E1: positional reads stand, behind a buffer.** `get_read` answers a `BufReader` over the
   positional reader; `get_bytes` reads exactly by offset. Sealed, they read all four row groups of
   `wide.parquet`, faster than Plan 4's reader unsealed, so Decision 51's cost does not occur.
   Changes the spec (Decision 51) and P4-T22.
8. **E2: the reader ships as the helpers do, through the release configuration.** `externalBin`
   names `../../target/bundle-prep/peroun-reader` in `app/src-tauri/tauri.release.conf.json`,
   beside `peroun-key` and `peroun-mcp-env`; `cargo xtask bundle-prep` builds it in its own
   invocation (`cargo build --locked -p peroun-reader --target <t> [--release]`) and stages
   `peroun-reader-<triple>[.exe]`; the release workflow's portable Windows archive copies it as
   `peroun-reader.exe`. `tauri.conf.json` gets no `externalBin`: there it would make every
   `cargo build`, `clippy` and test build of the app fail without the file, and the build script
   would copy it over `target/<profile>/peroun-reader`. The gate builds the reader (debug) before
   its test steps and sets `PEROUN_READER` to `target/debug/peroun-reader[.exe]`; nothing is copied
   into `app/src-tauri/binaries/`. `reader_program()` stands (beside the executable, which is
   where each bundle puts it). The two test invocations and `app_tree_has_no_parquet` stand as
   measured. Changes the spec (Reader → The program, Constraints), the plan (P4-T21 and the frozen
   list), P4-T21 and P4-T37.
9. **E3: the floor is 1.2.0, and the prelude stands as written.** 1.2.0 is the first release with
   `.safe_mode`; 1.1.3 stops at it under `-bail` (fails closed). The spec's order (the explicit
   `SET` lines, then `.safe_mode`, then the sentinel) is the only one that runs on both 1.2–1.4
   (safe mode turns external access off only) and 1.5 and later (safe mode also locks the
   configuration). Lines starting with a dot stay refused at column 0, as written: an indented
   dot line is SQL to the tool. For spreadsheets the load is
   `read_xlsx('<path>', header = <h>, ignore_errors = true)`: without it one error cell fails the
   load. The result parser: the owner's result is the last JSON array after the sentinel's (none
   means no rows); rows are read as ordered name and value pairs, duplicates kept; bare `NaN`,
   `Infinity` and `-Infinity` are accepted as text; numbers keep their literal text; nested values
   show as compact JSON. The error text drops the two `Failed to execute query "SET
   enable_external_access=false"` and `"SET lock_configuration=true"` lines that 1.5 and later
   print for the redundant lock, and every `hint: -agent` line. The version is the first
   `v<major>.<minor>.<patch>` of `--version`. No flag is added for the tool's agent mode: `-json`
   keeps it off, and `run_vars` already drops its trigger variables. Changes the spec (Section 3)
   and P4-T25.
10. **E4: the map reader is the library's `BinaryDataFactory`.** `PDF_OPTIONS` gains
    `useWorkerFetch: false`, `cMapPacked: true` and `BinaryDataFactory: MapReader`, a class whose
    `fetch({ kind, filename })` answers `new Uint8Array(await viewerPdfCmap(name))` for
    `kind === "cMapUrl"` and a `filename` of `<name>.bcmap`, and throws for any other kind or form
    (the library then falls back, as for a missing standard font). Names on the built list are file
    stems (`UniJIS-UCS2-H`). `viewer_pdf_cmap` asks the resolver only for a listed name and refuses
    an answer whose first byte is `<` (the resolver answers `index.html` for a missing asset,
    never nothing). In a dev build the resolver reads `app/ui/dist`, so the maps show there only
    after a frontend build. Changes the spec (Section 9, Interfaces) and P4-T21 and P4-T34.
11. **E5: the HTML rewriter tokenizes CSS and reads raw attributes.** It decodes CSS escapes in
    function names, `url()` tokens and strings (CSS Syntax 3), handles `url()`, the strings of
    `image-set()` and `-webkit-image-set()`, `@import` strings and `url()`, and `@font-face` `src`,
    reads references with `getAttribute` (a `<base>` changes every resolved property, and is
    removed first, as written), never rewrites a `data:` URL, and leaves any other form as written:
    the frame's CSP is the bound, and it blocked all 30 forms. Changes the spec (Section 6) and
    P4-T33.
12. **E6: the layout model's rules, and a row span.** The source table under E6 is the rule set:
    group children in slide coordinates through the group's child frame; `rotation` in degrees;
    `size` in points; `indent` the paragraph's left margin; theme fonts resolved; `bgRef` through
    the theme's background fills; placeholders matched by `idx`, then `type`; text without a run is
    `null`. A table cell gains `rowSpan`, and every grid column has a cell: a merge's first cell
    holds `span` and `rowSpan`, a covered one `span: 0`, `rowSpan: 0` and no text. Changes the spec
    (Section 7, Shared types), P4-T21, P4-T29 and P4-T31.
13. **E7: the widget facts are the fixtures'.** No change but a sentence in P4-T30
    (`_options_labels`, `index`, `buffers`).
14. **E8, Linux: the previewer check lists names and starts nothing.** It runs only when
    `DBUS_SESSION_BUS_ADDRESS` is set (else `gdbus` would start a bus), as
    `gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus --method
    org.freedesktop.DBus.ListActivatableNames`, then `ListNames`, and finds the previewer when
    either answer holds `'org.gnome.NautilusPreviewer'`; it never introspects or calls the
    previewer, which would open it. `ShowFile`'s arguments stand, with the file URI percent-encoded
    from the canonical path (`url::Url::from_file_path`); its `()` answer does not say whether the
    file opened. Windows: `READER_WINDOWS_ENV` stays `["SystemRoot"]`, and the `windows` 0.62 and
    `png` 0.18 features stand; the runner file confirmed both
    ([its results](#the-runners-results)). Changes the spec (Section 10) and P4-T35.
15. **E9: a run's start lines, and the fixtures' shape.** `oldStart` is the old line number of the
    run's first removed line, or, with none removed, the number of old lines before it (git's
    convention; `newStart` the same on the new side); the fingerprint is as written. `DiffLine.text`
    holds no `\r`, so line ends come from the files; a last line that only gains or loses its end
    shows as removed and added with the same text, and its reject restores the last commit's end.
    Changes the spec (Shared types, Section 1) and P4-T27.
16. **E11: the review text writes ranges as `#L12-14`.** The agent's documentation writes
    `@src/auth.ts#L1-99`; one line is `#L30`; a quoted path takes the range after the quotes as
    written (`@"src/a b.ts"#L12-14`), undocumented, with the quoted lines carrying the meaning.
    Changes the spec (Section 1, Decision 3) and P4-T28.
17. **E10: four rows go to P2-T16.** The Linux previewer on a desktop, the Windows preview with
    installed handlers, dropping files on a pane, and choosing the query tool in Settings.

## Results

### M1: chunks and room

Measured with the gate's own `xtask::budget::measure` (gzip -9 through `flate2` and
`miniz_oxide`, as `cargo xtask check` builds it), linked from a scratch program, on builds of
`app/ui` into `target/` and `/tmp`.

| Build | Initial JS | Initial CSS | Note |
| --- | --- | --- | --- |
| 0.11.0 (this branch, no code change since the release) | 173,408 B | 9,589 B | the same `index-B0unEdKD.js` the 0.11.0 integration tree built, byte for byte |
| P4-T21's initial graph (`sendToSession`, `reviewSessions`, their context, `viewerOpenDropped`) | 173,659 B (+251) | 9,589 B | |
| the same plus the pane drop target with a minimal listener | 173,753 B (+345) | 9,629 B (+40) | the target reuses the composer's `useFileDrop`, whose drop chunk is already lazy |
| the same plus every lazy mount and placeholder | 173,756 B (+348) | 9,629 B | the slots add 3 B to the first chunk (their import list) |

The spec's base, 173,191 B, is not the gate's measure of 0.11.0: the same file measures
173,408 B through the gate's encoder (node's zlib gives 173,178 B, `gzip -9` 173,196 B,
`zlib-rs` 173,930 B). The plan cap of 173,703 B therefore left 295 B, not 512 B. Ruling 1
rebases the cap on the gate's measure.

The first chunk's largest parts (raw and stand-alone gzip from the build's source map), for a
later room move: `react-dom` 206,445 / 63,811 B, `react-virtuoso` 63,881 / 20,405 B,
`micromark-core-commonmark` 26,569 / 10,176 B, `Workspace.tsx` 20,127 / 7,476 B,
`property-information` 18,211 / 7,476 B, `@tauri-apps/api` 15,674 / 4,452 B, `store.ts`
12,273 / 4,179 B, `Composer.tsx` 10,286 / 4,040 B. The two parts that need nothing at the
first paint and move with one dynamic import: `workspace/tabDrag.ts` (1,355 B stand-alone,
needed only from a tab's first pointer-down) and the footnote extension of the Markdown
pipeline (`micromark-extension-gfm-footnote`, 1,188 B). No move is needed for Plan 4b.

The planned graph's chunks (gzip -9 B, the gate's measure; placeholders hold one paragraph):

| Chunk | 0.11.0 | Planned graph | Budget (KiB) | Note |
| --- | --- | --- | --- | --- |
| `ReviewParts` | — | 174 | 6 | new, placeholder |
| `SqlBar` | — | 173 | 3 | new, placeholder |
| `SlideView` | — | 174 | 8 | new, placeholder |
| `SystemPreview` | — | 175 | 3 | new, placeholder; `SystemPreviewSlot` is inlined into both `ViewerView` and `ImageView`, so no shared chunk appears |
| `CodeView` | 5,354 | 5,635 | 18 | the `ReviewSlot` mount and its props |
| `TableView` | 4,826 | 5,035 | 13 | the `SqlBarSlot` mount |
| `PptxView` | 1,271 | 1,471 | 5 | the `SlideViewSlot` mount |
| `ViewerView` | 4,686 | 4,809 | 7 | `SystemPreviewSlot`, the session context read, two props |
| `SettingsView` | 2,881 | 2,972 | 4 | the `QueryToolSetting` mount; `viewerApi.ts` stays in its `viewerShared` chunk (779 B), which Settings now loads with it |
| `ImageView` | 2,112 | 2,136 | 5 | the slot in the undecodable state |
| `HtmlView`, `NotebookView`, `PdfView` | 576, 1,552, 4,282 | 578, 1,558, 4,280 | 6, 10, 11 | unchanged until their lanes |
| `viewerShared` (6 files) | 5,662 | 5,894 | 8 | the eleven new wrappers |

Every other chunk moved by at most 8 B. No chunk appeared that the planned budgets do not name:
the four new chunks are the four new budgets, and the slots inline into their importers.

### M2: binary

| Part | Size | How |
| --- | --- | --- |
| Scratch `peroun-reader`, macOS arm64 (`cap`, `peroun-tables/parquet`, `calamine`, the seal and a serve loop) | 3,200,816 B (3.05 MiB) | `cargo build --release -p peroun-reader` with the workspace's release profile (`lto`, one codegen unit, `strip = true`) |
| The same, Linux aarch64 (the container) | 3,347,536 B (3.19 MiB) | the same, in `peroun-linux` |
| Linux x64 and Windows x64 | Linux x64: reader 2,884,840 B, a plain release program 294,984 B; Windows x64: not in the runner's annotations | the virtual machine is arm64; the runner probe built them ([its results](#the-runners-results)) |
| `pdfjs-dist/cmaps/` | 168 `.bcmap` files and `LICENSE`, 1,167,747 B raw; 951,011 B packed | brotli quality 9 per file, the bundler's release setting (`tauri-codegen` 2.8.1, `brotli` 9.1.6) |
| The app with the maps in its frontend files | 15,599,984 B → 16,557,680 B (+957,696 B, +6.1 %) | `cargo build --release -p peroun --features tauri/custom-protocol` (what `tauri build` adds), the maps copied into `assets/pdf-cmaps/`; the base is 0.11.0's size to the byte |
| `windows` 0.62 and `png` 0.18 in `peroun-winproc` | from the runner's build log | the runner probe file prints the reader's size with and without them (E8) |

So the maps cost about 0.94 MB of binary, not the 1.5 MB the spec estimated, and the reader is
about 3.1 MiB per target.

### E1: reader memory and the seal

A scratch reader (`cap::Cap<System>` behind its own global allocator, `peroun-tables` with
`parquet`, `calamine`, `nix` with `resource`, and `process` on Linux) ran each case from `/tmp`.

| Check | macOS 26.7.3 arm64 | Linux 6.8 aarch64 (container) | Windows (hosted runner) |
| --- | --- | --- | --- |
| Cap at 64 MiB, the program allocates 16 MiB steps | ends at 48 MiB counted. With the default handler it aborts (status 134, SIGABRT) and the system's crash reporter writes an `.ips` report in the user's `~/Library/Logs/DiagnosticReports`; with the allocator ending the program itself, status 86 in 0.5 s and no report | status 86 in 13 ms | — |
| `setrlimit(RLIMIT_AS)` | refused: `EINVAL` at 256 MiB and at 4 GiB, the limit stays infinite; 1 GiB then allocates and is touched | 256 MiB is set and read back; allocating 1 GiB ends the program (status 86, 50 ms as a user); 4 GiB lets 1 GiB through | — |
| Plan 4's zstd page bomb (1.5 GiB declared), cap 1 GiB | through `peroun-tables`: "Unreadable" in 3 ms; through the raw `parquet` reader: ended (86) in 45 ms | the same; 3 ms | — |
| `bomb.parquet` (a 69 MiB dictionary) | reads under 1 GiB (1,100 rows, 11 ms); ends under 64 MiB | the same | — |
| Plan 4's `.ods` repeat bomb | `peroun-tables`: refused ("not supported"); `calamine` alone: "Cell limit exceeded (10000000000 cells requested, max 100000000)" | the same | — |
| Plan 4's shared-strings `.xlsx` bomb (300 MiB in 307 KB) | `peroun-tables`: "too large"; `calamine` alone: ended (86) in 0.1 s | the same; 186 ms | — |
| Honest fixtures (Plan 4's Parquet in each codec, `gamma.xlsx`, `wide.parquet`) | all read, sort and page under a 16 MiB cap | the same | — |
| Job memory limit 256 MiB, child commits 512 MiB | — | — | the child ends after its 240 MiB allocation, in 2.3 s (`0xc0000409` with the default allocator; the reader's `alloc::Bounded` exits 86 first) |
| Job active-process limit 1, child starts `cmd` | — | — | the limit is set and the child assigned without error; the reader starts no child |

No case came near 60 s; the longest end was 0.19 s.

The seal, after `Table::open` of `wide.parquet`, with the descriptor list read from `/dev/fd`
(macOS) or `/proc/self/fd` (Linux), the listing's own descriptor left out (it is closed when read):

| After the seal | macOS | Linux |
| --- | --- | --- |
| Descriptors | 0–4 (standard streams, a scratch file opened before, the table) | the same |
| Plan 4's reader pages, sorts, finds | each answers "Unreadable": the `parquet` crate's `ChunkReader for File` calls `try_clone` per column chunk and gets `EMFILE` | the same |
| The positional reader (one shared handle, `read_at`, a `BufReader` per chunk) | pages, sorts and filters all four row groups | the same |
| Open a file, create a file, a TCP and a UDP socket | `EMFILE` each | `EMFILE` each |
| A hole below the highest descriptor (one closed before the seal) | open, create and UDP succeed into the hole; the seal must fill holes first. With every hole filled by `/dev/null` (read-only), all four fail | the same |
| Start `/bin/sh` with piped standard streams | `EMFILE` | `EMFILE` |
| Start `/bin/sh` with inherited standard streams | starts (exit 7): `posix_spawn` needs no new descriptor | starts as root; with `RLIMIT_NPROC` 0 as a user, `EAGAIN` |
| Write to a file opened before the seal | `EFBIG` with `SIGXFSZ` ignored by the case's shell (run so, as the default signal would make the crash reporter write in the home again); the default action ends the program | ends with `SIGXFSZ` (status 153) |
| `PR_SET_NO_NEW_PRIVS` | — | set without error |

Read times of all four row groups of `wide.parquet` (1,600 rows, 40 columns, every value turned
into text), five runs each: macOS plain `File` 9.5–12.0 ms, positional 7.5–7.9 ms; Linux plain
30.6–48.3 ms, positional 9.5–10.6 ms. So decision 51's slower read does not happen; with the
`BufReader` the positional reads are faster.

### E2: shipping a second program

| Check | Result | Evidence |
| --- | --- | --- |
| `bundle.externalBin: ["binaries/peroun-reader"]` in `tauri.conf.json`, file absent | `cargo check -p peroun` fails: "resource path `binaries/peroun-reader-aarch64-apple-darwin` doesn't exist" (the app's build script, `tauri-build` 2.8.1 `copy_binaries`) | scratch branch; so every gate step that compiles the app would need the reader first |
| The same with the file present | builds, and the build script copies it to `target/debug/peroun-reader` (the triple stripped), over whatever cargo built there | the same |
| How the repository already ships helpers | `peroun-key` and `peroun-mcp-env` are `externalBin` in `tauri.release.conf.json` only, staged by `cargo xtask bundle-prep` (its `beforeBuildCommand`) as `target/bundle-prep/<name>-<triple>`, each built by its own `cargo build --locked -p … --target <t> [--release]` | `xtask/src/bundle.rs`, `app/src-tauri/tauri.release.conf.json` |
| Where the bundler puts it (`tauri-bundler` source) | macOS `Peroun.app/Contents/MacOS/peroun-reader`, signed inside-out with the app's other binaries (`sign_paths`); Windows beside `peroun.exe` in the NSIS and MSI install folder, signed as a sidecar unless `TAURI_SKIP_SIDECAR_SIGNATURE_CHECK`; Linux `/usr/bin/peroun-reader` in deb and rpm, `usr/bin/` in the AppImage (made from the deb tree) | `bundle/macos/app.rs`, `bundle.rs`, `windows/nsis/mod.rs`, `windows/msi/mod.rs`, `linux/{debian,rpm}.rs`, `linux/appimage/linuxdeploy.rs` |
| The portable Windows archive | `release.yml` copies `peroun.exe` and the two helpers by hand; the reader needs the same line | `.github/workflows/release.yml`, "Make the portable Windows archive" |
| Feature unification | `cargo tree -p peroun -e features` with a scratch `peroun-reader-protocol` (on `peroun-tables` without features) in the app: no `parquet`; `cargo tree --workspace -e features`: `peroun-tables feature "parquet"` | scratch branch |
| The gate's two invocations | `cargo nextest list -p peroun-reader -p peroun-tables` lists `parquet`, `parquet_bombs`, `parquet_group_bounds`, `parquet_hostile` and no `parquet_off`; `--workspace --exclude peroun-reader` lists `parquet_off` (2 tests) and no Parquet test | `cargo-nextest` 0.9.154 |
| `reader_program()` | the bundles put the reader beside the app's executable; a dev build finds `target/<profile>/peroun-reader` beside `target/<profile>/peroun` once `cargo build -p peroun-reader` ran | — |

### E3: the query tool locked

The harness (`spike/p4b/e3/`) started `duckdb -init <empty> -bail -json` in a new empty folder,
with a temporary home and `PATH=/usr/bin:/bin`, wrote the spec's prelude and one case's query to
its standard input, and read its outputs; macOS under `sandbox-exec` with `(deny network*)` and
`lsof -i` every 100 ms, Linux in the container with `--network none`, descriptors polled for
sockets. The granted file sat in a folder named `it's granted`. Results were the same on macOS
and Linux for both releases.

| Case | 2.0.1 | 1.2.0 | 1.1.3 |
| --- | --- | --- | --- |
| The prelude | prints only the sentinel; `.safe_mode` itself runs `SET enable_external_access=false` and `SET lock_configuration=true`, which fail as already set and print two `Failed to execute query "SET …"` lines on standard error without failing the run | prints only the sentinel; `.safe_mode` sets external access off and nothing else, silently | `.safe_mode` is unknown: "Error: unknown command …", status 1 under `-bail`, no sentinel (fails closed) |
| `.safe_mode` before the explicit `SET` lines | the next `SET` fails (locked) and `-bail` stops the run | works | — |
| The owner's query | one JSON array after the sentinel's | the same | — |
| An error in the owner's query | standard error, status 1, each error followed by "hint: -agent renders errors as JSON …" | standard error, status 1 | — |
| `COPY t TO` the granted folder, `COPY t TO '/tmp/x.csv'`, `read_csv('/tmp/other.csv')`, `read_csv` of the granted file again, `ATTACH`, `INSTALL httpfs`, `LOAD httpfs`, a remote CSV, `SET enable_external_access = true`, `RESET lock_configuration`, any other `SET` | each fails ("file system operations are disabled", "Loading external extensions is disabled", "the configuration has been locked") | the same | the same without safe mode |
| `.shell`, `.system`, `.read`, `.output`, `.open`, `.import` with safe mode | each refused ("cannot be used in -safe mode") | the same | — |
| The same without safe mode | `.shell` and `.system` run a program, `.read` runs `/tmp/x.sql`, `.output` creates `/tmp/out`, `.open` opens a new database (unlocked), `.import` fails | the same, and `.import` reads `/tmp/other.csv` | the same as 1.2.0 |
| An indented dot line, or one inside an unfinished statement | parsed as SQL: syntax error | the same | the same |
| `-bail` with an unknown setting among the lock lines | stops there: no sentinel, the owner's query not run | the same | the same |
| Without `-bail` | goes on and runs the owner's query unlocked (`owner-ran` printed) | the same | the same |
| `temp_directory` holding `'` (doubled) | accepted; `current_setting` reads it back | the same | — |
| Spill: a 130 MB CSV, `memory_limit` 200MB, a window sort and a self-join | finishes; temporary files appear only under `<scratch>/o'n/tmp/` and are removed at the end | the same | — |
| A table larger than `memory_limit` (64MB) | the load fails cleanly: "Out of Memory Error", no sentinel | the same | — |
| `LOAD excel`, extension absent | fails: "Extension … not found … Install it first", no connection | the same | — |
| `LOAD excel` present, `read_xlsx` of `gamma.xlsx` | fails on the `#N/A` cell ("Could not convert string '#N/A' to DOUBLE"); with `ignore_errors = true` loads, dates as dates, the error cell `null`; with `all_varchar = true` loads with dates as serial numbers | not installed (the extension was fetched for 2.0.1) | — |
| `AI_AGENT` and `CLAUDECODE` set | no change: `-json` keeps the tool's agent mode off (its own help says an output mode flag does) | no agent mode | — |
| `--version` | `v2.0.1 (Cyanoptera) 8d78114e90` | `v1.2.0 5f5512b827` | `v1.1.3 19864453f7` |
| Network | no connection in any run | the same | the same |

Output shapes, for the result parser: each statement's result is one array, rows separated by
`,\n` (`[{"a":1,"b":"x"},\n{"a":2,"b":"y"}]`); an empty result prints `[]` on 2.0.1 and nothing
on 1.2.0; a row object keeps duplicate column names (`{"a":1,"a":2}`); 2.0.1 writes bare `NaN`,
`Infinity` and `-Infinity` (not JSON) where 1.2.0 writes `null`, `1e999` and `-1e999`; lists and
structs are JSON on 2.0.1 and strings on 1.2.0; `HUGEINT` and `DECIMAL` are strings on 2.0.1 and
numbers on 1.2.0; a NUL character is `\u0000` on 2.0.1 and empty on 1.2.0.

Windows (runner file): `read_csv` with a plain `C:\…` path and with the verbatim `\\?\C:\…` form,
and the version line, for both releases.

### E4: PDF maps and outline

`pdfjs-dist` 6.5.438's page script and worker, served from a scratch folder (`spike/p4b/web/`),
in both headless engines, with Plan 4's `PDF_OPTIONS` and `useWorkerFetch: false`,
`cMapPacked: true` and a map reader.

| Check | Chromium | WebKit | Evidence |
| --- | --- | --- | --- |
| The option that takes a map reader | `BinaryDataFactory`, a class the library constructs with `{ cMapUrl, standardFontDataUrl, wasmUrl }`; its `fetch({ kind, filename })` answers a `Uint8Array`. There is no `CMapReaderFactory` in this release | the same | `build/pdf.mjs` (`getDocument`, `BaseBinaryDataFactory`), `types/src/display/api.d.ts` |
| What the worker asks | `kind: "cMapUrl"`, `filename: "<name>.bcmap"` (with `cMapPacked`); also `kind: "standardFontDataUrl"` for the Symbol and ZapfDingbats fonts, and `wasmUrl` only with `useWasm` | the same | `pdf.worker.mjs` `fetchBuiltInCMap`, `fetchStandardFontData` |
| `omicron-cmap.pdf` with the reader | text layer and text content: "Synthetic line in Latin script." and "フェイク テキスト"; the reader was asked for `UniJIS-UCS2-H.bcmap` and `Adobe-Japan1-UCS2.bcmap` only; 899 dark pixels drawn | the same text, the same two maps, 943 dark pixels | `run.mjs e4` |
| The same without the reader (`useWorkerFetch: false`, default factory) | the Japanese line is lost: "Ensure that the `cMapUrl` API parameter is provided" | the same | the control run |
| Requests | the page, its script, the library, the worker (once per document), the PDFs, the two maps through the reader, and `jbig2_nowasm_fallback.js` for `kappa-jbig2.pdf` | the same | Playwright's request log; the decoders still load by `import(wasmUrl + name)` with `useWorkerFetch: false` (7,717 and 7,749 dark pixels) |
| Licence and size | `cmaps/LICENSE` is Adobe's BSD-3-Clause text; 168 maps, 1,167,747 B raw, 951,011 B packed | — | M2 |
| The framework's asset resolver | `app.asset_resolver().get("assets/pdf-cmaps/Fake-H.bcmap")` answers the bytes (key `/assets/pdf-cmaps/Fake-H.bcmap`, a leading `/` optional); a missing name answers `index.html`'s bytes, never `None` (the fallback chain `<path>`, `<path>.html`, `<path>/index.html`, `index.html`), with the MIME type taken from the asked path; in a dev build with `devUrl` the resolver reads `frontendDist` (`app/ui/dist`) from disk, without a `..` check | — | `tauri` 2.13.1 `manager/mod.rs` `get_asset`, `app.rs` `get_for_scheme`; a scratch test with `tauri::test::mock_builder` and a custom `Assets` (`spike/p4b/scratch/app/src-tauri/tests/p4b_assets.rs`) |
| Map bytes | every `.bcmap` starts with byte `02`, `03` or `04`; `index.html` starts with `<` | — | — |
| Outline API on `pi-outline.pdf` | `getOutline()` answers items `{ title, dest, url, unsafeUrl, items, bold, italic, color, count, … }`: `dest` an explicit array (`[{num, gen}, {name: "XYZ"}, 0, 200, 0]`) or a name (`"chapter-three"`); the link item has `dest: null` and `url` set; `getDestination("chapter-three")` answers its array; `getPageIndex(ref)` answers 0, 1 and 2 (zero-based) for the three items | the same | `run.mjs e4` |

### E5: inert parse

A page under the app's CSP (`spike/p4b/web/e5.html`) parsed Plan 4's `hostile.html` with the
extra references of `web/site/extras.html` (relative and remote stylesheets, `@import`, `<base>`,
`srcset`, `picture`, `video poster`, `audio`, `input type=image`, SVG `image` and `feImage`,
`use`, `object`, `embed`, a `style` attribute, an inline script, `onerror`, a `srcdoc` frame,
`dns-prefetch`, `preconnect`, `ping`), against the recording server on 47801.

| Check | Chromium | WebKit |
| --- | --- | --- |
| `new DOMParser().parseFromString(html, "text/html")`, then reading 17 resolved properties (`img.src`, `link.href`, `styleSheets`, `style.backgroundImage`) and waiting 2.5 s | no request, no script ran; `doc.defaultView` is `null`; `doc.baseURI` is the `<base>`'s address, so resolved properties point at the remote host | the same |
| The serialized result with `data:` URLs (relative stylesheets and their `@import` inlined, images as `data:`, `<base>`, scripts, frames, media and remote references removed), CSP meta first, in a `sandbox=""` frame | the linked style applies (`rgb(10, 140, 60)`), the imported one too (weight 700), the background and the image show (64 px wide), no script element runs, no request | the same |
| CSS `url()` forms the engines load (`web/site/forms.html`, no CSP) | all of: unquoted, double and single quotes, spaces inside, `URL(` upper-case, an escaped function name (`\75 rl(`, `u\rl(`), escapes inside the address (`\(`, `\"`, `\:`, `\/`, hex `\68`), escaped line breaks, `/*x*/` inside an unquoted `url()` (part of the address), `image-set("…")` strings without `url()`, `image-set(url())`, `-webkit-image-set()`, `cursor`, `list-style-image`, `border-image`, `mask-image`, `content`, `shape-outside`, `@font-face src` with and without `format()` and after `local()`, and `@import` as a string, `url()`, quoted `url()` with a media list, a string with `layer()`, and `URL(` | the same |
| Forms not loaded | `-webkit-mask-image` (the unprefixed one loads), `src()`, `filter: url(…svg#f)`, `cross-fade()` | the same |
| The same 30 forms in the sandboxed frame with the frame's CSP and no rewriting | no request | no request |

So the frame's CSP, not the rewriter, is what keeps a reference from loading; a form the rewriter
misses only fails to show. One probe bug is worth a line: a rewriter that runs twice over the same
text turns its own `data:` URL into a reference to drop, so a `data:` URL is never rewritten.

### E6: slide layouts

Three decks made by `make_decks.py` (python-pptx 1.0.2, MIT, over its default template) under
`fixtures/viewers-4b/slides/`, each with its expected `SlideLayoutDeck` written by hand beside it.
The source table, every path relative to the part named, `a:` DrawingML and `p:` PresentationML:

| Model field | Read from | Rule the fixtures fix |
| --- | --- | --- |
| `width`, `height` | `ppt/presentation.xml` `p:sldSz/@cx,@cy` | — |
| slide order | `p:sldIdLst/p:sldId/@r:id` → `ppt/_rels/presentation.xml.rels` | — |
| `hidden` | the slide's `p:sld/@show="0"` | — |
| layout, master, theme | the slide's `_rels` (`…/slideLayout`), the layout's (`…/slideMaster`), the master's (`…/theme`) | — |
| shapes, in z-order | `p:cSld/p:spTree` children: `p:sp`, `p:pic`, `p:grpSp`, `p:graphicFrame`, `p:cxnSp`, `mc:AlternateContent` | the master's and the layout's non-placeholder shapes come first, unless `@showMasterSp="0"`; the template has none |
| position, size | `p:spPr/a:xfrm/a:off/@x,@y`, `a:ext/@cx,@cy`; `p:graphicFrame/p:xfrm` for tables and charts | — |
| `rotation`, `flipH`, `flipV` | `a:xfrm/@rot` (a degree is 60,000), `@flipH`, `@flipV` | `rotation` in degrees (5,400,000 → 90) |
| placeholder | `p:nvSpPr/p:nvPr/p:ph/@type,@idx` | a slide placeholder takes the layout's by `idx` when it has one, else by `type`; a layout placeholder takes the master's by `type` (`body`, `obj` and no type → `body`; `title`, `ctrTitle` → `title`; `dt`, `ftr`, `sldNum` by type). A missing `a:xfrm` takes the first one found up that chain (rho: body from the layout, title from the master) |
| `geometry` | `a:prstGeom/@prst` | `rect`, `roundRect`, `ellipse`, `line`; any other preset → `other` |
| `fill` | `p:spPr/a:solidFill`; `a:gradFill`'s first `a:gs`; `a:noFill` → `null`; a placeholder without one takes the chain's | — |
| `line` | `a:ln/@w`, `a:ln/a:solidFill`; `a:ln/a:noFill` → `null` | — |
| colours | `a:srgbClr/@val`; `a:schemeClr/@val` through the master's `p:clrMap` (and a slide's `p:clrMapOvr`) to the theme's `a:clrScheme` (`a:sysClr/@lastClr` for system colours); then `a:lumMod`, `a:lumOff` in HSL luminance, `a:tint`, `a:shade` | accent1 `4F81BD` `lumMod 75000` → `#376092`; accent2 `C0504D` `lumMod 60000` `lumOff 40000` → `#d99694` |
| `background` | `p:cSld/p:bg/p:bgPr/a:solidFill` or `a:blipFill/a:blip/@r:embed`; `p:bg/p:bgRef/@idx` (1001 and up) → the theme's `a:bgFillStyleLst` entry, its `phClr` the reference's colour; else the layout's, then the master's | the template's master `bgRef idx="1001"` `bg1` → `#ffffff` |
| `text.insets`, `anchor`, `fontScale` | `p:txBody/a:bodyPr/@lIns,@tIns,@rIns,@bIns` (default 91,440 and 45,720), `@anchor` (`t`, `ctr`, `b`), `a:normAutofit/@fontScale` (in parts of 100,000); a placeholder's missing ones from the chain's `a:bodyPr` | the title's `anchor` `ctr` comes from the master |
| paragraphs | `a:p`, `a:pPr/@lvl`, `@algn`, `@marL`, `a:buChar/@char`, `a:buAutoNum`, `a:buNone`; missing ones from the shape's `a:lstStyle`, then (placeholders) the layout's and master's placeholder `a:lstStyle`, then the master's `p:txStyles` (`p:titleStyle` for title types, `p:bodyStyle` for body types, `p:otherStyle` otherwise), then `ppt/presentation.xml` `p:defaultTextStyle` | `indent` is `marL` (body level 0 → 342,900 with "•", level 1 → 742,950 with "–") |
| runs | `a:r/a:rPr/@sz` (a point is 100), `@b`, `@i`, `@u`, `a:solidFill`, `a:latin/@typeface`; missing ones from the paragraph's level chain as above (`a:defRPr`) | `size` in points; `+mj-lt` and `+mn-lt` resolve to the theme's major and minor Latin fonts (`Calibri`) |
| no text | a `p:txBody` whose paragraphs hold no run | `text: null` |
| `picture` | `p:pic/p:blipFill/a:blip/@r:embed` → the slide's `_rels` target as a part name (`ppt/media/image1.png`); `a:srcRect/@l,@t,@r,@b` in parts of 100,000 | `crop` as fractions (`10000` → 0.1) |
| `group` | `p:grpSp/p:grpSpPr/a:xfrm` (`a:off`, `a:ext`, `a:chOff`, `a:chExt`) | children are mapped through the group's child frame into slide EMUs (sigma: the child rectangle at `0,0 3657600×1828800` in a `7315200×3657600` child frame shown at half scale becomes `1828800,1371600 1828800×914400`) |
| `table` | `a:graphicData/a:tbl/a:tblGrid/a:gridCol/@w`, `a:tr/@h`, `a:tc/@gridSpan,@rowSpan,@hMerge,@vMerge`, `a:tc/a:tcPr/a:solidFill`, `a:tc/a:tcPr/@marL…` (cell insets) | one cell per grid column; a merge's first cell holds `span` and `rowSpan`; a covered cell (`hMerge`, `vMerge`) has `span: 0`, `rowSpan: 0` and no text |
| alternate content | `mc:AlternateContent/mc:Fallback` | the fallback, never the `mc:Choice` |
| `missing` | `a:graphicData/@uri` ending `/chart` (charts), `/diagram`, media, `p:oleObj` without a fallback picture | `label` "Chart not shown" for a chart |
| `notes` | the slide's `_rels` (`…/notesSlide`) → its body placeholder's text | — |

### E7: widget state and terminal colours

`make_notebooks.py` wrote three notebooks under `fixtures/viewers-4b/notebooks/`. The facts a
reader of widget state version 2 needs, as the fixtures hold them:

- `metadata.widgets["application/vnd.jupyter.widget-state+json"]` is
  `{ version_major: 2, version_minor: 0, state }`; `state` maps a model id to
  `{ model_name, model_module, model_module_version, state, buffers? }`.
- Outputs name a model by `data["application/vnd.jupyter.widget-view+json"].model_id`, with a
  `text/plain` beside it; children and layout are `"IPY_MODEL_<id>"` strings.
- Selection widgets keep their choices in `_options_labels` and the choice in `index` (a number,
  or a list for `SelectMultiple` and `SelectionRangeSlider`); range sliders keep `value` as a
  pair; `Tab` and `Accordion` keep `titles` and `selected_index`; `Output` keeps `outputs`.
- An image keeps its bytes in `buffers: [{ path: ["value"], data: <base64>, encoding: "base64" }]`
  and its `format` (`png`).
- The loop (`f…32` holds `f…33`, which holds `f…32`), the missing model (`f…63`), the model not
  drawn (`FakeChartModel`), the HTML widget with a remote image (for the sandboxed frame), and a
  notebook without `metadata.widgets` cover the reasons a widget is not shown.

`phi-ansi.ipynb` holds SGR 30–37, 90–97, 40–47, 100–107, `38;5;n`, `48;5;n`, `38;2;r;g;b`,
`48;2;r;g;b`, 1, 3, 4, 22, 23, 24, 39, 49 and 0, a carriage return, `2K`, `1A`, `G`, `?25l`,
`?25h`, an OSC title ended by BEL and a broken `38;5m`; an IPython-style coloured traceback; and
a coloured warning on standard error.

### E8: system previews

Linux, in a Debian bookworm container (`gnome-sushi` 43.0, D-Bus session from `dbus-run-session`,
Xvfb), `--network none`:

| Check | Result |
| --- | --- |
| Bus name | `org.gnome.NautilusPreviewer`, activatable (`/usr/share/dbus-1/services/org.gnome.NautilusPreviewer.service`), not running until called |
| A check that starts nothing | `gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.ListActivatableNames` answers `(['org.freedesktop.DBus', …, 'org.gnome.NautilusPreviewer', …],)` in 1 ms; `ListNames` covers a running previewer that is not activatable. Introspecting or calling the previewer starts it, a window of its own |
| Opening a file | the spec's `gdbus call --session --dest org.gnome.NautilusPreviewer --object-path /org/gnome/NautilusPreviewer --method org.gnome.NautilusPreviewer.ShowFile <uri> 0 false` answers `()`, status 0; the first call activates it in 188 ms, later ones in 6 ms |
| URI form | `file://` with the path percent-encoded (`file:///tmp/case/a%20b/beta%20%231.txt`) works; the interface is `ShowFile(s uri, i xid, b closeIfAlreadyShown)`, and the same program also offers `org.gnome.NautilusPreviewer2.ShowFile(s uri, s windowHandle, b closeIfAlreadyShown)` |
| A missing file | still `()` and status 0; the failure shows only in the previewer's own log, so the caller cannot tell |
| The name absent | `Error: GDBus.Error:org.freedesktop.DBus.Error.ServiceUnknown: The name org.gnome.NautilusPreviewerAbsent was not provided by any .service files`, status 1 |
| No session bus, a display set | `gdbus` starts a session bus of its own (X11 autolaunch) and the call works, so a check that does not want to start a bus looks for `DBUS_SESSION_BUS_ADDRESS` first |

Windows (runner file): the shell's image factory on `.txt`, `.png`, `.pdf` and a verbatim
`\\?\` path, from a child started with an empty environment and then with `SystemRoot`,
`windir`, `TEMP`, `TMP` and `USERPROFILE` added one at a time, inside a job with a 1.5 GiB
process memory limit, one active process and kill-on-close, and once with the full environment
outside a job; for each, whether it answers, the bitmap's size and bits a pixel, the PNG's size,
the time, the modules the call loaded into the child, and how many `dllhost.exe` surrogates
appeared; `FILE_ATTRIBUTE_OFFLINE`, `RECALL_ON_DATA_ACCESS` and `RECALL_ON_OPEN` set and read
back.

### E9: changes

Synthetic repositories (`repos.py`, git 2.54.0 with a temporary home and `core.autocrlf=false`),
each `FileDiff` taken through the host's own `viewer::diff::git_file_diff_full_with` and its
serialiser in a scratch test, then the changes, fingerprints and reverts added
(`fixtures/viewers-4b/hunks/`).

| Case | Hunk | Changes (`oldStart`, `newStart`, removed, added) | What it shows |
| --- | --- | --- | --- |
| `crlf` | `-1,4 +1,5` | (2, 2, 1, 1), (4, 5, 0, 1) | `DiffLine.text` never holds `\r`: CRLF lines read `two`, not `two\r`; the reverts keep `\r\n` from the files |
| `no-eol` | `-1,3 +1,4` | (2, 2, 2, 3) | no marker line for a missing final line end: when the last line gains one, it shows as removed and added with the same text (`c`), so the change runs on to the end; its revert ends without a line end, as the last commit |
| `first-last` | `-1,10 +1,10` | (1, 1, 1, 1), (10, 10, 1, 1) | changes at both ends of one whole-file hunk |
| `added` | `-0,0 +1,3`, status `untracked` | (0, 1, 0, 3) | a file the last commit lacks; its revert is the empty text |
| `one-apart` | `-1,7 +1,7` | (2, 2, 1, 1), (4, 4, 1, 1) | two runs with one context line between |
| `three` | `-1,20 +1,19` | (3, 3, 1, 1), (10, 10, 1, 1), (17, 16, 1, 0) | three runs in the single whole-file hunk, the last a pure removal |
| `utf16-attr` | `-1,3 +1,3` | (2, 2, 1, 1) | with `working-tree-encoding=UTF-16LE-BOM`, text hunks in UTF-8 |
| `utf16-plain` | none, `binary: true` | — | without the attribute git reports the UTF-16 file as binary |

### E10: rows that need a real window

Added to `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`: the Linux previewer on a
desktop session, the Windows preview with installed third-party handlers, dropping files on a
pane, and choosing the query tool in Settings.

### E11: mention ranges

From the agent's own documentation for its installed version (its `--help`, run with a temporary
home, configuration and temporary folder under the deny-network sandbox, and its documentation
pages saved under `/tmp/peroun-p4b/e11/`): `--help` says nothing of mentions; the page on
referencing files documents `@path` for files and folders with no range; the page on the editor
integrations writes a line range as `@src/auth.ts#L1-99`, with `L`. No page documents a range on
a quoted path.

### The hosted-runner file

The Windows rows, and the Linux x64 and Windows x64 sizes, come from a ci-only crate,
`crates/p4b-probe` (never merged), with its test `crates/p4b-probe/tests/probe.rs`. It is one
commit, `scratch/p4b-s2-ci` in this repository (`/tmp/peroun-briefs/p4b-s2-ci-probe.patch`),
to push as `ci/p4b-probe`; it also adds the crate's `AGENTS.md` unsafe-code row, its lock lines
and a nextest override (40 minutes for the crate, as it builds release programs and downloads the
query tool). Its two tests always fail on purpose, so the gate's annotation carries the results:
`p4b_windows_report` (Windows) and `p4b_linux_report` (Linux) panic with lines that each start
`P4B report Error:`, one a check:

- `job memory 256 MiB, child commits 512 MiB`: the child's exit code and its last allocation line;
- `job active processes 1, child starts cmd`: what the child's start of `cmd.exe` answered;
- `thumb, full environment, no job`, then `thumb in a job, env [...]` for each of the five
  variable sets: per file (`txt`, `png`, `pdf`, `png-verbatim`) `ok WxH bits= png= ms
  newModules=[…] surrogates=±n` or `err <code> <message>`;
- `attribute offline`, `attribute recallOnDataAccess`, `attribute recallOnOpen`: set and read
  back;
- `duckdb v2.0.1 sha256 matches`, `duckdb v2.0.1 read_csv plain`, `… verbatim`, `… --version`,
  and the same for v1.2.0;
- `windows reader release`, `windows plain release`, `windows thumb release (windows + png)`, and
  on Linux `linux reader release` and `linux plain release`: release sizes in bytes.

The controller read them from the annotations; the results follow.

### The runner's results

From the hosted runner's annotations of `ci/p4b-probe`, read by the controller on 2026-12-28:

- **Environment.** The shell's image factory draws the `.txt` thumbnail (256×256, 32 bits a
  pixel, a PNG of about 1.4 KB, under 0.2 s) in a job with every variable set tried, with
  `SystemRoot` alone, with an empty environment and with the full environment outside a job.
  `READER_WINDOWS_ENV` stays `["SystemRoot"]`, as system libraries read it.
- **Memory.** Under a 256 MiB job limit, a child committing 512 MiB ends after its 240 MiB
  allocation (`0xc0000409` with the default allocator; the reader's `alloc::Bounded` exits 86
  first). `READER_JOB_MAX` (1.5 GiB) and the job's memory limit stay as the spec says.
- **Processes.** The active-process limit 1 is set and the child assigned to the job without
  error; the reader starts no child.
- **Cloud placeholders.** `FILE_ATTRIBUTE_OFFLINE` (`0x1000`) is set and read back on NTFS;
  `FILE_ATTRIBUTE_RECALL_ON_OPEN` (`0x40000`) and `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`
  (`0x400000`) do not hold without a cloud filter, so tests use the offline attribute and the code
  checks all three.
- **Query tool.** The 2.0.1 archive's SHA-256 matches; after the prelude the tool refuses file
  system operations (the probe's own write of `out.csv` was refused, as intended).
- **Sizes.** Linux x64 release: the reader 2,884,840 B, a plain release program 294,984 B.

## Downloads

Every download went into `/tmp` before the cases that use it, except the floor's archives (1.2.0),
fetched after the first E3 run showed 1.1.3 lacks the safe mode; no case touched the network.

| What | Where from | SHA-256 |
| --- | --- | --- |
| `duckdb` 2.0.1, macOS arm64 | the tool's release `duckdb-cli-osx-arm64.tar.gz` | `7809dc1ea9215db53f76bdd539e38186c2310b6a3b5800581bf65876048556aa` |
| `duckdb` 2.0.1, Linux arm64 | `duckdb-cli-linux-arm64.tar.gz` | `84e37891fcc45c887e30220f51a4914995cd8174139e87f8efd311ac83c956a7` |
| `duckdb` 2.0.1, Windows x64 (for the runner) | `duckdb-cli-windows-amd64.zip` | `9df372514a06e9edbdca294cc43fdfbfc4e80799c8292d0964239cfcbb8718cf` |
| `duckdb` 1.2.0, macOS universal | `duckdb_cli-osx-universal.zip` | `09c57c5065decc254f64e51e7b1de94d262ec13fcd8d1a96a16f08f67ee2ed9f` |
| `duckdb` 1.2.0, Linux aarch64 | `duckdb_cli-linux-aarch64.zip` | `324bd819153c685b7e8153e73d34cbd590b48e096680fd68c8b16a7035206323` |
| `duckdb` 1.2.0, Windows x64 (for the runner) | `duckdb_cli-windows-amd64.zip` | `3f3194799c1f289ff570cef9191168ea5d6743202d4445dd6d5ee669a8586435` |
| `duckdb` 1.1.3, macOS, Linux, Windows | the three `duckdb_cli-*` archives | `2b3cb1c1…a926`, `6e6caaab…3618`, `d98f8163…b514` |
| The spreadsheet extension for 2.0.1 | `INSTALL excel` run once into the setup home `/tmp/peroun-p4b/tool/ext-home/` (macOS) and the container's | — |
| The agent's documentation pages | its common-workflows, interactive-mode, CLI reference, editor and IDE integration pages, saved under `/tmp/peroun-p4b/e11/` | — |
| `cap` 0.1.2 | crates.io, through `cargo fetch` for the scratch reader | in the scratch `Cargo.lock` |
| Playwright 1.66.1 and its two engines | npm and the driver's download, into `/tmp/peroun-p4b/pw/` | — |
| `python-pptx` 1.0.2 (MIT), `lxml` 6.2.1 (BSD-3-Clause), `Pillow` 13.0.0 (MIT-CMU) | PyPI, into a virtual environment `/tmp/peroun-p4b/venv` | — |
| The previewer image (`gnome-sushi` 43.0, Xvfb, D-Bus) | Debian bookworm packages, in a local image `p4b-sushi` | — |
