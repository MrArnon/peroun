---
id: P4-T01
title: "Viewers"
plan: plan-4-viewers
status: done
depends_on: [P2-T14, P4-T19]
test_commit: null
feat_commit: 67f2e2bb8f6c645972bb640fdc33912b951dfdd9
---

# P4-T01: Viewers

The umbrella for Plan 4. It is done when P4-T19 is.

- Spec (decided under the owner's delegation): `docs/specs/2026-12-26-viewers.md`
- Plan, lanes and review focus: `docs/plans/plan-4-viewers.md`
- Tasks:
  - [P4-S1](P4-S1-viewer-webview-probe.md) Viewer webview probe
  - [P4-T02](P4-T02-interfaces-room-and-slots.md) Interfaces, room and slots
  - [P4-T03](P4-T03-file-access-kinds-and-reads.md) File access, kinds and reads
  - [P4-T04](P4-T04-quick-preview-on-macos.md) Quick preview on macOS
  - [P4-T05](P4-T05-tables-csv-and-spreadsheets.md) Tables: CSV and spreadsheets
  - [P4-T06](P4-T06-tables-parquet-sort-find-and-commands.md) Tables: Parquet, sort, find and
    commands
  - [P4-T07](P4-T07-whole-file-diff.md) Whole-file diff
  - [P4-T08](P4-T08-notebooks-in-the-core.md) Notebooks in the core
  - [P4-T09](P4-T09-slide-outlines-in-the-core.md) Slide outlines in the core
  - [P4-T10](P4-T10-viewer-shell.md) Viewer shell
  - [P4-T11](P4-T11-opening-files-from-links-changes-and-the-menu.md) Opening files from links,
    Changes and the menu
  - [P4-T12](P4-T12-code-viewer.md) Code viewer
  - [P4-T13](P4-T13-changes-in-the-code-viewer.md) Changes in the code viewer
  - [P4-T14](P4-T14-table-grid.md) Table grid
  - [P4-T15](P4-T15-images-and-pdf.md) Images and PDF
  - [P4-T16](P4-T16-markdown-and-html.md) Markdown and HTML
  - [P4-T17](P4-T17-notebooks.md) Notebooks
  - [P4-T18](P4-T18-docx-and-pptx.md) DOCX and PPTX
  - [P4-T19](P4-T19-verification-and-0-7-0.md) Verification and 0.7.0
- Follow-up: [P4-T20](P4-T20-viewers-follow-up.md) Plan 4b, planned.

## Scope

As the owner set it: tables first (CSV, spreadsheets, Parquet), PDF, HTML, DOCX, PPTX (licence
check first), images, Markdown, notebooks, the macOS quick preview and the default app; a
read-only code viewer with syntax colours and line numbers, loaded lazily, showing the file's
changes as a git diff in a common editor's colours (green and red line tints, word marks, gutter
bars) with a switch to the full diff against the last commit, inline or side by side. Chat file
links open in it at the line. The spec records how each part was decided; an embedded analytical
database for tables was measured out (Decision 11), and PPTX shows as an outline (Decision 20).
