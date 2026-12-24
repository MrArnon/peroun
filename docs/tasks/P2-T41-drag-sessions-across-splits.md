---
id: P2-T41
title: "Drag sessions across splits"
plan: plan-2d-feedback
status: done
depends_on: [P7-T02]
test_commit: 3e63283
feat_commit: 6d4bdf6
---

# P2-T41: Drag sessions across splits

Lane B, the lane's only task; it merges first (plan, merge order) because its first part frees the
bundle room the other lanes use. Spec: `docs/specs/2026-12-24-feedback-pass.md` (Drag tabs). Plan:
`docs/plans/plan-2d-feedback.md`.

## Files

- Create: `app/ui/src/markdownGfm.ts`; modify `app/ui/src/MarkdownText.tsx`, `app/ui/package.json`,
  `package-lock.json`, `THIRD_PARTY_NOTICES.md` (through `cargo xtask notices`)
- Create: `app/ui/src/workspace/tabDrag.ts`, `app/ui/src/workspace/tab-drag.css` (imported by
  `Pane.tsx`)
- Modify: `app/ui/src/workspace/store.ts`, `Pane.tsx`, `TabStrip.tsx`, `Workspace.tsx`
- Tests: `app/ui/tests/markdown/gfm-parse.test.tsx`, `app/ui/tests/tab-drag/store-moves.test.ts`,
  `app/ui/tests/tab-drag/drop-target.test.ts`, `app/ui/tests/tab-drag/drag-ui.test.tsx`,
  `app/ui/tests/tab-drag/tab-drag-css.test.ts`
- Changelog: `changelog.d/drag-tabs.added.md`

## Behaviour

- **Room first.** Markdown keeps GitHub-flavoured parsing (tables, strikethrough, task lists,
  autolink literals, footnotes) through a parse-only plugin, dropping `remark-gfm`'s stringify half
  (about 6.7 KiB gzip of initial JavaScript).
- A tab can be dragged with the mouse: within its strip to reorder, onto another pane's strip at a
  position, onto another pane's body to move there, or onto the left or right quarter of any pane's
  body to open a new pane on that side with the tab in it (while fewer than four panes exist).
- While dragging, a marker shows where the tab will land; Escape, the window losing focus, or a
  release outside every pane cancels.
- A plain click still activates; the close button never starts a drag.
- With a tab focused, Alt+Shift+Left and Alt+Shift+Right move it one place; at the strip's end it
  moves to the neighbouring pane. Focus stays on the moved tab. "Move here" in an empty pane stays.
- Each completed or cancelled move is announced in a polite live region.

## Interfaces

`app/ui/src/markdownGfm.ts`:

```ts
export default function remarkGfmParse(this: { data(): Record<string, unknown[] | undefined> }): void;
```

It pushes `gfm()` (from `micromark-extension-gfm`) onto `data().micromarkExtensions` and
`gfmFromMarkdown()` (from `mdast-util-gfm`) onto `data().fromMarkdownExtensions`, creating the
arrays when missing. `app/ui/package.json` drops `remark-gfm` and adds
`"micromark-extension-gfm": "^3.0.0"` and `"mdast-util-gfm": "^3.1.0"`.

`app/ui/src/workspace/store.ts`, new actions and helper:

```ts
| { type: "moveTab"; tabId: string; paneId: number; index: number }
| { type: "splitWithTab"; tabId: string; paneId: number; side: "left" | "right" }
export function canSplit(state: WorkspaceState): boolean; // panes.length < MAX_PANES
```

`app/ui/src/workspace/tabDrag.ts`:

```ts
export const DRAG_THRESHOLD_PX = 4;
export const EDGE_FRACTION = 0.25;
export type Rect = { left: number; top: number; right: number; bottom: number };
export type PaneBox = { paneId: number; pane: Rect; bar: Rect | null; tabs: { id: string; rect: Rect }[] };
export type DropTarget =
  | { kind: "tab"; paneId: number; index: number }
  | { kind: "pane"; paneId: number }
  | { kind: "edge"; paneId: number; side: "left" | "right" };
export function dropTarget(x: number, y: number, boxes: PaneBox[], dragged: string, canSplit: boolean): DropTarget | null;
export function isNoOp(target: DropTarget, dragged: string, panes: { id: number; tabs: string[] }[]): boolean;
```

DOM contract (for measuring and for tests): each pane `section` has `data-pane-id="<id>"`; its
`.pane-bar` has `data-pane-bar`; each `.tab` wrapper has `data-tab-id="<tab id>"`. Markers are
`aria-hidden="true"` elements with `data-drop-marker` set to `tab`, `pane`, `edge-left` or
`edge-right`. The dragged tab's wrapper has `data-dragging` while a drag runs. The live region is
`role="status"` with `aria-label="Tab moves"`.

## Rulings

1. **`moveTab`**: a no-op (same state object) when the tab or pane is unknown, or when the tab is
   already at that index in that pane, active, and that pane focused. Otherwise the tab leaves its
   pane, `index` is clamped to the target pane's tab count without it, the tab is inserted there,
   becomes the target's active tab, and the target pane is focused. A source pane left empty closes
   by the existing rule (never the only pane).
2. **`splitWithTab`**: a no-op when `!canSplit`, or when the tab's own pane is `paneId` and holds only
   this tab. Otherwise a new pane (id `nextPane`, then `nextPane + 1`) holding just the tab, active,
   goes directly before (`left`) or after (`right`) pane `paneId`; the tab leaves its old pane; the
   new pane is focused; an emptied old pane closes by the existing rule.
3. **`dropTarget`**: the box whose `pane` contains the point (left and top inclusive, right and
   bottom exclusive); none gives null. Inside its `bar`: `{ kind: "tab", index }` where `index`
   counts the box's tabs other than `dragged` whose horizontal midpoint lies left of `x`. Otherwise,
   when `canSplit`: `x < left + width × EDGE_FRACTION` gives edge left and
   `x >= right − width × EDGE_FRACTION` gives edge right. Otherwise `{ kind: "pane" }`.
4. **`isNoOp`**: a tab target in the dragged tab's pane at the index it has among the others; a pane
   target on its own pane; an edge target on its own pane when that pane holds only the dragged tab.
5. **Dropping**: tab target → `moveTab` with its index; pane target → `moveTab` at the end; edge
   target → `splitWithTab`. A no-op target shows no marker and dispatches nothing.
6. **Mouse**: primary-button `mousedown` on a tab's `role="tab"` button, with no modifier, arms a
   drag; it starts once the pointer has moved `DRAG_THRESHOLD_PX` in either axis. Geometry is read
   with `getBoundingClientRect` at the start and on window resize. `mousemove` and `mouseup` listen
   on `window`. The `click` that follows a completed or cancelled drag is suppressed.
7. **Markers**: tab target → a 2 px `var(--accent-bg)` bar in the strip before the tab at `index`
   (after the last when at the end); pane target → an inset outline over the pane body; edge target
   → a tinted overlay over that half of the pane body. Only `var(--…)` colours; no animation unless
   `prefers-reduced-motion: no-preference`.
8. **Keyboard**: in `TabStrip`, `Alt+Shift+ArrowLeft` or `ArrowRight` on a `role="tab"` is handled
   before the plain arrow keys: within the pane it is `moveTab` to index ±1; past the first tab it
   goes to the end of the pane on the left, past the last to index 0 of the pane on the right; with
   no such pane nothing happens. Focus returns to `#tab-<id>` after the move.
9. **Announcements** (`<title>` is `tabTitle(tab)`, `<n>` the pane's 1-based position):
   "Moved <title> to pane <n>, position <i>", "Moved <title> to a new pane <n>", "Move cancelled".
10. Layout persistence, attention marks, unseen dots and terminal reattachment work as for
    "Move here"; no other module changes.

## Tests

`markdown/gfm-parse.test.tsx`:

- `gfm_still_renders_tables_strikethrough_tasks_and_autolinks`: `MarkdownText` with a two-column
  table, `~~gone~~`, `- [x] done` and `www.example.test` renders a `table`, a `del`, a checked
  checkbox, and the autolink as inert text (no `a` element).
- `no_stringify_half_in_dependencies`: `app/ui/package.json` dependencies have no `remark-gfm` and
  have `micromark-extension-gfm` and `mdast-util-gfm`.

`tab-drag/store-moves.test.ts` (the workspace `reduce`):

- `move_tab_within_and_across_panes`: reorder inside one pane; move to index 0 of another pane (it
  becomes active there, that pane focused); moving a pane's last tab closes that pane.
- `split_with_tab_on_either_side`: with panes 1 and 2, `splitWithTab` right of pane 1 puts the new
  pane between them; left of pane 1 puts it first; at four panes nothing changes.
- `drop_on_own_place_or_own_edge_changes_nothing`: `moveTab` to the tab's own place returns the
  same state object; `splitWithTab` on the pane where the tab is alone returns it too; the pane
  count never drops to zero.

`tab-drag/drop-target.test.ts`:

- `drop_target_geometry`: with two boxes of width 400, points in the bar give tab indexes by
  midpoints, skipping the dragged tab; x at 99 and 300 give edge left and edge right; x 200 gives
  pane; with `canSplit` false the quarters give pane; a point outside gives null.
- `no_op_targets`: ruling 4's three cases are no-ops; a tab target at another index is not.

`tab-drag/drag-ui.test.tsx` (the `Workspace` with mocked `api` as in `tests/panes`, two panes with
tabs, `getBoundingClientRect` stubbed per `data-pane-id`, `data-pane-bar` and `data-tab-id`):

- `drag_shows_markers_and_drops`: `mouseDown` on a tab of pane 1, `mouseMove` 2 px (no marker),
  then over pane 2's strip (a `tab` marker), its body middle (`pane`), its right quarter
  (`edge-right`), `mouseUp`: three panes, the tab active in the new third pane, and the live region
  says "Moved <title> to a new pane 3".
- `escape_or_outside_cancels`: Escape mid-drag removes every marker, moves nothing, announces
  "Move cancelled"; a release outside all panes moves nothing.
- `click_without_drag_still_activates`: a click without movement activates the tab; the click after
  a completed drag does not re-activate the source tab; `mouseDown` on a close button starts no
  drag.
- `keyboard_moves_tab_and_announces`: Alt+Shift+ArrowRight on the last tab of pane 1 moves it to
  index 0 of pane 2, focus is on it, and the live region announces the move; Alt+Shift+ArrowLeft on
  the first tab of the first pane changes nothing.

`tab-drag/tab-drag-css.test.ts`: `tab-drag.css` uses no hex colour, and any animation or transition
sits inside `prefers-reduced-motion: no-preference`.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace app/ui test:run -- tests/markdown tests/tab-drag`; they fail. Commit
  `test(P2-T41): …`.
- [ ] Swap the GFM plugin (`npm install` in the workspace, `cargo xtask notices`); check the
  initial JavaScript drops to about 160 KiB.
- [ ] Implement rulings 1–2 in `store.ts`, 3–4 in `tabDrag.ts`, 5–9 in `Workspace.tsx`, `Pane.tsx`,
  `TabStrip.tsx` and `tab-drag.css`.
- [ ] The command passes, and so do the existing panes, workspace and keyboard suites.
- [ ] `cargo xtask check` passes.
- [ ] Changelog fragment ("Drag tabs to reorder them, move them to another pane, or drop them on a
  pane's edge to split; Alt+Shift+Left and Right do the same from the keyboard.") and
  `feat(P2-T41): …`.
