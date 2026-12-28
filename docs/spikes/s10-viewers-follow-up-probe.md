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
| Linux x64 and Windows x64 | not built here | the virtual machine is arm64; the runner probe reports both (E1's runner file) |
| `pdfjs-dist/cmaps/` | 168 `.bcmap` files and `LICENSE`, 1,167,747 B raw; 951,011 B packed | brotli quality 9 per file, the bundler's release setting (`tauri-codegen` 2.8.1, `brotli` 9.1.6) |
| The app with the maps in its frontend files | 15,599,984 B → 16,557,680 B (+957,696 B, +6.1 %) | `cargo build --release -p peroun --features tauri/custom-protocol` (what `tauri build` adds), the maps copied into `assets/pdf-cmaps/`; the base is 0.11.0's size to the byte |
| `windows` 0.62 and `png` 0.18 in `peroun-winproc` | from the runner's build log | the runner probe file prints the reader's size with and without them (E8) |

So the maps cost about 0.94 MB of binary, not the 1.5 MB the spec estimated, and the reader is
about 3.1 MiB per target.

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
