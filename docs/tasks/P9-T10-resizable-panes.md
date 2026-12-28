---
id: P9-T10
title: "Resizable panes"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T02]
test_commit: 715a4c5bc154aa09d58fdc73b02a20779dc44fa7
feat_commit: a543b06dc77f6f94ca623e4f8ae958838956257b
---

# P9-T10: Resizable panes

Lane D, first. Spec: Goal 11, Research R8, Design 11, Decisions 26, 44 and 45. The owner: splits
cannot be resized. Today the panes are equal columns of a grid (`App.css:985`, moved to
`workspace/panes.css` by P9-T02) with no divider. The window's minimum width is 720 px, so four
panes cannot always keep 280 px each.

## Files

- Modify: `app/ui/src/workspace/store.ts`, `app/ui/src/workspace/panes.css`,
  `app/ui/src/workspace/panes/{paneColumns.ts,PaneDividers.tsx}`
- Create tests: `app/ui/tests/p9-panes/**`; delete `app/ui/tests/interfaces-9/lane-d.test.ts` and
  `app/src-tauri/tests/stubs_9_d.rs` (the lane's first test commit, before any stub is filled)
- Changelog: `changelog.d/resizable-panes.added.md`

## Behaviour

- `App.tsx` imports `workspace/panes.css` ahead of `App.css` (P9-T02), so an `App.css` rule of equal
  specificity beats a rule this lane adds to `panes.css`; give such a rule more specificity (spec,
  Amendments from P9-T02, 3).
- `paneColumns(sizes)` (first chunk) answers the grid's columns: each pane as `minmax(0, <w>fr)`,
  with a 4 px column for a divider between two panes (`minmax(0, 2fr) 4px minmax(0, 1fr)` for
  weights 2 and 1). One pane: `minmax(0, 1fr)`. The row never overflows.
- `PaneDividers` (its own lazy chunk, rendered by the workspace only with two panes or more)
  renders one divider per gap, placed in its grid column: a 1 px line in `--border` centred in its
  4 px, `cursor: col-resize`, the line in `--accent-bg` while hovered, focused or dragged.
- Each divider is `role="separator"`, `aria-orientation="vertical"`, named "Resize panes N and
  N + 1", focusable, with `aria-valuemin` 0, `aria-valuemax` 100 and `aria-valuenow` the left
  pane's share of the two in percent.
- The minimum is `min(PANE_MIN_PX, row width / pane count)`, the row being the panes' row less its
  dividers. Dragging (pointer captured) moves the line between its two panes: a move that would
  narrow either pane below the minimum stops at it; a move that widens a pane already below it is
  allowed. The other panes do not change. Left and Right move the line by `PANE_KEY_STEP_PCT` (2 %)
  of the two panes' width, with Shift by `PANE_KEY_BIG_STEP_PCT` (10 %); Home and End move it to the
  limits; Enter and a double-click make the two equal. Every change dispatches `resizePanes` with
  all weights, normalised to sum to the pane count.
- The store: a split gives the new pane half of the pane it splits from (that pane keeps the other
  half); closing a pane adds its weight to its left neighbour (the right one for the first pane);
  moving a tab between panes changes no weight. `layoutOf` saves each pane's `size`, rounded to
  three decimals; `loadLayout` reads it (missing, non-numeric or non-positive: 1).
- Weights are clamped so that each pane gets at least the minimum, on load and whenever the panes'
  row changes width (a resize observer on the panes' root, in the dividers' chunk, which is loaded
  whenever there are two panes or more).
- While a divider drags, the panes' frames and the editor take no pointer events, so the drag is
  not lost over them.

## Interfaces

```ts
// app/ui/src/workspace/panes/paneColumns.ts (first chunk)
export function paneColumns(sizes: number[]): string;
export function clampWeights(sizes: number[], rowPx: number): number[];
// app/ui/src/workspace/panes/PaneDividers.tsx (lazy)
export default function PaneDividers(props: { sizes: number[]; onResize: (sizes: number[]) => void;
  root: RefObject<HTMLElement | null> }): JSX.Element | null;
// app/ui/src/releaseLimits.ts
export const PANE_MIN_PX = 280;
export const PANE_KEY_STEP_PCT = 2;
export const PANE_KEY_BIG_STEP_PCT = 10;
// app/ui/src/workspace/store.ts
type WorkspaceAction = /* … */ | { type: "resizePanes"; sizes: number[] };
```

Tests give `root` a fake bounding box (jsdom has no layout).

## Tests

- `dividers_between_panes`: three panes render two separators in their grid columns;
  `paneColumns([2, 1])` is `minmax(0, 2fr) 4px minmax(0, 1fr)`.
- `one_pane_loads_no_dividers`: with one pane the dividers' chunk is not imported.
- `dragging_moves_the_line`: a drag of 100 px right over a 1,000 px row of two equal panes gives
  weights of about 1.2 and 0.8.
- `panes_keep_their_minimum`: in a 1,200 px row of two panes, a drag past the minimum stops at
  280 px for the narrower pane (at 279 and 281 px requested widths).
- `minimum_shrinks_when_the_row_is_too_narrow`: four panes in a 1,000 px row have a minimum of
  250 px less their share of the dividers; a pane below it can be widened, not narrowed.
- `divider_keys`: Right moves 2 %, Shift+Right 10 %, Home and End to the limits; `aria-valuenow`
  follows.
- `double_click_and_enter_make_equal`.
- `split_halves_the_source_pane`: splitting a pane of weight 2 gives 1 and 1.
- `close_gives_the_weight_to_the_neighbour`.
- `sizes_round_trip_through_the_layout`: saved and loaded weights are equal; a layout without sizes
  loads equal weights.
- `weights_are_clamped_on_load_and_resize`: weights saved in a wide row and loaded in a narrow one
  leave every pane at the minimum or more; a narrower row after load does the same.
- `divider_is_a_named_separator`: role, orientation, name and value.

## Steps

- [x] Test author: the tests above; commit `test(P9-T10)`.
- [x] Implementer until green; `cargo xtask check`; `feat(P9-T10)`.
- [x] Reviewer: spec compliance, the test diff empty, the gate, the lane's first-chunk allowance
  and the `PaneDividers` budget.
