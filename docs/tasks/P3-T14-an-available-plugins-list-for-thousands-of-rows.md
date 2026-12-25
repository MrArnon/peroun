---
id: P3-T14
title: "An available plugins list for thousands of rows"
plan: plan-3b-feedback
status: done
depends_on: []
test_commit: 0d1dd96c2d9a92decaf64774af8d4bcb2108623c
feat_commit: dc6058c82cc69083acbaaf365b45e81aab536533
---

# P3-T14: An available plugins list for thousands of rows

Lane B. Plan: `docs/plans/plan-3b-feedback.md`. Builds on P3-T10 (`docs/tasks/P3-T10-*.md`),
whose behaviour holds except where this file changes it.

## Files

- Modify: `app/ui/src/extensions/plugins/AvailableList.tsx`, `PluginsPanel.tsx`, `text.ts`,
  `plugins.css`
- Create: `app/ui/src/extensions/plugins/AvailableDetails.tsx`, `MarketplaceFilter.tsx`
- Not edited here: `InstallMenu.tsx` (Lane C). Render it with its current props.
- Tests: `app/ui/tests/extensions/plugins/available-list.test.tsx`, `available-details.test.tsx`,
  `available-css.test.ts`; additions (no changes) to `app/ui/tests/extensions/plugins/helpers.ts`
- Changelog: `changelog.d/available-plugins-list.fixed.md`

## Behaviour

### Rows

Each available plugin is one compact row in `<ul aria-label="Available plugins">`:

- **First line**, never wrapping: the name as a button (it opens details), then a muted
  "from <marketplace>", then, at the right end of the same line, "Install" with its scope menu
  (`InstallMenu`, accessible name "Install <name>") or the muted, focusable "Installed". A long
  name or marketplace is cut with an ellipsis; Install keeps its place at the right.
- **Second line**: the description, clamped to two lines with an ellipsis. The full text stays in
  the DOM (the clamp is visual), and details show it whole. No description, no second line.
- The name button's accessible name is "<name> details": the installed list already has buttons
  named after plugins, and the two lists can hold the same plugin.

### One scroll area

The list is virtualised as before (rows outside the viewport and the overscan are not in the
DOM) but no longer sits in a nested box of its own height: it uses the panel (`.plg-panel`) as its
scroll parent, so the Plugins panel has one scrollbar and the available rows fill the window. The
list's root keeps the class `plg-scroll` and sets no height of its own.

### Search and filter

- The search box ("Search plugins") filters both lists by name, id, marketplace and description,
  case insensitive, as one substring per field.
- Once the available list is shown, a select `aria-label="Marketplace"` sits on the Available
  heading's line. Its first option is "All marketplaces"; then one option per marketplace in the
  loaded list, sorted by name without regard to case, each written "<name> (<count>)", where the
  count is the number of that marketplace's plugins in the loaded list (before search). Choosing
  one shows only its plugins; search and filter combine.
- The heading reads "Available · <n>", where n counts the rows shown after search and filter,
  with thousands separators ("Available · 5,000").
- When a refresh loses the chosen marketplace, the filter goes back to "All marketplaces".
- With nothing left to show: "No plugins match." as before.
- Filtering 5,000 rows stays responsive while typing: the filtered list is memoised on its inputs,
  and the search value used for filtering may lag the field by a render (`useDeferredValue`).

### Details

- A click anywhere on a row opens that plugin's details, and so does the name button (Enter or
  Space). Rows themselves are not focusable; the name button is the keyboard way in.
- A click does **not** open details when it lands on Install, on "Installed", inside the install
  scope menu, or when it ends a text selection (the user was selecting the description). The
  install menu is a portal, and React delivers its clicks to the row's handler too, so the row
  ignores any click whose target is not inside the row's own DOM node.
- Details replace the panel's list view, in the `DetailsFrame` of P3-T09: titled with the name,
  back button "Back to plugins". They show:
  - "from <marketplace> · <version>" (without " · <version>" when the version is not known);
  - the plugin id, as selectable text;
  - the full description as plain text;
  - **Context cost**, from the `cost` the list already holds: "about N tokens every turn" when
    `everyTurn` is known, "about N tokens when used" when `whenInvoked` is known (both lines when
    both are), with thousands separators; "Shown after install" when neither is;
  - the install menu, the same `InstallMenu` as the row's, or "Installed" (muted, `tabIndex={-1}`,
    `data-installed=<id>`) when the plugin is installed.
- Opening details runs no command: no `extPlugins`, no `extPluginDetails`.
- Installing from details: the install runs as from the row (same job, same reload offer, same
  `needsTerminal` handling). When the list reloads with the plugin installed, details stay open,
  show "Installed", and focus moves to it, as the row's focus rule does.
- **Back** returns to the list as it was: the same search text, the same marketplace filter, the
  row scrolled into view, and focus on that row's name button. Opening details moves focus to
  their heading, as `DetailsFrame` does for installed plugins.

### Unchanged from P3-T10

- The available list still loads only when "Show available plugins" is pressed, with the note
  "This contacts the plugin directories." beside it; "Refresh available plugins" reloads it.
- After an install from a row, focus moves to that row's "Installed"; overscan stays 200 px, so
  the next row exists before Tab reaches it; the focus rescue of `focusRescue.ts` is unchanged.
- All text from results renders as React text: no `dangerouslySetInnerHTML`, no Markdown, no
  links.
- Installed rows and installed details are unchanged.

## Interfaces

Internal to `app/ui/src/extensions/plugins/`; tests reach everything through `PluginsPanel`. The
shapes the implementer may choose, as long as the behaviour above holds:

```tsx
// AvailableDetails.tsx
export function AvailableDetails(props: {
  plugin: AvailablePlugin;
  installed: boolean;
  onBack: () => void;
  renderInstall: (plugin: AvailablePlugin) => ReactNode;
}): JSX.Element;

// MarketplaceFilter.tsx
export function MarketplaceFilter(props: {
  value: string | null; // null: all marketplaces
  options: { name: string; count: number }[];
  onChange: (value: string | null) => void;
}): JSX.Element;

// text.ts: `matches` takes the query and any number of fields
export const matches: (query: string, ...fields: (string | null)[]) => boolean;
```

CSS classes the style test reads, in `plugins.css`: `.plg-avail-line` (the first line),
`.plg-avail-name` (the name button), `.plg-avail-from` (the muted marketplace), `.plg-clamp`
(the description).

## Rulings

1. The panel is the only scroll container of the Plugins tab. The available list passes the
   panel element to the virtual list as its scroll parent; no `MAX_HEIGHT`, no inline height.
2. Row keys stay the plugin id. The overscan (`increaseViewportBy` 200 px) and the initial row
   count (30, for the first paint and for jsdom) stay.
3. The marketplace filter and the search never trigger a command; they narrow the loaded list.
4. The plural and number rules of P3-T10 apply ("1 plugin", "5,000 plugins", "about 1,200
   tokens").
5. No product name in any label.

## Tests

Tests mock `app/ui/src/extensions/api.ts` and `app/ui/src/api.ts` as the existing plugin tests
do (`tests/extensions/plugins/helpers.ts`: `createExtApiMock`, `handlers`, `list`, `available`,
`ok`, `fakeJobs`), render `PluginsPanel` with a folder, and press "Show available plugins" first.
New helpers may be added to `helpers.ts`; existing ones are not changed. Results that follow a
search keystroke are awaited (`findBy…`, `waitFor`), since the filter may lag a render.

`available-list.test.tsx`:

- `available_row_is_compact`: an available plugin "formatter" from "alpha-market" with a
  description. In its row (`li` inside the "Available plugins" list): a button named "formatter
  details", the text "from alpha-market", the description inside an element with class
  `plg-clamp`, and the button "Install formatter"; the name button and the Install button are
  inside the same `.plg-avail-line` element.
- `thousands_of_rows_render_a_window`: 5,000 synthetic plugins (`plugin-0001` … `plugin-5000`,
  three marketplaces): the heading reads "Available · 5,000"; fewer than 100 `li` elements are in
  the "Available plugins" list; typing "plugin-4999" leaves one row, named "plugin-4999 details",
  and the heading reads "Available · 1".
- `search_matches_name_id_marketplace_and_description`: four plugins that each match "zeta" in a
  different field only (name, id, marketplace, description) all stay when "ZETA" is typed; a fifth
  that matches nowhere goes; an installed plugin whose marketplace holds "zeta" stays in the
  installed list.
- `marketplace_filter_narrows_the_list`: two plugins from "beta-market" and one from
  "alpha-market": the select "Marketplace" offers "All marketplaces", "alpha-market (1)",
  "beta-market (2)" in that order; choosing "beta-market (2)" leaves two rows and "Available · 2";
  then typing the name of one of them leaves one; choosing "All marketplaces" with the search
  cleared shows three. No `extPlugins` call is made by any of this beyond the first load.
- `filter_resets_when_its_marketplace_is_gone`: with "beta-market" chosen, "Refresh available
  plugins" returns only "alpha-market" plugins: the select shows "All marketplaces" and every
  returned row is listed.
- `row_or_name_opens_details`: a click on a row's description opens details (a region named
  "formatter"); Back; Enter on the button "formatter details" opens them again.
- `clicks_on_install_or_its_menu_do_not_open_details`: a click on "Install formatter" opens the
  scope menu and no details; a click on the scope "For you, everywhere" sends the install
  (`extPluginAction` with `install`, id and scope `user`) and no details open; on a row that is
  installed, a click on "Installed" opens no details.
- `one_scroll_area`: the list's `.plg-scroll` root has no inline `height` or `max-height`, and the
  "Available plugins" list is inside the `.plg-panel` element.

`available-details.test.tsx`:

- `details_show_the_full_text_and_cost`: "formatter" from "alpha-market", version "1.4.0", a
  description of 600 characters, `cost: { everyTurn: 1200, whenInvoked: 3400 }`: details show
  "from alpha-market · 1.4.0", the id, the whole description, "about 1,200 tokens every turn" and
  "about 3,400 tokens when used". With `version: null` the line is "from alpha-market"; with
  `cost: null` the cost reads "Shown after install".
- `details_open_without_a_command`: after the list has loaded, opening and closing details makes
  no further `extPlugins` call and no `extPluginDetails` call.
- `install_from_details`: in details, "Install formatter", then "For you, everywhere": an
  `install` action with scope `user`; when the next list returns the plugin installed, details
  still show "formatter", show "Installed", and focus is on it.
- `back_returns_to_the_row`: with "for" typed in the search and "alpha-market (…)" chosen, open
  the details of the third matching row, then "Back to plugins": the search still holds "for", the
  filter is still "alpha-market", and focus is on that row's name button.
- `details_text_rendered_inert`: a description `<img src=x onerror=alert(1)>` and
  `[a](javascript:x)` show as that text in the row and in details; neither contains an `img` or an
  `a` element.

`available-css.test.ts` (reads `app/ui/src/extensions/plugins/plugins.css` as text, finding rules
by exact selector):

- `row_styles_keep_install_on_the_line`: `.plg-avail-line` has `display: flex` and
  `flex-wrap: nowrap`; `.plg-avail-name` and `.plg-avail-from` each have `min-width: 0`,
  `overflow: hidden`, `text-overflow: ellipsis` and `white-space: nowrap`; `.plg-clamp` has
  `-webkit-line-clamp: 2`, `display: -webkit-box`, `-webkit-box-orient: vertical` and
  `overflow: hidden`.

Existing tests that must keep passing unchanged: everything under
`app/ui/tests/extensions/plugins/` (notably `install-layer.test.tsx`, which finds the list's
`.plg-scroll` root and scrolls it, and `focus.test.tsx`).

## Steps

- [x] Write the tests above in a sparse worktree without implementation sources.
- [x] Run `npm run --workspace app/ui test:run -- tests/extensions/plugins`; the new tests fail.
  Commit `test(P3-T14): …`.
- [x] Compact rows and the one scroll area in `AvailableList.tsx` and `plugins.css`.
- [x] Search fields in `text.ts`; `MarketplaceFilter.tsx`; the heading count.
- [x] `AvailableDetails.tsx`, the row click rule, Back to the row.
- [x] The command passes, with every existing plugins test.
- [x] `cargo xtask check` passes (the lazy `ExtensionsView` chunk stays within 30 KiB).
- [x] Changelog fragment ("The available plugins list is compact and quick with thousands of
  plugins: one line per name with Install beside it, a two-line description, a marketplace
  filter, search over names, ids, marketplaces and descriptions, and details for each plugin.")
  and `feat(P3-T14): …`.
