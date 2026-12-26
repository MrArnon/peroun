---
id: P5-T10
title: "Edit mode, saving keys and close guards"
plan: plan-5-editor
status: todo
depends_on: [P5-T02]
test_commit: null
feat_commit: null
---

# P5-T10: Edit mode, saving keys and close guards

Lane F. Viewer tabs gain the edit mode and a column; the file tree, quick open, search and go to
definition open files for editing; the keys and menu items for saving, quick open, the Files and
Search views; and the guards that never let unsaved text go without asking, for a tab, a pane,
the window and a quit. This is the plan's only addition to the first chunk after P5-T02.

## Files

- Modify: `app/ui/src/workspace/{store,closedTabs}.ts`, `app/ui/src/workspace/Workspace.tsx`,
  `app/ui/src/keyboard.ts`, `app/ui/src/viewer/header/Header.tsx` (Edit),
  `app/src-tauri/src/menu.rs`, `app/src-tauri/src/editor/guard.rs` (the stub)
- Create: `app/ui/src/workspace/UnsavedDialog.tsx` (initial; small)
- Tests: `app/ui/tests/edit-routing/**`, `app/src-tauri/tests/{menu.rs (extended),editor_guard.rs}`
- Changelog: `changelog.d/unsaved-guards.added.md` ("Closing a tab, a pane or the app with unsaved
  changes asks first; ⌘S, Save All and Quick Open are in the File menu.")

## Behaviour

- **The tab.** The viewer tab kind gains `column: number | null` and mode `"edit"`. `openFile(path,
  { edit: true, line, column, side })` opens (or focuses) the file's tab in mode `"edit"`, beside
  the source tab as Plan 4 places viewer tabs, or in the next pane with `side` (making a split when
  there is one pane); an existing tab in mode `"edit"` stays there and moves to the new line. An
  open without `edit` keeps Plan 4's behaviour, except that an existing tab in mode `"edit"` is
  focused and moved to the line without leaving edit mode. Edit tabs, like viewer tabs, are not
  saved across a restart and are reopened by ⌘⇧T while the window lives (in their mode).
- **`setViewerMode(tabId, mode)`** changes a viewer tab's mode; `ViewerTabProps.onMode` calls it
  for the tab; `opened` grows so the view applies it.
- **Edit.** The viewer header shows "Edit" for kinds `code`, `markdown` and `html` in modes
  `"file"` and `"diff"`; it and ⌘E (Ctrl+E) inside the viewer tab switch the tab to `"edit"` at the
  first shown line.
- **`agentBusy`.** The workspace passes `agentBusy: true` to a viewer tab while a live session
  whose folder holds the tab's file is in a turn.
- **Keys and menu.** New actions with their native menu items: `save` "Save" (⌘S, Ctrl+S, File),
  `saveAll` "Save All" (⌥⌘S, Ctrl+Alt+S, File), `quickOpen` "Quick Open…" (⌘P, Ctrl+P, File),
  `showFiles` "Files" (⌘⇧E, Ctrl+Shift+E, View), `showSearch` "Search in Files" (⌘⇧F,
  Ctrl+Shift+F, View). `save` saves the focused tab's editor (`editorFor(path)?.save()`), nothing
  for other tabs; `saveAll` runs `saveAll()`; `quickOpen` opens `QuickOpenSlot` over the focused
  pane with the focused tab's folder and the window's recent list; `showFiles` and `showSearch`
  open their activity views (as `focusSearch` opens Sessions), and focus their field or tree.
- **Folders for the views.** The focused tab's folder (a chat's or terminal's `cwd`, a viewer
  tab's `cwd` or the session folder its path lies in, the Changes view's `cwd`), else the last
  one; `folders` are `knownRepos()` and the open sessions' folders, without duplicates.
- **The tab guard.** Closing a tab whose path `isDirty` (⌘W, the tab's close button, the tab menu)
  shows `UnsavedDialog`: "Save changes to <name>?" with Save, Don't Save and Cancel. Save →
  `editorFor(path).save()`; `false` keeps the tab. Don't Save → `discard()` then close. Cancel or
  Escape → nothing. Closing a pane or "Close other tabs" with dirty tabs asks once: "<n> files have
  unsaved changes" with Save All, Discard and Cancel.
- **The quit guard.** The workspace reports `editorDirty(dirtyPaths().length)` whenever the set
  changes. On `editor://quit-requested` it shows the same dialog for all dirty files; Save All
  (`saveAll()` answering `true`) or Discard then calls `editorExit()`; Cancel does nothing.
- **Core** (`guard.rs`): `GuardState` holds the reported count and whether the webview confirmed.
  `on_exit_requested`: with a count above 0 and no confirmation, `prevent_exit()` and emit
  `QUIT_EVENT` to the main window (once per request). `on_window_event`: the main window's
  `CloseRequested` with a count above 0 and no confirmation → `prevent_close()` and the same
  event. `editor_exit` sets the confirmation and exits the app (`app.exit(0)`). A count of 0 lets
  every path through as before. P5-S1's E10 names which system paths reach which hook.
- One press, one save: ⌘S inside the editor is handled by the editor and arrives default-prevented
  at the window's handler, which then skips it; the native menu's report of the same press is
  folded by the existing double-report rule of `keyboard.ts`.

**Budget:** at most 1.1 KiB of initial JS over P5-T02's build (measure before and after with the
gate's step and Python's `gzip`, and record both in the commit message).

## Interfaces

```ts
// workspace/store.ts: the viewer tab kind, now
{ kind: "viewer"; path: string; title: string; line: number | null; column: number | null;
  mode: "file" | "diff" | "edit"; cwd: string | null }
// action
{ type: "setViewerMode"; tabId: string; mode: "file" | "diff" | "edit" }
// keyboard.ts: Action gains "save" | "saveAll" | "quickOpen" | "showFiles" | "showSearch"
// workspace/UnsavedDialog.tsx
export function UnsavedDialog(props: { paths: string[]; onSaveAll: () => void;
  onDiscard: () => void; onCancel: () => void }): JSX.Element;   // one path: "Save changes to <name>?"
```

```rust
// editor/guard.rs
impl GuardState {
    pub fn set_dirty(&self, count: u32);
    pub fn confirm(&self);
    /// True when a quit or a close must wait for the webview: unsaved editors, no confirmation.
    pub fn should_hold(&self) -> bool;
}
// menu.rs: the five items above in the spec table the menu test reads, with their accelerators
```

## Tests

UI, `app/ui/tests/edit-routing/`, with `../../src/api` mocked and the views mocked:

- `edit_button_switches_the_tab_to_edit_mode`: a code viewer tab shows "Edit"; clicking it
  dispatches `setViewerMode` with `"edit"`; a table tab shows none.
- `edit_key_in_a_viewer_tab`: ⌘E (Ctrl+E off macOS) inside a code viewer tab does the same.
- `tree_quick_open_and_search_open_for_editing`: `openFile(path, { edit: true, line: 4, column: 2
  })` makes a viewer tab with mode `"edit"`, line 4, column 2, beside the focused tab.
- `side_opens_in_the_next_pane`: `side: true` with one pane makes a split and opens there.
- `chat_links_still_open_the_viewer`: a chat file link opens mode `"file"`; for a file already
  open in edit mode it focuses that tab and keeps `"edit"`.
- `one_tab_per_file_keeps_edit_mode`.
- `save_key_and_menu_save_the_focused_editor`: with a registered editor for the focused tab, the
  `save` action calls its `save` once; for a chat tab nothing.
- `save_all_saves_every_dirty_editor`.
- `closing_a_dirty_tab_asks`: ⌘W on a dirty tab shows "Save changes to beta.ts?"; Save calls
  `save` and closes on `true`, keeps the tab on `false`; Don't Save calls `discard` and closes;
  Cancel keeps it.
- `closing_a_pane_asks_once`: a pane with two dirty tabs → one dialog naming "2 files".
- `dirty_count_reaches_the_core`: `setDirty` twice → `editorDirty(1)` then `editorDirty(2)`.
- `quit_request_asks_and_answers_the_core`: a `editor://quit-requested` event → the dialog; Save
  All with saves answering `true` → `editorExit()`; a failing save → no `editorExit`; Discard →
  `editorExit()`; Cancel → nothing.
- `quick_open_key_opens_the_dialog`: ⌘P (Ctrl+P) renders `QuickOpenSlot` with `open: true`, the
  focused folder and the recent list.
- `files_and_search_keys_open_their_views`.
- `focused_folder_feeds_the_views`: focusing a chat in `/r/alpha` gives the explorer and search
  `folder` `/r/alpha`; `folders` holds the known repositories and session folders once each.
- `agent_busy_follows_live_turns`: a turn starting in the tab's folder sets `agentBusy`, its end
  clears it.
- `edit_tabs_are_not_saved_across_restart` and `closed_edit_tab_reopens_in_edit_mode`.

Rust, `app/src-tauri/tests/editor_guard.rs`:

- `holds_only_with_unsaved_editors`: `should_hold` is false at 0, true after `set_dirty(2)`, false
  after `confirm`.
- `a_new_count_after_confirming_still_lets_go`: after `confirm`, `set_dirty(1)` keeps it false
  (the webview answered for this quit).

Rust, `app/src-tauri/tests/menu.rs` (extended):

- `menu_has_action_items_with_accelerators`: the five new items with their ids, labels and
  accelerators, in File and View.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/edit-routing` and `cargo nextest run -p peroun --test editor_guard --test menu`; they
  fail. Commit `test(P5-T10): …`.
- [ ] The tab kind, the action, the Edit button and key, the routing, the keys and menu items,
  the dialog and the guards, `agentBusy`, the folders.
- [ ] The tests pass; `cargo xtask check` passes; initial JS within 1.1 KiB over P5-T02's build.
- [ ] `feat(P5-T10): …`.
