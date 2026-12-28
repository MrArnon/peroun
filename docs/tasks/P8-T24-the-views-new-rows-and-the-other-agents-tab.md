---
id: P8-T24
title: "The view's new rows and the other agents tab"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T14]
test_commit: 798ede68fa22b4b4ee0740a618f1b2600100c719
feat_commit: a188a6e0370f9cb48a74876a40cdcb928fd707b5
---

# P8-T24: The view's new rows and the other agents tab

Lane F, first. Plan: `docs/plans/plan-8b-agent-configuration-follow-up.md`; spec Section 12. The
Files and Hooks tabs show what plugins bring, a skill's files, an instruction file's imports, the
keyboard settings and deleted files; the lazy "Other agents" tab shows other agents' files as
masked text; forms of a read-only level are disabled. Tests run against mocks of
`config/configApi.ts`, so nothing here waits for the core lanes.

## Files

- Modify: `app/ui/src/config/ConfigView.tsx`, `app/ui/src/config/OtherAgentsTab.tsx`,
  `app/ui/src/config/view/**`, `app/ui/src/config/config.css`
- Create: `app/ui/src/config/others/**` (the tab's parts)
- Tests: new `app/ui/tests/config-rows/**`, `app/ui/tests/config-others/**`
- Changelog: none (the core tasks' fragments describe the features)

## Behaviour

- **Plugin items.** When the view opens, when the folder changes and on Refresh (never on the 5 s
  stamp poll), the view calls `configPluginItems(folder)` beside `overview`; its items join the
  Files tab's groups after the levels' rows and its hooks the Hooks tab's events, each with "From
  plugin `<id>`" (the id in code style) and its `readOnly` line, no Delete, Backups, switch, Edit,
  Remove or Test run; a plugin item still opens in the editor (read-only, the core says so). The
  answer's `status` shows in the view's status line. While it loads the levels' rows show as before.
- **Expanders.** A skill row whose items have children (`parent` its id) gets a toggle button
  (`aria-expanded`, named "Files of `<name>`") listing them by name, each opening in the editor; an
  instruction row likewise for its imports ("Imports of `<name>`"), each with its `importSpec` in
  code style, its `problem` or `readOnly` line, and opening only when it has no `readOnly`. Nested
  imports nest one level per `parent`, indented.
- **Keyboard.** A "Keyboard" group after "Output styles" holds the `keybindings` items, with "New…"
  at the user level only.
- **Deleted files.** "Deleted files…" ends the Files tab; it opens a drill-down listing
  `configDeleted()` (label, level, path, its backups with time and size); choosing a backup calls
  `configRestoreDeleted` and opens Plan 8's review dialog through `ConfigDiffSlot`; after a save the
  list and the overview read again.
- **Other agents tab.** The fourth tab. `OtherAgentsTab` (lazy) calls `configOtherAgents(folder)`
  when shown and on Refresh; per agent a heading with its id in code style and "Installed" or "Not
  found", its `note` when set, and its files (label, level, "Not present" or the size); choosing a
  present file opens a drill-down with Back that calls `configOtherText(itemId)` and shows the text
  in a `<pre>` as text nodes, hidden characters as visible marks (Plan 8's helper), with "N values
  hidden" and "Cut at 1 MiB" when they apply, and the line "Read-only. Peroun shows these files;
  each agent reads them itself." The Plan 8 line "Other agents keep their own configuration." goes.
- **Read-only levels.** A level whose `LevelInfo.readOnly` is set shows its line, and its forms,
  hook switches, "New…", "Delete" and "Backups…" are disabled with that line as their description;
  an error the core answers with a ruled line is shown as the error.
- **Text and accessibility.** No product or brand name; agents by their ids in code style; the tab
  in the existing tablist with arrow keys; expanders and the drill-down move focus as Plan 8's do;
  colour never the only signal (plugin and read-only rows say so in words).

## Interfaces

Copied verbatim from P8-T14 and Plan 8 (`app/ui/src/config/types.ts`, `configApi.ts`):

```ts
type ItemKind = "settings" | "instructions" | "memory" | "agent" | "command" | "skill"
  | "outputStyle" | "skillFile" | "keybindings";
type ConfigItem = { id: string; level: Level; kind: ItemKind; name: string; path: string;
  description: string | null; problem: string | null; readOnly: string | null;
  shadowedBy: Level | null; plugin?: string | null; parent?: string | null;
  importSpec?: string | null };                         // the new fields optional; missing = null
type HookRow = { id: string; level: Level; event: string; matcher: string | null;
  type: string; command: string; commandHidden: boolean; timeout: number | null; on: boolean;
  editable: boolean; runnable: boolean; plugin?: string | null };
type PluginItems = { items: ConfigItem[]; hooks: HookRow[]; status: string | null };
type DeletedFile = { id: string; level: Level; kind: ItemKind; label: string; path: string;
  backups: Backup[] };
type OtherLevel = "system" | "user" | "project";
type OtherFile = { id: string; level: OtherLevel; label: string; path: string; exists: boolean;
  bytes: number | null; problem: string | null };
type OtherAgent = { id: string; installed: boolean; files: OtherFile[]; note: string | null };
type OtherAgents = { agents: OtherAgent[] };
type OtherText = { text: string; masked: number; cut: boolean };
export const configPluginItems = (folder: string | null) => invoke<PluginItems>(…);
export const configDeleted = () => invoke<DeletedFile[]>(…);
export const configRestoreDeleted = (deletedId: string, backupId: string) => invoke<Preview>(…);
export const configOtherAgents = (folder: string | null) => invoke<OtherAgents>(…);
export const configOtherText = (itemId: string) => invoke<OtherText>(…);
export function OtherAgentsTabSlot(props: { folder: string | null }): JSX.Element;
```

`ConfigOverview`, `LevelInfo`, `Preview`, `Backup`, `ConfigDiffSlot` and the other wrappers are
Plan 8's (P8-T02).

## Tests

All against mocked wrappers, with synthetic names (`alpha/`, `demo-tools@demo-market`, `gemini`):

- `plugin_rows_show_their_plugin`: plugin items sit after the levels' rows with "From plugin" and
  their id, and offer no Delete or Backups.
- `skill_rows_expand_to_files`: the toggle shows the files, `aria-expanded` follows, and choosing
  one calls `configOpen` with its id.
- `instruction_rows_expand_to_imports`: imports show their spec and lines; an outside import offers
  no open; a nested import sits under its parent.
- `keyboard_group_lists_keybindings`: the group holds the item; "New…" is offered at the user level
  only.
- `plugin_hooks_have_no_controls`: no switch, Edit, Remove or Test run on a plugin hook.
- `deleted_files_list_and_restore_through_review`: the list shows each file and its backups;
  choosing one opens the review dialog with the mocked preview, and Save reads the list again.
- `other_agents_tab_lists_agents_and_files`: each agent with "Installed" or "Not found", its note,
  its files with "Not present" or a size.
- `other_text_pane_is_inert`: a text holding `<img src=x onerror=…>`, a bidirectional override and
  a tag character renders as text with visible marks; "3 values hidden" and "Cut at 1 MiB" show.
- `other_agents_tab_is_lazy`: the tab's chunk loads only when the tab is first shown, and a fresh
  view calls no `configOtherAgents`.
- `plugin_items_ask_on_open_and_refresh_only`: with fake timers, `configPluginItems` is called on
  open, on a folder change and on Refresh, and not on stamp polls.
- `read_only_levels_disable_forms`: a level with `readOnly` disables its Edit, switches and New
  with the line; a ruled error from a mocked save shows the line.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec.
- [ ] Implement until green; `cargo xtask check` (the lazy-chunk budgets included).
- [ ] Commits `test(P8-T24): …` and `feat(P8-T24): …`; review; set this task `done`.
