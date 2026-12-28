---
id: P4-T38
title: "Viewers second follow-up (Plan 4c)"
plan: plan-4c-viewers-second-follow-up
status: planned
depends_on: [P4-T37]
test_commit: null
feat_commit: null
---

# P4-T38: Viewers second follow-up (Plan 4c)

Placeholder for Plan 4c. It is detailed into a spec, a plan and tasks with the writing-plans skill
after 1.0.0 ships (Plan 4b releases in it, with Plan 9), from what the owner asks for after using
Plan 4b's viewers.

## Scope

What Plan 4b leaves, from its spec's
[Not in this plan](../specs/2026-12-31-viewers-follow-up.md#not-in-this-plan), each with the
condition that brings it back:

- Live notebook widgets and script outputs: only with a script sandbox without network or access
  to Peroun that the owner approves; never by default.
- Slide shapes Plan 4b labels instead of drawing: charts, diagrams without a drawn fallback,
  gradients past their first colour, pattern fills, effects, 3D, text transforms, embedded media,
  equations without a fallback picture; each when the owner names a deck that needs it.
- The PDF library's standard fonts: when the allowlist gains their licence, or an allowlisted font
  set covers the fourteen standard fonts.
- An interactive preview pane on Windows that hosts the system's preview handlers: when the owner
  asks for scrolling previews after using the still preview.
- A preview inside the pane on Linux: when a desktop offers one on the session bus.
- SQL on `.xlsx` and `.xlsm` without the query tool's spreadsheet extension installed: when the
  owner installs it (Peroun loads it from disk, never installs it).
- SQL on `.xls`, `.xlsb` and `.ods`, which the query tool cannot read with or without its
  extension: when the tool gains a reader for them, or a design converts the reader process's rows
  to a format the tool reads.
- An operating-system sandbox for the reader process (a system-call or file-access filter on
  Linux, a sandbox profile on macOS, a low-rights container on Windows): when a parser bug in a
  reader dependency is reported, or Plan 4c takes it up.

Moved here while Plan 4b's lanes were merged, each with its condition:

- Open File… grants the picked file as its own root, as a dropped file is
  (`ViewerState::admit_dropped`), instead of its folder: when Plan 4c starts, with the frozen test
  that pins the shipped folder grant (`picked_files_are_admitted`) changed in the same task; a
  picked Markdown file's images then stop loading, as a dropped one's do (Plan 4b spec,
  final-review amendment 1).
- Isolated tables routed by their detected bytes instead of their extension, so a misnamed
  Parquet, `.xls`, `.xlsb` or `.ods` file opens in the reader instead of answering "not
  supported": when the owner meets a misnamed table, or when Plan 4c touches the table routing.
- The reader seals before it parses an `.xls`, `.xlsb` or `.ods` workbook: today it opens the
  granted file, runs the pre-scan and parses the whole sheet, then seals, so a parser bug in those
  formats runs before the seal stops later file opens; the split opens the file and pre-scans it,
  seals, then parses from the open handle: when Plan 4c starts, or sooner if a parser bug in a
  sheet dependency is reported (Plan 4b final review).
