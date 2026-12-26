---
id: P5-S1
title: "Editor probe"
plan: plan-5-editor
status: done
depends_on: [P4-T19]
test_commit: null
feat_commit: 5670c2ee12346d80411760cfccfdc809f8f91840
---

# P5-S1: Editor probe

Lane 0, first. Plan: `docs/plans/plan-5-editor.md`. The editor leans on facts that decide the
interfaces the blind tests use and are not documented well enough to write them from: the real
build's chunks and the room in the first one, the editor library in the test DOM and in both
engine stand-ins under the app's CSP, its key bindings against the app's, an atomic replace on
three systems, language servers' child processes, and the output shapes of `git grep` and
`git status`. This probe measures first, then records each check, makes the synthetic fixtures
and the fake language server the lanes share, and applies its rulings.

**Files:** `docs/spikes/s7-editor-probe.md`; `fixtures/editor/**` with `fixtures/editor/README.md`
(what each file is and the script that made it); `fixtures/editor/fake-lsp.mjs` (a scripted
language server, below); throwaway pages, builds and repositories under `spike/p5/` (ignored by
git) or `/tmp`; with the rulings, the spec's "Amendments from P5-S1", the plan and the task files
they touch; the rows that need a real app window in
`docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`.

## Rules

1. Synthetic content only. Every fixture is made by a script whose source goes into the fixtures
   README: one short text per encoding (UTF-8, UTF-8 with BOM, UTF-16 LE, UTF-16 BE) and per line
   end (LF, CRLF, mixed CRLF and LF, a bare CR, no final line end), a file with U+202E and U+200B,
   a file with invalid UTF-8 bytes, a script that builds a hostile repository (`core.fsmonitor`,
   `diff.external`, a textconv driver, `core.pager` and a clean filter, each pointing at a marker
   script), and a script that builds a synthetic repository of 100,000 small files. Each committed
   file under 200 KB; the large repository is made in `/tmp`, never committed.
2. **Measurements first** (M1–M3), before any check, so a ruling on budgets or dependencies reaches
   P5-T02 before anything is built on it.
3. The engines: the browser demo build served locally to the test browser driver's two engines,
   headless (one of the Windows webview's family, one of the macOS and Linux webviews'), and the
   test DOM of the UI tests. No app window opens and no browser window shows: the owner's rule is
   that the active window never changes. Every check that needs the real app (menu Undo and Redo,
   composition input, the screen reader, ⌘Q, the window's close button, a rename over a file
   another program holds open on Windows) becomes a P2-T16 row, and the stand-in results are noted
   as hints.
4. No network beyond installing the language servers for M-rows into `/tmp` (`npm`, `pip`, a
   `dotnet` tool, `rustup`); nothing in the probe calls a model.
5. Record the versions: system, the bundler, the test DOM, the driver and its engines, git, `node`,
   the editor library packages, each language server.

## The fake language server

`fixtures/editor/fake-lsp.mjs`, run as `node fake-lsp.mjs <scenario.json>`, with no dependencies.
It speaks the protocol on standard input and output and does what its scenario says, so the
client's tests need no real server. The scenario is a JSON object; every key is optional:

| Key | Effect |
| --- | --- |
| `capabilities` | the `capabilities` object it answers to `initialize` (default: incremental sync, hover, definition, completion with trigger `.`) |
| `replies` | an object from a method name to the `result` it answers (`textDocument/hover`, `textDocument/definition`, `textDocument/completion`, `completionItem/resolve`) |
| `delayMs` | an object from a method name to a delay before answering |
| `onOpen` | a list of messages it sends after each `didOpen` (`publishDiagnostics`, `$/progress`, `window/logMessage`, or a request such as `workspace/applyEdit`) |
| `requests` | a list of requests it sends to the client after `initialized`; their answers are logged |
| `raw` | a list of byte strings (with `\r\n`) it writes as they are after `initialized`: oversized, missing or repeated `Content-Length`, non-ASCII headers, split frames |
| `stderr` | a number of bytes of error output it writes at start |
| `child` | `true`: it starts a child process that sleeps, and logs the child's id |
| `exitOn` | a method after which it exits with code 3 |
| `ignoreShutdown` | `true`: it never answers `shutdown` and ignores `exit` |
| `noRead` | `true`: after `initialized` it stops reading its input (so the client's writes back up) |
| `log` | a path where it appends every message it receives, one JSON line each, and every answer it gets to its own requests |

## Checklist

Each line is a row in the results table: check, result per engine or system, evidence.

### Measurements (first)

- [x] M1 **Chunks and room.** A scratch build of P5-T02's planned import graph on a scratch branch:
  the three chat parts lazy (`chat/QueueList`, `chat/QuestionCard`, `chat/DiffView`), the
  placeholders of P5-T02 with `EditorView` loading the chosen library set through a dynamic
  `import("./library")` and the language glue through `import("./lsp/editorLanguage")`,
  `ExplorerPanel`, `SearchPanel`, `QuickOpen`, `LanguageSettings` and `ChangesView` importing
  `editor/editorApi.ts`, `EditorView` importing Plan 4's `viewer/code/changes/model.ts`,
  `viewer/code/lines.tsx` and (for its compare dialog) `changes/HunkView.tsx`, `ExplorerPanel`
  importing `viewer/viewerApi.ts` and `changes/visible.tsx`, `SearchPanel` importing
  `changes/visible.tsx`, and `UnsavedDialog` lazy. List every emitted JavaScript file (`.js`,
  `.mjs`) with its gzip -9 size and whether it is initial; the initial JS before and after; confirm
  the moves free at least 1,792 B (measured 2,013 B in the spec) and that the placeholders add at
  most 0.4 KiB. Every non-initial file must match a budget the spec names (`editorLibrary` by the
  chunk-naming function, `editorShared` for the shared wrappers and change parts); any other becomes
  a ruling (a name or a budget) before P5-T02.
- [x] M2 **Library versions.** For each package in the spec's dependency list, the newest release
  at least 14 days old on the day P5-T02 starts, its licence and date (on 2026-12-26 that was
  `@codemirror/view` 6.44.3, not the 6.44.5 the spec measured); the chosen set measured again at
  those versions (spec: 112.3 KiB); the budget of 118 KiB confirmed or ruled.
- [x] M3 **Binary growth.** A release build of the app with `peroun-edit` and `peroun-lsp`
  dependencies added as P5-T02 will add them (`sha2`, `tempfile` as a normal dependency, `url`,
  `serde_json`), against 0.7.0 on macOS arm64; `cargo deny check` passes.

### Checks

- [x] E1 **The library in the test DOM.** In the UI tests' DOM (the version `app/ui` uses): mount
  an editor view with the chosen set; dispatch edits; run a key through its key map (the
  library's `runScopeHandlers`); read line decorations, gutter markers and block widgets from the
  rendered DOM; open the search panel; open the completion list with a source that answers at
  once. Record what works and what needs layout the test DOM lacks (coordinates, scrolling into
  view, hover), so the task files' tests use only paths that work; if a helper is needed, its
  interface goes into P5-T02 (`tests/helpers/editor.ts`).
- [x] E2 **The library in both engines under the CSP.** On the demo build: styles injected without
  a CSP report, typing, selection, undo through the `beforeinput` event `historyUndo`, the search
  panel, a 10 MiB file opened and scrolled (time to first paint, frame times), a 10 MiB file that
  is one line and a 10 MiB file of 1 MB lines (does the window stall; ruling: the line length past
  which a file is viewed, not edited, default 100,000 characters), the accessibility tree showing
  a labelled text box.
- [x] E3 **Tokens as decorations.** A 1 MB TypeScript file: time from an edit to new tokens from
  the `codeTokens` worker; tokens mapped through edits meanwhile keep their places; 50,000 lines
  scroll without long frames; the time to rebuild the decorations of the viewport against the
  whole document on 50,000 lines.
- [x] E4 **Key collisions.** Every binding of the library's default, history, search, completion
  and lint key maps, and its mouse gestures (Mod-click, Alt-drag, which Linux desktops take for
  moving windows), against the app's keys (`keyboard.ts` and the native menu's accelerators) on
  macOS and on Windows and Linux; a ruling per collision (the app's key wins, the editor binding's
  replacement if any), written into P5-T08's key table.
- [x] E5 **Atomic replace.** On macOS and in the Linux container: a rename over a file another
  process holds open; mode bits kept; a symbolic link kept; a file with a second hard link (refused
  on Unix; what Windows does); a read-only file; a full disk (a small `tmpfs` in the container)
  leaves the old file and no temporary file; the folder flush. In `cargo xtask windows-check` what
  it can run; the rows that need Windows itself (a rename over a file held open without delete
  sharing, the read-only attribute) go to P2-T16.
- [x] E6 **Server processes (Unix).** Windows is ruled already: a job object through
  `process-wrap` (Apache-2.0 OR MIT), since a `.cmd` shim's `node` outlives `cmd.exe`. With the
  fake server (`child: true`) and with installed servers (`typescript-language-server`,
  `basedpyright-langserver`, `rust-analyzer`, `clangd`) on macOS and in the Linux container: after
  `shutdown`, `exit` and a kill of the parent, which child processes remain. Ruling for Unix:
  `process-wrap`'s process group (no `unsafe` in Peroun's code) or a known limit.
- [x] E7 **Servers start.** Each table program installs with the spec's command into `/tmp` and
  answers `initialize` from the table row's arguments; record versions to pin in `cargo xtask lsp`,
  install time, time to the first diagnostic on a two-file sample, and resident memory after it;
  which `csharp-ls` versions run on this machine's SDK 8 (0.16.0 expected) and which SDKs the CI
  runner has; what the TypeScript server does when a project's own `node_modules/typescript` is
  version 7. No ruling on cheapness (the language tasks decide); the records go to them.
- [x] E8 **`git grep`.** On the 100,000-file repository: time to 2,000 matches through the bounded
  prefix reader, the record shape of `-z -n --column` (and of `-o` for regular expressions),
  `--column` as a byte offset, `--no-index --exclude-standard` outside a work tree, `:(glob)`
  pathspecs, a query starting with `-` after `-e`; the hostile repository runs no marker.
- [x] E9 **`git status`.** `--porcelain=v2 -z --untracked-files=all --ignored=matching
  --find-renames`: the record shapes for staged, unstaged, both, renamed, copied, conflicted,
  untracked and ignored paths, an ignored folder as one entry, a repository before its first commit;
  the order of the records (changes and conflicts, then untracked, then ignored?);
  `GIT_OPTIONAL_LOCKS=0` leaves the index file's time unchanged; time on the large repository.
- [x] E10 **Quit and close.** From the framework's source and its mock runtime: which of ⌘Q, the
  app menu's Quit, Alt+F4, the window's close button and the last window closing reach
  `RunEvent::ExitRequested` (with `prevent_exit`) and which reach the window's close request; that
  a page-load hook registered in the builder runs on every webview reload; the interface P5-T10
  uses. The live rows go to P2-T16.
- [x] E11 **Real-app rows.** Menu Undo and Redo reaching the editor's history, composition input
  (a Japanese input method and dead keys), the screen reader on the editor and the tree, on the
  three systems: added to P2-T16.

## Output

`docs/spikes/s7-editor-probe.md` in the shape of `s6-viewer-probe.md`: versions, the measurement
table first, then the results table, and one ruling per row that changes the spec, the plan or a
task ("E4: ⌘L stays the app's; the editor's select line moves to ⌘⇧L" or "E6: children outlive
the parent on Linux; a process group through `<crate>`"). Apply each ruling to the documents it
names in the same commit, and list them under the spec's "Amendments from P5-S1".

## Steps

- [x] M1–M3; record them.
- [x] Fixture scripts and fixtures; the fake language server and a scenario per behaviour it
  offers, each run once against a small client script to show it works.
- [x] E1–E10 headlessly and in the containers; E11 and the app rows of E2, E5 and E10 to P2-T16.
- [x] Write the spike document and the rulings; amend the spec, the plan and the tasks.
- [x] `cargo xtask tasks`; `cargo xtask check --fast`.
- [x] Commit `docs(P5-S1): …` with the fixtures; set this task `done` with the commit.
