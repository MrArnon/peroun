---
id: P4-T20
title: "Viewers follow-up (Plan 4b)"
plan: plan-4b-viewers-follow-up
status: planned
depends_on: [P4-T19]
test_commit: null
feat_commit: null
---

# P4-T20: Viewers follow-up (Plan 4b)

Placeholder for Plan 4b. It is detailed into a spec, a plan and tasks with the writing-plans skill
after 0.7.0 ships, from what the owner asks for after using the viewers.

## Scope

What Plan 4 leaves, from its spec's [Plan 4b](../specs/2026-12-26-viewers.md#plan-4b) section:

- Comments on diff lines sent to the agent, and per-hunk accept or reject in the code viewer
  (deferred from Plan 3c).
- Filters and SQL over tables, perhaps through a query tool the user has installed, as git is
  used.
- An HTML preview with its relative files (stylesheets and images inside the root).
- Slide rendering with layout on every system.
- Notebook widgets and coloured tracebacks.
- PDF outlines, and the character maps some PDFs need.
- A preview pane for other formats on Windows and Linux.
- Opening a file by dropping it on a pane.
- Reading legacy `.xls` behind a pre-scan of its records that Peroun writes itself (Plan 4 opens
  it with the default app, spec Decision 41).
- Reading hostile-input formats (Parquet, `.xls`, `.xlsb`, `.ods`) in a separate reader process
  with an OS memory limit. Plan 4 opens them with the default app: its Parquet reader, behind the
  off-by-default `peroun-tables` feature `parquet`, builds rows without a bound Peroun can set
  (spec, final review 7).
