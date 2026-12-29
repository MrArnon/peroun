---
id: P4-T20
title: "Viewers follow-up (Plan 4b)"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T19, P4-T37]
test_commit: null
feat_commit: 632834b0bcb0fc29d8143fc26923068b5a9f6caa
---

# P4-T20: Viewers follow-up (Plan 4b)

The umbrella for Plan 4b. It is done when P4-T37 is. Plan 4b releases with Plan 9 as 1.0.0:
P4-T37 is superseded by [P9-T16](P9-T16-verification-and-1-0-0.md), which marks both done.

- Spec (decided under the owner's delegation): `docs/specs/2026-12-31-viewers-follow-up.md`
- Plan, lanes, shared files and review focus: `docs/plans/plan-4b-viewers-follow-up.md`
- Parent: `docs/specs/2026-12-26-viewers.md`, section [Plan 4b](../specs/2026-12-26-viewers.md#plan-4b)
- Tasks:
  - [P4-S2](P4-S2-viewers-follow-up-probe.md) Viewers follow-up probe
  - [P4-T21](P4-T21-interfaces-and-room.md) Interfaces and room
  - [P4-T22](P4-T22-the-reader-program.md) The reader program
  - [P4-T23](P4-T23-isolated-tables-and-pre-scans.md) Isolated tables in the host, and pre-scans
  - [P4-T24](P4-T24-filters-in-the-core.md) Filters in the core
  - [P4-T25](P4-T25-sql-through-the-query-tool.md) SQL through the query tool
  - [P4-T26](P4-T26-filters-and-sql-in-the-grid.md) Filters and SQL in the grid
  - [P4-T27](P4-T27-reject-in-the-core.md) Reject in the core
  - [P4-T28](P4-T28-comments-accept-and-reject.md) Comments, accept and reject in the code viewer
  - [P4-T29](P4-T29-slide-layout-in-the-core.md) Slide layout in the core
  - [P4-T30](P4-T30-notebook-widgets-and-colour-in-the-core.md) Notebook widgets and coloured
    output in the core
  - [P4-T31](P4-T31-slides-with-layout.md) Slides with layout
  - [P4-T32](P4-T32-notebook-widgets-and-coloured-tracebacks.md) Notebook widgets and coloured tracebacks
  - [P4-T33](P4-T33-html-with-its-files.md) HTML with its files
  - [P4-T34](P4-T34-pdf-outline-and-character-maps.md) PDF outline and character maps
  - [P4-T35](P4-T35-system-previews-on-windows-and-linux.md) System previews on Windows and Linux
  - [P4-T36](P4-T36-drop-to-open.md) Drop to open
  - [P4-T37](P4-T37-verification-and-0-13-0.md) Verification and 0.13.0, superseded by P9-T16
- Follow-up: [P4-T38](P4-T38-viewers-second-follow-up.md) Plan 4c, planned.

## Scope

What Plan 4 left, from its spec's [Plan 4b](../specs/2026-12-26-viewers.md#plan-4b) section, every
item in (spec Decision 1):

- Comments on diff lines sent to the agent, and per-hunk accept or reject in the code viewer
  (spec Section 1).
- Filters and SQL over tables, SQL through a query tool the owner has installed (Sections 2, 3).
- An HTML preview with its relative files (Section 6).
- Slide rendering with layout on every system (Section 7).
- Notebook widgets and coloured tracebacks (Section 8).
- PDF outlines, and the character maps some PDFs need (Section 9).
- A preview for other formats on Windows and Linux (Section 10).
- Opening a file by dropping it on a pane (Section 11).
- Reading legacy `.xls` behind a pre-scan Peroun writes itself, with `.xlsb` and `.ods` (Section 5).
- Reading hostile-input formats (Parquet, `.xls`, `.xlsb`, `.ods`) in a separate reader process
  with a memory limit (Section 4).

What each item leaves is in the spec's
[Not in this plan](../specs/2026-12-31-viewers-follow-up.md#not-in-this-plan) and P4-T38.
