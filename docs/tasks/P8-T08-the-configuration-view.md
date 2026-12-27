---
id: P8-T08
title: "The configuration view"
plan: plan-8-agent-configuration
status: done
depends_on: [P8-T02]
test_commit: 39e548b4c371625507d5c8c3368e79df5b7f0c3d
feat_commit: dadc3dcf210e2e8ff5159d200fcd45e11a1e15ce
---

# P8-T08: The configuration view

Lane E. Plan: `docs/plans/plan-8-agent-configuration.md`; spec Section 2. The lazy `ConfigView` in
the sidebar: the folder selector, the Settings, Hooks and Files tabs, the levels in their precedence
and every list the overview answers. Forms, the hook editor and the review dialog are later tasks;
this one opens them through their slots.

## Files

- Modify: `app/ui/src/config/ConfigView.tsx` (the placeholder's body)
- Create: `app/ui/src/config/view/**` (the tabs and rows), `app/ui/src/config/config.css`
- Tests: new `app/ui/tests/config-view/**`, against a mock of `config/configApi.ts` and synthetic
  overviews
- Changelog: `changelog.d/agent-configuration-view.added.md` ("Agent configuration: every level of
  the agent's settings, hooks, instructions, agents, commands, skills and output styles in one view,
  with the level each value comes from.")

## Behaviour

- **Opening.** The activity bar item (P8-T02) shows the view; it calls `configOverview(folder)` when
  it mounts, when the folder changes, on Refresh, after any save the view or a slot reports, and
  when the stamp poll finds a change. The stamp poll runs every `STAMP_POLL_MS` only while the view
  is visible (the document visible and the view the sidebar's current one), by calling
  `configStamps(folder)` and comparing the answer with the one taken with the last overview; only a
  different fingerprint calls `configOverview`. It never polls when hidden, and never calls
  `configOverview` from the poll otherwise.
- **Folder selector.** "Everywhere" first, then the folders the sidebar already knows (known
  repositories and open sessions' folders), each by its group label as the sidebar shows it; the
  choice is kept in the window's storage.
- **Tabs.** Settings, Hooks and Files, as a WAI-ARIA tab list; the choice is kept per window.
- **Status.** "Read 2 min ago" (relative, updated each minute), "Reading…", or the last error, and
  Refresh. `provenance` when not `null` shows as one line above the Settings tab's sections.
- **Settings tab.** "Levels": each `LevelInfo` highest first (managed, command line, local, project,
  user, as answered), its name, its root in code style, its items' presence ("`settings.json`, not
  present"), its `readOnly` line and its truncated and unreadable counts ("12 more not listed", "2
  could not be read"); the command line level shows `commandLine`'s model, mode and profile, or the
  spec's line. Then the sections Permissions, Environment, Model, Status line, Output style and
  Other keys: each shows its `effective` rows (the value and "from Project"), the rows that are
  `overridden` ("User sets `opus`; overridden"), and for lists each level's entries with the level
  beside each; a `hidden` value shows "Hidden" and a `partly` value its masked text; a default mode
  of `bypassPermissions` shows read-only with `NO_BYPASS_LINE`. The Model section shows
  `env.ANTHROPIC_MODEL` and `model` together, naming which wins. Each section's "Edit" opens
  `ConfigFormsSlot` with
  the section and the writable levels; Other keys has, per writable level with a settings file and
  no `secret`, "Open as text" (`configOpen` of that level's settings item, then `openEditor`), and
  for a level with `secret` the line `TEXT_SECRET_FILE` in place of the button.
- **Hooks tab.** For each event of the overview's hooks, in the agent's order: each `HookRow`'s
  level, matcher (or "every"), command in code style, timeout, "Off" when `on` is false, and buttons
  that open `HookEditorSlot` (edit, test run, remove, the switch; P8-T10 fills them). When
  `allHooksOff` is not empty one line above the list says "All hooks are off, set at User level"
  (every level named, "and"), with "Turn hooks back on" (`HookEditorSlot` with `allHooks`); else
  "Turn all hooks off" opens the same. `status`, when set, shows as one line. "Add hook" opens
  `HookEditorSlot` with no hook.
- **Files tab.** Groups Instructions, Memory, Agents, Commands, Skills and Output styles, each with
  its count; each `ConfigItem` row shows its name in code style, its level, its description, its
  `problem` as a warning line, "Overridden by Project" from `shadowedBy`, and `readOnly`. Selecting
  a row calls `configOpen(id)` and passes the answered path to `openEditor`, which opens it in an
  editor tab with `edit: true` and `config: true`; an error shows inline on the row. "New…",
  "Delete" and "Backups…" open `ConfigFormsSlot` (P8-T09 fills them).
- **Other agents.** One line at the end of the Levels list: "Other agents keep their own
  configuration."
- **Text.** Every string from the overview is a text node; hidden bidirectional and zero-width
  characters show as `<U+202E>` marks (the chat's helper); paths, keys, names and commands in code
  style. Colour never alone: levels, "Off", "Overridden" and problems are words.
- **Focus.** Opening a drill-down moves focus to its heading; Back returns it to the row.

## Interfaces

From P8-T02, copied verbatim:

```ts
// ConfigViewSlot's props
type ConfigViewProps = { folders: { path: string; label: string }[]; visible: boolean;
  openEditor(path: string): void };
// config/configApi.ts (used here)
function configOverview(folder: string | null): Promise<ConfigOverview>;
function configStamps(folder: string | null): Promise<string>;
function configOpen(itemId: string): Promise<string>;
// slots opened from here
// ConfigForms { form: FormRequest; overview: ConfigOverview; onDone(saved: boolean): void }
// HookEditor { request: HookRequest; overview: ConfigOverview; onDone(saved: boolean): void }
// config/types.ts (P8-T02, frozen), copied verbatim
type FormKind = "permissions" | "environment" | "model" | "statusLine" | "outputStyle";
type FormRequest =
  | { kind: FormKind; target: ConfigTarget }
  | { kind: "new"; target: ConfigTarget; itemKind: ItemKind }
  | { kind: "delete" | "backups"; itemId: string };
type HookRequest =
  | { kind: "add"; target: ConfigTarget; event: string | null }
  | { kind: "edit" | "run" | "remove"; hookId: string }
  | { kind: "switch"; hookId: string; on: boolean }
  | { kind: "allHooks"; target: ConfigTarget; off: boolean };
  // allHooks off: set disableAllHooks at target; on: remove it at target (one level per request)
```

The view builds each request: a form's "Edit" a `FormKind` request for that level, "New…" `new`,
a row's "Delete" and "Backups…" `delete` and `backups`; "Add hook" `add`, a hook's "Edit", "Test
run" and "Remove" `edit`, `run` and `remove`, its switch `switch` with the new state, "Turn all
hooks off" `allHooks` with `off: true` at the picked level, and "Turn hooks back on" one `allHooks`
with `off: false` per writable level that sets it.

The types of `config/types.ts` as the spec's Shared types give them (`ConfigOverview`, `LevelInfo`,
`ConfigItem`, `SettingsView`, `SettingRow`, `Masked` with `partly`, `HookRow` with
`commandHidden`, `FormRequest`, `HookRequest`), and from `config/limits.ts` `STAMP_POLL_MS`,
`NO_BYPASS_LINE`.

## Tests

- `activity_item_opens_the_view`: clicking "Agent configuration" shows the view and calls
  `configOverview(null)` once.
- `folder_selector_lists_everywhere_and_known_folders`: the choice calls `configOverview(path)` and
  is kept.
- `levels_show_highest_first`.
- `read_only_levels_say_why`: managed and a linked file show their lines.
- `settings_tab_shows_winners_and_overridden`: a model set at two levels; a list at two levels shows
  both with their levels.
- `other_keys_are_listed_masked`: a hidden value reads "Hidden"; "Open as text" is absent for a
  `secret` level and shows its line.
- `hooks_tab_lists_by_event`: events in order, matcher "every", "Off" rows, the all-hooks line
  naming every level that sets it, and the `status` line.
- `files_tab_groups_and_shadow_marks`.
- `selecting_a_file_opens_the_editor`: `configOpen` then `openEditor` with the answer; an error
  shows on the row.
- `status_line_and_refresh`.
- `stamp_poll_only_while_visible`: with fake timers, `configStamps` is called while visible and not
  while the document is hidden or another view is current; an unchanged fingerprint never calls
  `configOverview`, a changed one calls it once.
- `masked_and_bypass_values_show_their_lines`: a `partly` value shows its masked text, a
  `bypassPermissions` mode shows `NO_BYPASS_LINE`, and `env.ANTHROPIC_MODEL` is named as the winner
  over `model`.
- `provenance_fallback_is_said`.
- `other_agents_line`.
- `config_text_is_inert`: a description with `<img src=x onerror=…>`, ANSI and U+202E renders as
  text with a visible mark; no element is made from it.
- `config_view_is_lazy`: the view and `configApi` load only when the item is opened.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec.
- [ ] Implement until green; `cargo xtask check` (the chunk within `ConfigView`'s 14 KiB).
- [ ] Commits `test(P8-T08): …` and `feat(P8-T08): …`; review; set this task `done`.
