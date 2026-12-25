---
id: P3-T15
title: "The \"…\" actions menu as a real menu"
plan: plan-3b-feedback
status: done
depends_on: []
test_commit: b62995b01ec23e53f052f7a8a73316d251220b3d
feat_commit: c42884bb9ebd5db5e4861acf5cf283f49528f79a
---

# P3-T15: The "…" actions menu as a real menu

Lane C. Plan: `docs/plans/plan-3b-feedback.md`. Builds on P3-T09 (`ActionsMenu`, `useMenu`) and
the install menu's floating layer from P3-T10's review fixes.

## Files

- Create: `app/ui/src/extensions/parts/MenuLayer.tsx`
- Modify: `app/ui/src/extensions/parts/ActionsMenu.tsx`, `useMenu.ts` (only if the layer needs
  it), `app/ui/src/extensions/extensions.css`, `app/ui/src/extensions/plugins/InstallMenu.tsx`
- Not edited here: `plugins.css` (Lane B). Its `.plg-menu-layer` and `.plg-menu-hint` rules go
  unused and P3-T18 deletes them.
- Tests: `app/ui/tests/extensions/menus/actions-menu.test.tsx`, `menus/panels.test.tsx`,
  `menus/menu-source.test.ts`; `app/ui/tests/extensions/shell/menu-scroll.test.tsx` (one test
  changes, below)
- Changelog: `changelog.d/actions-menu.fixed.md`

## Behaviour

### Look

The "…" menu (`ActionsMenu`, "More actions for <name>") is a vertical popover: a card on the
overlay surface with a border and shadow, holding one item per line, each as wide as the menu,
with text aligned to the start, no border or box of its own, and a highlight on hover and on
focus. Disabled items are dimmed and do nothing. The same look applies to the install scope menu,
which already uses `.ext-menu-list` and `.ext-menu-item`.

### Place

- The menu renders in a floating layer with `position: fixed`, portalled out of every scroll box,
  so no list, panel or card clips it.
- It opens under its button, its right edge on the button's right edge. When the space below the
  button is smaller than the menu and the space above is larger than the space below, it opens
  above the button instead (top never below 0).
- It never goes past the window's left edge: when the menu is wider than the space left of the
  button's right edge, it is moved right to start at the left edge.
- It is placed when it opens. It closes when the window resizes, or when the document or any
  ancestor of its button scrolls; when focus was inside the menu, focus goes back to the button
  without scrolling. Scrolling inside the menu, or in content that does not hold the button, keeps
  it open.

### Keyboard and pointer

Unchanged from P3-T09: Enter, Space and Arrow Down on the button open it on the first item, Arrow
Up on the last; Arrow keys wrap, Home and End jump; Enter or Space chooses; Escape closes and
returns focus to the button; a press outside closes it. Changed:

- Items take focus without scrolling (`focus({ preventScroll: true })`), since a scroll would move
  the fixed layer away from its button.
- Tab or Shift+Tab from an item closes the menu and puts focus back on the button; Shift+Tab stays
  there, Tab goes on to whatever follows the button. The layer sits at the end of the document, so
  the browser's own Tab order would otherwise leave the row.

### Everywhere

Every `ActionsMenu` gets this: the installed plugins rows, the marketplaces rows and the MCP
server rows. The install scope menu (`InstallMenu`) uses the same layer through the same module,
instead of its own copy, and keeps its current behaviour, tests and accessible names: the layer
inside `.plg-panel`, the "Choose a folder first" hint as a sibling of the menu inside the layer.

## Interfaces

`app/ui/src/extensions/parts/MenuLayer.tsx` exports `MenuLayer`, the only place under
`app/ui/src/extensions/` that calls `createPortal` or computes a menu's position. A shape that
fits both menus (the implementer may adjust it, keeping the module, the export name and the
behaviour):

```tsx
export function MenuLayer(props: {
  open: boolean;
  button: RefObject<HTMLButtonElement | null>;
  layer: RefObject<HTMLDivElement | null>;
  /** Where the layer is portalled; `document.body` when absent. */
  host?: Element | null;
  /** Called when a scroll or resize moves the layer away from its button. */
  onAway: () => void;
  children: ReactNode;
}): ReactPortal | null;
```

- `ActionsMenu` keeps its props (`label`, `items`) and accessible names, renders its
  `role="menu"` list inside `MenuLayer` with host `document.body`, and passes
  `{ area: layer, preventScroll: true }` to `useMenu`.
- `InstallMenu` keeps its props and names and renders inside `MenuLayer` with host
  `button.closest(".plg-panel") ?? document.body`, as it does today.
- The layer element has the class `ext-menu-layer` and holds the `role="menu"` element (class
  `ext-menu-list`) as a direct child, and for the install menu the hint (class `ext-menu-hint`)
  after it.

CSS, in `extensions.css`, using existing tokens only:

| Selector | Declarations the tests read |
| --- | --- |
| `.ext-menu-layer` | `position: fixed`, a `z-index`, `min-width: 160px`, a `border`, `background: var(--overlay-bg)`, `color: var(--overlay-fg)`, a `box-shadow` |
| `.ext-menu-list` | `display: flex`, `flex-direction: column`, no `position: absolute` |
| `.ext-menu-item` | `width: 100%`, `border: 0`, `background: transparent`, `color: inherit`, `font: inherit`, `text-align: start`, `white-space: nowrap` |
| `.ext-menu-item:hover` and `.ext-menu-item:focus` | `background: var(--surface-2-bg)` |
| `.ext-menu-item[aria-disabled="true"]` | `color: var(--disabled-fg)` (kept) |
| `.ext-menu-hint` | `display: block`, `color: var(--muted-fg)` |

`.ext-menu-item:hover` and `.ext-menu-item:focus` may share one rule; the test accepts either.

## Rulings

1. Positions use `getBoundingClientRect()` of the button, `layer.offsetHeight` and
   `layer.offsetWidth`, `window.innerHeight` and `document.documentElement.clientWidth`. Styles set
   are `top` and `right` (in px), as the install menu does today.
2. The layer closes on `resize`, and on a `scroll` event (captured at the window) whose target is
   the document, the window, or a node that contains the button. Listeners exist only while it is
   open.
3. A press outside the layer and the button closes it; a press on the hint does not (the layer is
   `useMenu`'s `area`).
4. The menu's width follows its longest item, from 160 px up; items do not wrap.
5. No new colour tokens; the layer looks the same in both themes as the install menu does today.

## Tests

`app/ui/tests/extensions/menus/actions-menu.test.tsx`, rendering `ActionsMenu` directly (as
`tests/extensions/shell/parts.test.tsx` does) inside a `div` with `overflow: auto` that stands for
a scroll box. Placement is checked by mocking the button's `getBoundingClientRect`,
`HTMLElement.prototype.offsetHeight` and `offsetWidth`, and
`document.documentElement.clientWidth`, as `tests/extensions/plugins/install-layer.test.tsx` does.

- `actions_menu_renders_outside_its_scroll_box`: open "More actions for alpha": the `menu` is not
  inside the scroll box, its parent has the class `ext-menu-layer`, and focus is on its first
  item.
- `actions_menu_opens_below_or_flips_above`: client width 1000, layer 120 × 180: a button at
  top 100, bottom 124, right 600 gives `top: 124px` and `right: 400px`; a button 40 px above the
  window's bottom gives `top` = its top − 120.
- `actions_menu_stays_inside_the_left_edge`: client width 1000, layer width 180, a button whose
  right edge is at 100: the layer's `right` is `820px` (its left edge at 0).
- `actions_menu_closes_on_ancestor_scroll_and_resize`: a scroll on the scroll box closes the menu
  and focus is on the button; reopened, a `resize` on the window closes it; reopened, a scroll on
  the document closes it.
- `actions_menu_stays_open_when_unrelated_content_scrolls`: a scroll on a sibling element of the
  scroll box, and a scroll on a menu item, keep it open.
- `tab_and_escape_return_to_the_button`: Tab from an item closes the menu and focus is on the
  button; Shift+Tab the same; Escape the same; Arrow keys, Home, End, Enter and Space behave as in
  `parts.test.tsx`'s `actions_menu_keyboard`.

`app/ui/tests/extensions/menus/panels.test.tsx`, through the panels with the existing mocks
(`tests/extensions/plugins/helpers.ts`, `tests/extensions/mcp/render.tsx` and `mocks.ts`, used as
they are):

- `every_panel_menu_leaves_its_row`: for an installed plugin row, a marketplace row and an MCP
  server row, opening "More actions for <name>" shows a `menu` that is not inside the row's `li`
  and whose parent has the class `ext-menu-layer`; choosing an item still runs its action (for
  example the marketplace's "Remove…" sends `remove` with its name).

`app/ui/tests/extensions/menus/menu-source.test.ts`, reading source and CSS files as text:

- `one_layer_for_every_menu`: among the `.ts` and `.tsx` files under `app/ui/src/extensions/`,
  only `parts/MenuLayer.tsx` contains `createPortal`; `parts/ActionsMenu.tsx` and
  `plugins/InstallMenu.tsx` both import from `MenuLayer`.
- `menu_is_a_vertical_list_of_items`: `extensions.css` has the declarations in the table above
  for `.ext-menu-layer`, `.ext-menu-list`, `.ext-menu-item`, the hover and focus highlight, the
  disabled item and `.ext-menu-hint`; the `.ext-menu-list` rule has no `position: absolute`.

`app/ui/tests/extensions/shell/menu-scroll.test.tsx`, changed: the test
`actions_menu_lets_focus_scroll_the_item_into_view` is replaced by
`actions_menu_focuses_items_without_scrolling`, which mirrors the file's install menu test: every
`focus` call on a menu item gets `{ preventScroll: true }`. The install menu test stays.

Existing tests that must keep passing unchanged: `tests/extensions/plugins/install-layer.test.tsx`
(its layer is the `menu`'s parent and lives inside `.plg-panel`), `tests/extensions/shell/parts.test.tsx`,
and every plugins, marketplaces and MCP test that opens a "…" menu.

## Steps

- [x] Write the tests above in a sparse worktree without implementation sources.
- [x] Run `npm run --workspace app/ui test:run -- tests/extensions`; the new and changed tests
  fail. Commit `test(P3-T15): …`.
- [x] Move the install menu's layer into `parts/MenuLayer.tsx`, with the left-edge rule; use it
  from `InstallMenu.tsx`; the layer styles move to `extensions.css` as `.ext-menu-layer` and
  `.ext-menu-hint`.
- [x] `ActionsMenu` renders through `MenuLayer`; the menu list and item styles.
- [x] The command passes, with every existing extensions test.
- [x] `cargo xtask check` passes.
- [x] Changelog fragment ("The … menus in Plugins, Marketplaces and MCP servers open as a proper
  list of items, are never cut off by the list, and open upward near the bottom of the window.")
  and `feat(P3-T15): …`.
