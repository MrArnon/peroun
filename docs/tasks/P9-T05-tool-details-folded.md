---
id: P9-T05
title: "Tool details folded"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T02]
test_commit: 8e00ed067236ff3cfe6acae4c0e35872166a5922
feat_commit: 521b944cce0687f6b0d97a0bd5b154d8dac623f6
---

# P9-T05: Tool details folded

Lane B, first. Spec: Goal 9, Research R7, Design 9, Decisions 16 and 17. The owner asked that every
execution the model makes shows its details folded by default, and to verify it.

## What the code does today

Every tool row's input and output render only when the row is opened, except a write's or an edit's
diff: `ToolCard.tsx:123` renders it outside the `open` check, so every file change shows in full in
the chat. Groups of lookups start folded. Permission cards show the diff they ask about.

## Files

- Modify: `app/ui/src/chat/{ToolCard,ToolGroup}.tsx`, `app/ui/src/chat/tool-card.css`
- Create tests: `app/ui/tests/p9-tools/**`; delete `app/ui/tests/interfaces-9/lane-b.test.ts`
- Existing tests that expect an edit's diff without opening its row are changed in the
  `test(P9-T05)` commit, each with the reason in the commit message.
- Changelog: `changelog.d/tool-details-folded.changed.md`

## Behaviour

- A tool row renders no detail, diff or output until it is opened, for every tool name: `Bash`,
  `Read`, `Write`, `Edit`, `MultiEdit`, `NotebookEdit`, `Glob`, `Grep`, `LS`, `WebFetch`,
  `WebSearch`, the subagent tool, the to-do tool, tool-server tools (`mcp__<server>__<tool>`), other
  agents' tool kinds and any unknown name. The diff chunk loads only when an edit's row first opens.
- A file change's row shows its size folded, from the texts it carries: "+12 −3" for an edit or a
  multi-edit (the raw line counts of the new and old texts, without loading the diff), "12
  lines" for a write. The counts sit after the file link, in `--muted-fg`, and are
  part of the toggle's accessible description ("12 lines added, 3 removed").
- Opening the row shows the diffs first, then the output, as today.
- Permission cards are not tool rows: their diff stays open.
- Folded state is per row for the window's life, as today.

## Interfaces

```ts
// app/ui/src/chat/ToolCard.tsx (unchanged export)
export function ToolCard(props: { item: ToolItem }): JSX.Element;
export function changeCounts(name: string, input: unknown):
  { added: number; removed: number; lines: number | null } | null;
```

`changeCounts` answers `null` for a tool that is not a file change; for a write, `lines` is the new
text's line count and `added`, `removed` are 0.

## Tests

- `every_tool_starts_folded`: for each name above and an unknown one, a finished `ToolCard` shows
  its row only: no `pre`, no diff, no "Loading changes…", `aria-expanded="false"`.
- `file_changes_show_their_counts_folded`: an edit of 3 lines into 12 shows "+12 −3"; a multi-edit
  sums its edits; a write of 12 lines shows "12 lines"; the accessible description names them.
- `opening_a_file_change_loads_its_diff`: the diff module is imported on the first open only.
- `permission_cards_keep_their_diff`: a write's permission card shows its diff without a click.
- `groups_stay_folded`: a group of lookups shows its label row only.

## Steps

- [x] Test author: the tests above and the changed expectations; commit `test(P9-T05)`.
- [x] Implementer until green; `cargo xtask check`; `feat(P9-T05)`.
- [x] Reviewer: spec compliance, the test diff empty, the gate.
