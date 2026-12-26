---
id: P4-T19
title: "Verification and 0.7.0"
plan: plan-4-viewers
status: done
depends_on: [P4-T03, P4-T04, P4-T05, P4-T06, P4-T07, P4-T08, P4-T09, P4-T10, P4-T11, P4-T12, P4-T13, P4-T14, P4-T15, P4-T16, P4-T17, P4-T18]
test_commit: null
feat_commit: 3ef0192433f14063f3cf6ff33b87c8c1245af7b7
---

# P4-T19: Verification and 0.7.0

Runs on `main` after every lane of Plan 4 has merged. The browser demo with the test browser
driver is used for the visual check, as for 0.6.0 (spec decision 29). Tag and push without asking,
as the owner said for each release.

## Files

- Create: `docs/verification/plan-4.md`
- Modify: `app/ui/src/demo/**` (new scenes and a mocked core for the viewer commands),
  `app/ui/tests/demo/**` (their keys), `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`,
  `CONTEXT.md`, `docs/architecture.md`, `README.md` (features, and the version in the Linux
  commands), `CHANGELOG.md`, `changelog.d/**` (fragments removed), `docs/tasks/*.md` front matter
- Version 0.7.0 in the files the 0.6.1 release changed, plus `crates/peroun-tables/Cargo.toml` and
  `crates/peroun-docs/Cargo.toml`
- Screenshots stay outside the repository (for example `/tmp/peroun-4-shots/`).

## Behaviour

### Demo scenes

New states in `app/ui/src/demo/scenes.ts`, synthetic names and the `fixtures/viewers/**` files
served by the demo's mocked core, each reachable as `demo.html?state=<id>`:

| State | Shows |
| --- | --- |
| `viewer-code` | `src/beta.ts` highlighted, a link line marked, the find bar with "2 of 5" |
| `viewer-code-changes` | The same file with added, changed and removed lines, word marks, gutter shapes and the summary line |
| `viewer-diff-side` | Side by side with fillers and a hunk header |
| `viewer-diff-inline` | Inline, three lines of context |
| `viewer-table` | A CSV with 1,200,000 rows while counting, a sorted column, the cell bar |
| `viewer-sheet` | A spreadsheet with two sheet tabs, dates and an error cell |
| `viewer-image` | A 1600 × 900 PNG at Fit, and a transparent one at 100% |
| `viewer-pdf` | The two-page fixture at Fit width, page 1 of 2, find open |
| `viewer-markdown` | A README with a table, a relative image, an inert remote image and a fence |
| `viewer-html` | The hostile fixture in its frame, and its source |
| `viewer-notebook` | Markdown, code, text, image, HTML, error and omitted outputs |
| `viewer-docx` | The DOCX fixture's first page |
| `viewer-pptx` | Three slide cards, one hidden, with notes open |
| `viewer-errors` | "Peroun cannot open this file here", "Too large to show here", an undecodable image |

### Browser checks

On the demo build with the test browser driver: every new scene plus `chat`, `live` and
`settings`, in light and dark, at 1280×800, 900×700 and 1280×1200; the page-scroll assertions of
P3-T18 at each size; in `viewer-table`, `viewer-diff-side` and `viewer-pptx` no element sticks out
of its box; the network log of a fresh load shows none of the viewer chunks, the settings chunk,
the tokenizer worker or the two libraries; with each viewer open the log shows no request outside
the app's origin, and the recording server of P4-S1 (pointed to by the hostile fixtures) logs
nothing. Findings are fixed in one wave and shot again.

### Manual checks added to P2-T16

A "Viewers (0.7.0)" list, on macOS, Windows and Linux: open a chat file link at its line, ⌘-click
or Ctrl-click it, and turn the setting off; open each fixture kind; watch a file the agent edits
reload with its changes; switch the diff modes; sort and find in a large CSV; zoom an image and a
PDF; the hostile HTML fixture in the system's own webview with a recording server; the quick
preview on macOS; File → Open File… and ⌘O or Ctrl+O; the system's screen reader on the grid
and the code view.

### Release

- Gates on merged `main`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`,
  each with its result and duration.
- Bundle table: initial JS and CSS, `SettingsView`, `viewerShared` (all its files) and every
  viewer chunk, the tokenizer worker, the two libraries, the PDF worker and the two PDF image
  decoders (gzip -9), with the change from 0.6.1; initial JS within 1.2 KiB over the size after
  the settings view's move, and within 0.9 KiB over P4-T02's; the gate reports
  no lazy chunk without a budget.
- Binary table: the release app binary on macOS arm64 against 0.6.1, with the share of the two
  new crates; the installer sizes on the three systems from the release workflow.
- Product-name sweep, as in P3-T18.
- `docs/verification/plan-4.md`, in the shape of `plan-3c.md`: date, machine, commit range, plan
  link; gates, bundle, binary, browser checks and findings; P4-S1's rulings in short; the manual
  checks added; known limits (at least: changes compare with the last commit; viewer tabs do not
  survive a restart; HTML shows without its relative files and starts at its top on reload; PDF
  without unshipped character maps and with approximate CMYK colours; legacy `.xls`, `.xlsb`
  and `.ods` files and `.xlsx` sheets past 10,000,000 cells, or whose non-empty cells span a box
  past it, need the default app; `.parquet` files are not read in 0.7.0 and open with the default
  app, since the reader library builds rows without a bound Peroun can set (Plan 4b reads
  Parquet, `.xls`, `.xlsb` and `.ods` in a separate reader process with an OS memory limit); in
  a build with the `parquet` feature, row groups past their bounds are refused, and an open
  `.parquet` rewritten in place with its length and modified time kept is not detected;
  TIFF and HEIC only where the webview decodes them; slides as text outside macOS; no filters or
  SQL on tables).
- `CONTEXT.md` gains Viewer, Viewer id, Kind, Change overlay, Table id and Sandboxed frame;
  `docs/architecture.md` the access rule, the readers and the viewer chunks; `README.md`'s
  features the viewers.
- `cargo xtask changelog 0.7.0`; delete the fragments it lists; version 0.7.0; `cargo xtask
  tasks`; P4-S1, P4-T02 to P4-T19 and the umbrella P4-T01 done.
- Commits: `docs(P4-T19): Plan 4 verification and manual checks`, then `chore(P4-T19): release
  0.7.0`.
- Push `main`, then `git tag v0.7.0 && git push origin v0.7.0`; watch the release workflow until
  it publishes "Peroun 0.7.0"; then the tap and bucket as `docs/publishing.md` says, and the
  README's download links in a `docs:` commit, pushed.

## Tests

The demo scene keys above; the rest is the checklist.

## Steps

- [ ] Gates on merged `main`; bundle and binary tables.
- [ ] Demo scenes and keys; browser checks; one wave of fixes; shots again.
- [ ] Verification document, P2-T16 list, `CONTEXT.md`, architecture, README.
- [ ] Changelog and version; task statuses; the two commits.
- [ ] Push, tag, release workflow, tap, bucket, README links.
