---
id: P3-T10
title: "Plugins and marketplaces panels"
plan: plan-3-plugins-and-mcp
status: done
depends_on: [P3-T09]
test_commit: a0855d28ee057c61e81a8ea8f2c4cd6adbf42ab0
feat_commit: ed29339cb0e61c2cc060820ef3947eb443323764
---

# P3-T10: Plugins and marketplaces panels

The Plugins and Marketplaces tabs of the manager: lists with status, switch and actions, a
details drill-down with context cost, install by scope, uninstall with "turn off for me", reload
of open sessions after a change, and the marketplace add form.

**Files:** `app/ui/src/extensions/plugins/**` (from the placeholder `PluginsPanel.tsx` on),
`app/ui/src/extensions/marketplaces/**` (from `MarketplacesPanel.tsx` on), their own CSS files
there; Tests: `app/ui/tests/extensions/plugins/*.test.tsx`. Tests mock
`app/ui/src/extensions/api.ts` and `app/ui/src/api.ts` (`agentList`).

## Interfaces

`PluginsPanel(props: PanelProps)` and `MarketplacesPanel(props: PanelProps)` as P3-T09 defines,
using its parts (`StatusShape`, `Switch`, `ActionsMenu`, `DetailsFrame`, `Jobs`) and API wrappers.
No new exports are needed by other lanes.

## Behaviour

### Plugins: lists

- When the panel first becomes `visible`, when `folder` changes, and on `ext-changed` with
  `plugins`: `extPlugins(folder, false)` runs as a job. The available list reaches the network
  (the agent CLI refreshes the plugin directories, even with its traffic flag), so
  `extPlugins(folder, true)` runs only when the user presses "Show available plugins", which sits
  next to the one-line note "This contacts the plugin directories."; once shown, the button reads
  "Refresh available plugins" and the list is reloaded only when it is pressed again. While waiting
  the status line says "Loading…"; a failed job shows its message in a `role="alert"` line and an
  error toast.
- A search box (`aria-label="Search plugins"`) filters both lists by name or description, case
  insensitive.
- **Installed** (`<ul aria-label="Installed plugins">`), one row per plugin:
  - `StatusShape`: `problem` "Problem" when it has errors, else `managed` "Managed" for managed
    scope, else `ok` "On" or `off` "Off";
  - the name as a button that opens details, the version, and a scope badge: You, Project, Local,
    Managed or Other;
  - a second line with the first error, or "Update to <version>" with an `attention` shape;
  - a `Switch` labelled with the plugin's name: on → `extPluginAction({ action: "disable", id,
    scope, folder })`, off → `enable`, where `scope` is the plugin's own scope when it is user,
    project or local, else omitted;
  - an `ActionsMenu` "More actions for <name>": Details, Update, Uninstall….
  - Managed rows: the switch is disabled and the row shows "set by your organisation"; no menu.
- **Available** (`<ul aria-label="Available plugins">`, virtualised with the existing virtual
  list): name, "from <marketplace>", description, and a button "Install <name>" that opens a menu
  of scopes: "For you, everywhere" (user), "For everyone in this folder" (project), "For you, in
  this folder" (local). The last two are disabled when `folder` is `null`, described by "Choose a
  folder first". Installed entries show "Installed" instead of the button.

### Plugins: actions

- **Install** runs `extPluginAction({ action: "install", id, scope, folder })`. A `needsTerminal`
  error shows its message and an "Install in a terminal" button: `extInstallInTerminal(id, scope,
  folder, 100, 30)`, then `onOpenTerminal(ptyId, "Install: <name>")`.
- **Uninstall…** of a project-scope plugin opens a dialog: "Turn off for me" (`disable`, scope
  local), "Remove for everyone" (`uninstall`, scope project), Cancel. For user and local scope a
  dialog "Uninstall <name>?" with Uninstall and Cancel runs `uninstall` with the plugin's scope.
  Dialogs use the app's existing modal pattern (focus trapped, Esc cancels).
- **Update** runs `update` with the row's scope, so only that install changes.
- **After any successful action**, a banner (`role="status"`): "Open sessions keep their plugins
  until they reload." with "Reload open sessions". That button calls `agentReloadPlugins(key,
  false)` for each session from `agentList()` that is not closed, one after another. Sessions
  whose answer has `held: true` are collected; the banner then says "Reloading would cost one
  uncached request in N sessions." with "Reload anyway" (the same call with `force: true` for
  those) and "Later". A rejected call adds an error toast "<session folder name>: <message>".
  When all are done: toast "Reloaded N sessions". Nothing reloads without the button.

### Plugins: details

`DetailsFrame` titled with the name, Back "Back to plugins" (focus returns to the row's name
button):

- "from <marketplace> · <version> · <scope phrase>" (user "installed for you, everywhere",
  project "installed for everyone in this folder", local "installed for you, in this folder",
  managed "set by your organisation");
- the description as plain text;
- **Context cost** from `extPluginDetails(id, folder)`: "about N tokens every turn" (N with
  thousands separators); when it reports no figure and no components: "Shown after install";
- **Adds**: counts per kind ("3 skills · 1 agent · 2 hooks · 1 MCP server") and one row per
  component with its tokens when known;
- **Problems**: each error, or "None";
- the switch, Update, Uninstall…, and "Configure in a terminal": `extAgentTerminal(folder, 100,
  30)`, `onOpenTerminal(ptyId, "Agent")`, and the toast "In the terminal, type /plugin to
  configure <name>."

### Marketplaces

- On first visible and on `ext-changed` with `marketplaces`: `extMarketplaces()`.
- Add form: a labelled field "Source" (placeholder "owner/repo, a git URL, a folder, or an https
  URL"), button Add, hint "Adding downloads the marketplace with the agent's tools." Submit runs
  `extMarketplaceAction({ action: "add", source })`; an `invalidInput` error shows under the field
  (`role="alert"`) and keeps the text; success clears it.
- Rows: name; the kind (GitHub, Git, Folder, File, Web address, Other) and the source as text; "N
  plugins" when known; an Update button "Update <name>"; `ActionsMenu` "More actions for <name>"
  with Remove….
- **Remove…** sends `extMarketplaceAction({ action: "remove", name })` and opens no dialog of its
  own: the core's native confirmation lists every plugin the agent will uninstall with it, in every
  scope and folder (P3-T07), which the folder-filtered list here cannot show. `declined` shows the
  toast "Cancelled".
- "Update all" runs `update` with no name.

### Rendering

All text from results is rendered as React text: no `dangerouslySetInnerHTML`, no Markdown, no
links; web addresses are selectable text.

## Tests

- `installed_rows_show_state_scope_and_version`: three plugins (on, off, with an error) → their
  shapes' texts, scope badges, versions and the error line.
- `managed_rows_locked`: a managed plugin's switch is disabled, it has no menu, and it says "set by
  your organisation".
- `switch_enables_and_disables`: toggling sends `disable` then `enable` with the plugin's scope and
  the folder.
- `install_menu_scopes_follow_folder`: with `folder: null` project and local are disabled and
  described by "Choose a folder first"; with a folder all three send the right scope.
- `uninstall_project_plugin_offers_turn_off`: "Turn off for me" sends `disable` with scope local;
  "Remove for everyone" sends `uninstall` with scope project.
- `details_show_cost_and_components`: details with 1,200 always-on tokens and three components →
  "about 1,200 tokens every turn", the counts line and the rows; Back returns focus to the row.
- `cost_absent_says_after_install`: no figure and no components → "Shown after install".
- `reload_offer_after_change`: after a done enable, the banner appears; the button calls
  `agentReloadPlugins` for each open session only, in order; nothing is called before the click.
- `held_reload_asks_again`: one held answer → "Reloading would cost one uncached request in 1
  session."; two → "… in 2 sessions."; "Reload anyway" sends `force: true` for the held sessions
  only.
- `needs_terminal_offers_terminal`: a `needsTerminal` failure shows "Install in a terminal", which
  opens a terminal titled "Install: <name>".
- `available_loads_only_on_request`: becoming visible, a folder change and `ext-changed` call
  `extPlugins(folder, false)` only; "Show available plugins" (with the note "This contacts the
  plugin directories." beside it) calls `extPlugins(folder, true)` once.
- `available_list_searchable`: after "Show available plugins", typing filters by name and by
  description.
- `text_rendered_inert`: a description `<img src=x onerror=alert(1)>` and `[a](javascript:x)`
  render as that text; the panel has no `img` and no `a` element from it.
- `marketplace_add_form`: submit sends the source; an `invalidInput` error shows under the field
  and keeps the text.
- `marketplace_remove_asks_in_the_core`: Remove… sends `remove` with the name and renders no
  dialog; a `declined` answer shows "Cancelled".

## Rulings

- No product name in any label.
- The panels never call `invoke` directly; only the wrappers in `extensions/api.ts`.
- The plural rule above ("1 session", "N sessions") applies to every count in these panels.

## Steps

- [ ] Tests written blind and failing.
- [ ] Panels, details, dialogs, reload banner.
- [ ] Screens checked in light and dark in the demo (P3-T12 captures them).
- [ ] `cargo xtask check` passes.
