---
id: P9-T10
title: "Resizable panes"
plan: plan-9-release-1-0
status: todo
depends_on: [P9-T02]
test_commit: null
feat_commit: null
---

# P9-T10: Resizable panes

Lane D, first. Spec: Goal 11, Research R8, Design 11, Decision 26. The owner: splits cannot be
resized. Today the panes are equal columns of a grid (`App.css:985`, moved to `workspace/panes.css`
by P9-T02) with no divider.

## Files

- Modify: `app/ui/src/workspace/store.ts`, `app/ui/src/workspace/panes.css`,
  `app/ui/src/workspace/panes/PaneDividers.tsx`
- Create tests: `app/ui/tests/p9-panes/**`; delete `app/ui/tests/interfaces-9/lane-d.test.ts`
- Changelog: `changelog.d/resizable-panes.added.md`

## Behaviour

- `paneColumns(sizes)` answers the grid's columns: each pane's weight as `fr`, with a 4 px column
  for a divider between two panes (`2fr 4px 1fr` for weights 2 and 1). One pane: `1fr`.
- `PaneDividers` renders one divider per gap, placed in its grid column: a 1 px line in `--border`
  centred in its 4 px, `cursor: col-resize`, the line in `--accent-bg` while hovered, focused or
  dragged.
- Each divider is `role="separator"`, `aria-orientation="vertical"`, named "Resize panes N and
  N + 1", focusable, with `aria-valuemin` 0, `aria-valuemax` 100 and `aria-valuenow` the left
  pane's share of the two in percent.
- Dragging (pointer captured) moves the line between its two panes; each keeps at least
  `PANE_MIN_PX` (280 px) of the panes' row; the other panes do not change. Left and Right move it by
  `PANE_KEY_STEP_PCT` (2 %) of the two panes' width, with Shift by `PANE_KEY_BIG_STEP_PCT` (10 %);
  Home and End move it to the limits; Enter and a double-click make the two equal. Every change
  dispatches `resizePanes` with all weights, normalised to sum to the pane count.
- The store: a split gives the new pane half of the pane it splits from (that pane keeps the other
  half); closing a pane adds its weight to its left neighbour (the right one for the first pane);
  moving a tab between panes changes no weight. `layoutOf` saves each pane's `size`, rounded to
  three decimals; `loadLayout` reads it (missing, non-numeric or non-positive: 1).
- While a divider drags, the panes' iframes and the editor take no pointer events, so the drag is
  not lost over them.

## Interfaces

```ts
// app/ui/src/workspace/panes/PaneDividers.tsx
export function paneColumns(sizes: number[]): string;
export function PaneDividers(props: { sizes: number[]; onResize: (sizes: number[]) => void;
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
  `paneColumns([2, 1])` is `2fr 4px 1fr`.
- `dragging_moves_the_line`: a drag of 100 px right over a 1,000 px row of two equal panes gives
  weights of about 1.2 and 0.8.
- `panes_keep_their_minimum`: a drag past the minimum stops at 280 px for the narrower pane, at
  N px and N + 1 px of row width around the limit.
- `divider_keys`: Right moves 2 %, Shift+Right 10 %, Home and End to the limits; `aria-valuenow`
  follows.
- `double_click_and_enter_make_equal`.
- `split_halves_the_source_pane`: splitting a pane of weight 2 gives 1 and 1.
- `close_gives_the_weight_to_the_neighbour`.
- `sizes_round_trip_through_the_layout`: saved and loaded weights are equal; a layout without sizes
  loads equal weights.
- `divider_is_a_named_separator`: role, orientation, name and value.

## Steps

- [ ] Test author: the tests above; commit `test(P9-T10)`.
- [ ] Implementer until green; `cargo xtask check`; `feat(P9-T10)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate, the lane's first-chunk allowance.
