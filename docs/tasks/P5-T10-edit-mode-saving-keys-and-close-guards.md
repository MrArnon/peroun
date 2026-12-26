---
id: P5-T10
title: "Edit mode, saving keys and close guards"
plan: plan-5-editor
status: done
depends_on: [P5-T02]
test_commit: 333f5e9cb5911f4baa2a0d4810566a761e053fbc
feat_commit: f88b1b23d3fa6a76e0e9c43f591f12690c1fed41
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
- Modify: `app/ui/src/workspace/UnsavedDialog.tsx` (P5-T02's placeholder; a lazy chunk with a
  2 KiB budget, loaded when a guard asks, since every close it guards already waits)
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
- **`setViewerMode(tabId, mode, line?)`** changes a viewer tab's mode (and its line when given);
  `ViewerTabProps.onMode` calls it for the tab; `opened` grows so the view applies it.
- **Edit.** The viewer header shows "Edit" for kinds `code`, `markdown` and `html` in modes
  `"file"` and `"diff"`, through the `onEdit` that `ViewerView` passes it (P5-T02); it and ⌘E
  (Ctrl+E) inside the viewer tab switch the tab to `"edit"` at the first shown line, which
  `onEdit` carries.
- **Moving and closing.** Moving a tab to another pane (drag, "Move here", a store move) remounts
  its panel; the editor parks its unsaved state (P5-T02, P5-T08), so nothing is lost and no guard
  asks. Closing a tab, after its guard, calls `drop(path)`, so parked text is forgotten only
  then.
- **`agentBusy`.** The workspace passes `agentBusy: true` to a viewer tab while a live session
  whose folder holds the tab's file is in a turn.
- **Keys and menu.** New actions with their native menu items: `save` "Save" (⌘S, Ctrl+S, File),
  `saveAll` "Save All" (⌥⌘S on macOS; no key elsewhere, since Ctrl+Alt is AltGr on many layouts;
  File), `quickOpen` "Quick Open…" (⌘P, Ctrl+P, File),
  `showFiles` "Files" (⌘⇧E, Ctrl+Shift+E, View), `showSearch` "Search in Files" (⌘⇧F,
  Ctrl+Shift+F, View). `save` saves the focused tab's editor (`editorFor(path)?.save()`), nothing
  for other tabs; `saveAll` runs `saveAll()`; `quickOpen` opens `QuickOpenSlot` over the focused
  pane with the focused tab's folder and the window's recent list; `showFiles` and `showSearch`
  open their activity views through `ShellHandle.showView` (P5-T02), which focuses their field or
  tree; `Shell`'s `onView` gives the slots their `visible`. No action fires while
  `getModifierState("AltGraph")` is true, so AltGr text is typed.
- **Folders for the views.** The focused tab's folder (a chat's or terminal's `cwd`, a viewer
  tab's `cwd` or the session folder its path lies in, the Changes view's `cwd`), else the last
  one; `folders` are `knownRepos()` and the open sessions' folders, without duplicates.
- **The tab guard.** Closing a tab whose path `isDirty` (⌘W, the tab's close button, the tab menu)
  shows `UnsavedDialog`: "Save changes to <name>?" with Save, Don't Save and Cancel. Save →
  `editorFor(path).save()`; `false` keeps the tab and shows the handle's `blocked()` text when it
  has one ("beta.ts mixes line ends; open it to choose"). Don't Save → `discard()` then close.
  Cancel or Escape → nothing. Closing a pane or "Close other tabs" with dirty tabs asks once: "<n>
  files have unsaved changes" with Save All, Discard and Cancel.
- **The quit guard.** The workspace reports `editorDirty(dirtyPaths().length)` once when it mounts
  and whenever the set changes. On `editor://quit-requested` with nothing dirty it calls
  `editorExit()` at once; else it shows the same dialog for all dirty files; Save All
  (`saveAll()` answering `true`) or Discard then calls `editorExit()`; a Save All that answers
  `false` keeps the dialog open and names each file whose handle is `blocked()`; Cancel does
  nothing.
- **Core** (`guard.rs`): `GuardState` holds the reported count and whether the webview confirmed.
  `on_exit_requested`: with a count above 0 and no confirmation, `prevent_exit()` and emit
  `QUIT_EVENT` to the main window (once per request). `on_window_event`: the main window's
  `CloseRequested` with a count above 0 and no confirmation → `prevent_close()` and the same event.
  `editor_exit` sets the confirmation and exits the app (`app.exit(0)`). `on_page_load` resets the
  count to 0 on `PageLoadEvent::Started` only (the hook runs twice per load, on every reload; a
  reloaded webview holds no editors and reports again when it mounts). A count of 0 lets every
  path through as before. Which paths reach which hook (P5-S1's E10): the window's close button
  and Alt+F4 reach `CloseRequested`; the plain Quit item (`app.exit(0)`) reaches `ExitRequested`
  with a code; the last window's close reaches `ExitRequested` only after the window is gone, so
  the guard acts on `CloseRequested`. macOS's predefined Quit item sends `terminate:`, which ends
  the app with `RunEvent::Exit` alone, so `menu.rs` replaces it on macOS with a plain item `quit`
  ("Quit Peroun", ⌘Q, in the app menu) that `on_event` answers with `app.exit(0)`, as elsewhere;
  the Dock's Quit and logging out keep `terminate:` (a known limit and a P2-T16 row).
- One press, one save: the editor binds no save key (P5-T08), so ⌘S reaches the window's handler
  like any app key, and the native menu's report of the same press is folded against it by the
  existing double-report rule of `keyboard.ts`.

**Budget:** about 0.9 KiB of initial JS over P5-T02's build (P5-S1's M1; measure before and after
with the gate's step and Python's `gzip`, and record both in the commit message); as Plan 4 ruled,
the share is guidance and the gate and the plan cap (P5-T02's measured result of the moves plus
1,536 B) are binding. `UnsavedDialog` at most 2 KiB.

## Interfaces

```ts
// workspace/store.ts: the viewer tab kind, now
{ kind: "viewer"; path: string; title: string; line: number | null; column: number | null;
  mode: "file" | "diff" | "edit"; cwd: string | null }
// action
{ type: "setViewerMode"; tabId: string; mode: "file" | "diff" | "edit"; line?: number }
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
    pub fn reset(&self);          // a page load: the count back to 0, no confirmation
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
- `save_from_key_and_menu_saves_once`: a ⌘S keydown, then the native menu's `save` report within
  the fold window → the handle's `save` called once.
- `altgr_text_is_typed_not_saved`: a keydown of `s` with Ctrl and Alt and
  `getModifierState("AltGraph")` true runs no action; ⌥⌘S on macOS runs `saveAll`; Ctrl+Alt+S off
  macOS runs nothing.
- `moving_a_dirty_tab_to_another_pane_keeps_it`: a dirty edit tab moved to the other pane → the
  path stays in `dirtyPaths()` and no dialog shows; closing it there asks.
- `quit_with_nothing_dirty_exits_at_once`: a quit event with no dirty path → `editorExit()` with no
  dialog.
- `count_is_reported_at_mount`: mounting the workspace calls `editorDirty(0)`.
- `blocked_files_are_named`: Save All with a handle whose `save` answers `false` and whose
  `blocked()` names it → the dialog stays and shows that text.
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
- `a_page_load_resets_the_count`: after `set_dirty(2)`, `reset()` makes `should_hold` false.
- `a_new_count_after_confirming_still_lets_go`: after `confirm`, `set_dirty(1)` keeps it false
  (the webview answered for this quit).
- `closing_the_window_is_held_while_unsaved`: through `tauri::test`'s mock runtime, with the
  guard's window hook registered and `set_dirty(1)`, the main window's `close()` leaves the window
  open and emits `QUIT_EVENT` once; at 0 it closes. (The mock's `request_exit` is
  `unimplemented!()`, so `app.exit` and `ExitRequested` with a code are P2-T16 rows.)

Rust, `app/src-tauri/tests/menu.rs` (extended):

- `menu_has_action_items_with_accelerators`: the five new items with their ids, labels and
  accelerators, in File and View; Save All has `Alt+Cmd+S` on macOS and no accelerator elsewhere.
- `quit_is_a_plain_item_everywhere`: the app menu on macOS holds a plain item `quit` ("Quit
  Peroun", `CmdOrCtrl+Q`) and no predefined Quit; the quit id is `quit` on every system, so
  `on_event` answers it with `app.exit(0)` everywhere.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/edit-routing` and `cargo nextest run -p peroun --test editor_guard --test menu`; they
  fail. Commit `test(P5-T10): …`.
- [ ] The tab kind, the action, the Edit button and key, the routing, the keys and menu items,
  the dialog and the guards, `agentBusy`, the folders.
- [ ] The tests pass; `cargo xtask check` passes; initial JS about 0.9 KiB over P5-T02's build and
  under the plan cap.
- [ ] `feat(P5-T10): …`.
