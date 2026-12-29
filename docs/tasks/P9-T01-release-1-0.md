---
id: P9-T01
title: "Release 1.0 (Plan 9)"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T16]
test_commit: null
feat_commit: 632834b0bcb0fc29d8143fc26923068b5a9f6caa
---

# P9-T01: Release 1.0 (Plan 9)

The umbrella for Plan 9. It is done when P9-T16 is.

- Spec (decided under the owner's delegation): `docs/specs/2027-01-04-release-1-0.md`
- Plan, lanes, shared files and review focus: `docs/plans/plan-9-release-1-0.md`
- Tasks:
  - [P9-S1](P9-S1-release-1-0-probe.md) Release 1.0 probe
  - [P9-T02](P9-T02-interfaces-and-room.md) Interfaces and room
  - [P9-T03](P9-T03-the-agent-s-options-before-the-first-turn.md) The agent's options before the
    first turn
  - [P9-T04](P9-T04-the-message-box-row-slash-commands-and-the-context-line.md) The message box's
    row, slash commands and the context line
  - [P9-T05](P9-T05-tool-details-folded.md) Tool details folded
  - [P9-T06](P9-T06-the-background-tasks-bar.md) The background tasks bar
  - [P9-T07](P9-T07-the-editor-s-find-bar.md) The editor's find bar
  - [P9-T08](P9-T08-the-search-field-controls-and-the-transcript-buttons.md) The search field,
    controls and the transcript buttons
  - [P9-T09](P9-T09-a-file-s-own-repository-and-new-files.md) A file's own repository and new files
  - [P9-T10](P9-T10-resizable-panes.md) Resizable panes
  - [P9-T11](P9-T11-drag-from-the-file-tree.md) Drag from the file tree
  - [P9-T12](P9-T12-nested-repositories-in-the-tree.md) Nested repositories in the tree
  - [P9-T13](P9-T13-the-page-policy-and-files-from-outside.md) The page policy, declared types and
    files from outside
  - [P9-T14](P9-T14-open-with.md) Open with
  - [P9-T15](P9-T15-notifications.md) Notifications
  - [P9-T16](P9-T16-verification-and-1-0-0.md) Verification and 1.0.0
- Follow-up: [P9-T17](P9-T17-after-1-0.md) what Plan 9 moves out or leaves, planned.
- Supersedes: [P4-T37](P4-T37-verification-and-0-13-0.md), Plan 4b's release; P9-T16 verifies and
  releases Plan 4b with Plan 9.

## Scope

The owner's feedback on 0.12.0 (2026-12-28), as the spec takes each item in:

| Item | Spec goal | Task |
| --- | --- | --- |
| Bug: no mode, model or effort in a new session before anything happened | 1 | P9-T03 |
| Bug: slash commands stop matching after a letter or two | 2 | P9-T04 |
| Bug: the message box's height changes with the pane's width | 3 | P9-T04 |
| Bug: the Search panel's include field fills the panel, with a value-like placeholder | 4 | P9-T08 |
| Bug: files look empty, "No changes against the last commit", every file "U" | 5 | P9-T13 (the cause), P9-T09, P9-T12 |
| Bug: unstyled find and replace | 6 | P9-T13 (the cause), P9-T07 |
| Bug: unstyled buttons in the transcript view, and elsewhere | 7 | P9-T08 |
| Ask: a background tasks bar | 8 | P9-T06 |
| Ask: tool details folded by default | 9 | P9-T05 |
| Ask: open files in Peroun first, elsewhere on request | 10 | P9-T14 |
| Ask: resizable splits | 11 | P9-T10 |
| Ask: files from outside (`open -a`, "Open with", second launch) | 12 | P9-T13 |
| Ask: notifications that show, and a setting for Peroun in front | 13 | P9-T15 |
| Ask: a clear context-window line | 14 | P9-T04 |
| Ask: drag files from the tree | 15 | P9-T11 |
| 1.0.0 with one test round, README and screenshots | 16 | P9-T16 |

Leftovers taken in: the disabled look for `aria-disabled` (P9-T08), and Plan 4b's items carried
from its merge (P9-T16). The rest of P4-T38 and P8-T27 keep their rows (spec, Not in this plan).
