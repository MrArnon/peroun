---
id: P12-T06
title: "File links in the tool rows"
plan: plan-12-release-1-2-0
status: done
depends_on: []
test_commit: 44937adc730823f88c115e1396d7475f0d4762c9
feat_commit: 1cc55dfc492cbc26d7726f7eab2941ff616018df
---

# P12-T06: File links in the tool rows

Lane D, branch `lane/p12-d` from `lane/p12-int`. Spec: Amendments, "From the owner's check" O1
to O4. One agent writes the failing tests first and then the fix; an independent review follows.

## Files

- Modify: `app/ui/src/chat/tool-card.css`, `app/ui/src/App.css` (the `.tool-name` rule only),
  `app/ui/src/chat/ToolCard.tsx` (the name's tooltip), `app/ui/src/chat/ToolGroup.tsx` (the
  label's element),
  `app/ui/src/demo/release120.ts` (the scene's entry)
- Create: `app/ui/src/demo/release120Tools.ts`
- Tests: new `app/ui/tests/p12-tool-rows/**`
- Changelog: `changelog.d/tool-row-links.fixed.md`

## Behaviour

- **O1.** A tool row whose summary is a file link lays out as a row with a plain summary: the
  icons, the name, then the link (and its reveal button), each after the other, never on top of
  each other.
- **O2.** A long tool name truncates with an ellipsis inside its button, has its full text as its
  tooltip and ends before the status icon. The counts ("+182 −3", "182 lines") keep their width;
  in a pane at most 320 px wide they are dropped and stay in the button's tooltip. The row stays
  one line; a summary or a note shrinks before the name does, down to `min(8ch, 30%)`, so a link
  always shows its ellipsis and its reveal button. A group's label truncates like a name.
- **O3.** The chat header keeps its two labels: the session's name and the folder's path. They
  match for a session that was never renamed; this is recorded, not changed.
- **O4.** The demo scene `p12-tool-rows` shows Read, Write and Edit rows with links, a plain Bash
  row, two long tool names (one with a link) and a group of two reads.

## Tests

- `tests/p12-tool-rows/tool-row-css.test.ts`: `.tool-name` has `min-width: 0`, `overflow:
  hidden`, `text-overflow: ellipsis`, `white-space: nowrap` and may shrink; `.tool-toggle` has
  `min-width: 0` and `overflow: hidden`; `.tool-summary` has `flex: 1 1 0` and `max-width:
  max-content`; a summary beside the button has a `ch` floor; `.tool-counts` and `.tool-status`
  have `flex: none`; a narrow pane drops the counts; `.tool-row` is one flex line; no tool-row or
  file-link rule is positioned.
- `tests/p12-tool-rows/tool-row-structure.test.tsx`: a linked row is toggle (icons, name), summary
  with the link, status; an unlinked row keeps the summary after the name in the toggle; counts
  follow the link; a name has its full text as its tooltip; a group's label is a `.tool-name`.
- `tests/p12-tool-rows/scene.test.tsx`: the scene is listed and shows linked Read and Write rows,
  a name over 60 characters and counts.
- Headless layout check (outside the repository): the scene in light and dark at 1280, 800 and
  560 px wide; per row, by `getBoundingClientRect`, the link starts after the name, the name and
  the link are wider than 8 px and end before the status icon, the reveal button lies inside its
  summary, the counts are whole and the row is one line. Before the fix 18 of 140 checks failed;
  after fix round 1, 290 of 290 pass.

## Gate

`cargo xtask check --fast`; `cd app/ui && npx vitest run && npx tsc --noEmit`. First chunk:
JavaScript +60 B raw (+4 B gzip); CSS +306 B raw (+55 B gzip).
