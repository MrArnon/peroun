---
id: P9-T04
title: "The message box's row, slash commands and the context line"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T03]
test_commit: 99bec89582defc908b0c4bd162663c4c59d18d69
feat_commit: eab185146567ad01f830e73dc2badec006cd4ffe
---

# P9-T04: The message box's row, slash commands and the context line

Lane A, after P9-T03. Spec: Goals 2, 3 and 14, Research R2 and R3, Design 2, 3 and 14, Decisions 13
to 15. Fixes two of the owner's bugs (slash commands stop matching; the box changes height with the
pane's width) and makes the context line say what it measures.

## Causes

- `Composer.tsx:290` keeps commands whose name starts with the typed text; plugin commands are
  named `<plugin>:<command>` (P9-S1 E2), so after a letter or two nothing matches.
- `.composer-toolbar` wraps (`flex-wrap: wrap`), its pills never shrink and the send button is
  pushed right with `margin-left: auto`; when they do not fit, the button takes a second row.

## Files

- Modify: `app/ui/src/chat/{Composer,ContextBar}.tsx`, `app/ui/src/chat/slashMatch.ts`,
  `app/ui/src/chat/{composer-extras,context-bar}.css`
- Create tests: `app/ui/tests/p9-composer/**`
- Changelog: `changelog.d/slash-command-parts.fixed.md`, `changelog.d/message-box-row.fixed.md`,
  `changelog.d/context-label.changed.md`

## Behaviour

### Slash commands

`slashMatches(commands, query)` compares lower-cased: rank 0 when the name (without `/`) starts with
the query, rank 1 when a part of the name split at `:`, `-`, `_` or `/` starts with it, rank 2 when
the name contains it; others are left out. Within a rank the input order holds. An empty query
lists all. `shown` holds at most `SLASH_ROWS_MAX` (50) rows; `more` counts the rest, and the list
shows a last, non-selectable row "and N more" when `more > 0`. Accepting a row writes its full name.
Today's keys (arrows, Enter, Tab, Escape) are unchanged.

### The row

- The toolbar is one non-wrapping row: the attach button, a `.composer-pills` group (flex 1 1 auto,
  `min-width: 0`, its overflow **not** clipped), then stop and send (`flex: none`). Every pill may
  shrink (`min-width: 0`): its value span has `min-width: 0`, `overflow: hidden`,
  `text-overflow: ellipsis` and `white-space: nowrap`; its icon and chevron stay.
- The pills' menus (`.mode-list`, placed above each pill) open in full: no ancestor between a menu
  and the chat view clips its overflow.
- Below `COMPOSER_NARROW_PX` (420 px) of the chat view's width, through the chat view's existing
  container (`.chat-view`, `container-type: size`, `App.css:1600`; never a new container on the
  composer, whose height must follow its content), the effort pill's "effort" word and the mode
  pill's "(from your settings)" text hide. Tooltips and accessible names keep the full text.
- The box's height is its text rows, its attachment chips and one toolbar row, whatever its width.
- Light and dark tokens as today; focus rings are not clipped (the group pads by the ring's width).

### The context line

`ContextBar` shows its track and, after it, the label "Context 23%" (caption size, `--muted-fg`).
From `NEAR_LIMIT_PERCENT` (80) the label is "Context 85%" with the warning icon in the warning
colour, as today's note. The tooltip reads "Context window: 46,000 of 200,000 tokens used (23%)".
The meter's role, name and value text are unchanged.

## Interfaces

```ts
// app/ui/src/chat/slashMatch.ts
export function slashMatches<C extends { name: string }>(commands: C[], query: string):
  { shown: C[]; more: number };
// app/ui/src/releaseLimits.ts
export const SLASH_ROWS_MAX = 50;
export const COMPOSER_NARROW_PX = 420;
// app/ui/src/chat/ContextBar.tsx (unchanged props)
export function ContextBar(props: { usedTokens: number; windowTokens: number }): JSX.Element;
```

Fixture: `fixtures/release-1-0/commands.json` (P9-S1 E2): names without the slash, built-ins bare,
`demo-tools:draft-notes` and `demo-tools:tidy` (descriptions "(demo-tools) …"); some entries carry
`aliases` (the skill's is its bare name `tidy`), which are not matched: the part rule already finds
a plugin item by its own name, and the accepted command keeps its full name.

## Tests

- `plugin_commands_match_by_their_own_name`: over the fixture, `dra` and `draft` list
  `demo-tools:draft-notes`, `tid` lists the skill, `demo` lists both.
- `prefix_ranks_before_parts_before_contains`: for `re`, `review` comes before `demo-tools:read-me`,
  which comes before `prefer`.
- `matching_ignores_case_and_keeps_the_agent_order`: `DRA` equals `dra`; equal ranks keep the
  input order.
- `slash_rows_are_capped`: 50 shown, `more` 0 for 50 matches; 50 shown and `more` 1 for 51; the
  "and 1 more" row is not an option.
- `toolbar_is_one_row_at_every_width` (Vitest's browser-free layout check on the CSS, and the
  release round's headless check): the toolbar does not wrap, the pills group may shrink, the send
  and stop buttons never do.
- `open_menus_are_never_clipped`: with each pill's menu open, no ancestor up to `.chat-view` has an
  `overflow` other than `visible` (checked over the rendered tree and the CSS rules); the release
  round's headless check sees the whole menu in `p9-two-widths`.
- `narrow_boxes_hide_suffixes_not_names`: below 420 px the suffix rule applies; the pills'
  accessible names keep "Effort: High" and "Mode: Manual (from your settings)".
- `context_label_shows_the_percentage`: 46,000 of 200,000 shows "Context 23%"; 170,000 shows
  "Context 85%" with the warning icon.
- `context_tooltip_names_the_tokens`: the title reads the spec's sentence.

## Steps

- [x] Test author: the tests above; commit `test(P9-T04)`.
- [x] Implementer until green; `cargo xtask check`; `feat(P9-T04)`.
- [x] Reviewer: spec compliance, the test diff empty, the gate, the lane's first-chunk allowance.
