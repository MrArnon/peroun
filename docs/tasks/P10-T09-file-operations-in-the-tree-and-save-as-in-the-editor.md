---
id: P10-T09
title: "File operations in the tree and Save As in the editor"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02]
test_commit: 8142da1e952b05bb1af48a8e8adb3aa4b512288b
feat_commit: 3270b41caec9051ec069eb799fc13a47b548ea56
---

# P10-T09: File operations in the tree and Save As in the editor

Lane D. Spec: Section 7.1; Plan 5b's P5-T23 rebased on 1.0.0 and cut to the scope (no write back,
no link question, no encodings). The tests mock `editor/editorApi.ts`, so the task needs nothing of
the core but its types.

## Files

- Modify: `app/ui/src/explorer/{ExplorerPanel,Tree,ExplorerSlot}.tsx`,
  `app/ui/src/explorer/{rows,useFolders}.ts`, `app/ui/src/explorer/explorer.css`,
  `app/ui/src/workspace/treeDrag/treeDrag.ts` (folder targets), `app/ui/src/editor/EditorView.tsx`
  (its `saveAs`)
- Create: `app/ui/src/explorer/actions/{FileActions,NameField,MoveList}.tsx` (the lazy
  `FileActions` chunk, 4 KiB), `app/ui/src/editor/files/saveAs.ts`
- Tests: new `app/ui/tests/{p10-file-actions,p10-save-as}/**`; delete
  `app/ui/tests/interfaces-10/lane-d.test.ts`
- Changelog: `changelog.d/file-operations-tree.added.md`

## Behaviour

- **The menu.** A folder's context menu gains "New file…", "New folder…", "Rename…", "Move to…",
  "Delete"; a file's "Rename…", "Move to…", "Delete"; the view's toolbar "New file" and "New folder"
  for the folder shown. Keys on a focused item: ⌥⌘N on macOS, Alt+N elsewhere (new file in it, or
  beside a file), ⇧⌥⌘N or Alt+Shift+N (new folder), F2 (rename), Delete and ⌘⌫ (delete), as
  P10-S1 E8 ruled; each shown as the item's hint. No single letter: printable keys stay the tree's
  type-ahead. The menu's code (`FileActions`) loads on its first use.
- **The name field** (`NameField`): an inline text box at the place the item will be (top of the
  folder's entries for a new one, the row for a rename), labelled "New file name", "New folder name"
  or "New name for beta.ts"; a rename selects up to the last dot (the whole name for a folder or a
  dot file). Each keystroke checks the UI's mirror of the rules (empty, `.` and `..`, separators,
  control characters, `.git`, 255 bytes, and on Windows the reserved names and characters) and
  shows the fixed line under the field; Enter sends only a name that passes; Escape or leaving the
  field cancels; the core's refusal shows in the field's place and keeps the field.
- **After a create** the tree reloads that folder and selects the new item; a new file opens in the
  editor (`openFile(path, { edit: true })`).
- **After a rename or a move** the slot's `onRetarget(from, to)` takes the core's answer (P10-T02's
  wire: `dirty.move` first, then the store's `retargetViewer`; spec, Amendments from the design
  review, A15); `EditorView` honours a pending move: on unmount it parks under the new path, and
  on mount at a path with moved state it opens the new viewer id and keeps the unsaved text; the
  tree reloads both parents and selects
  the item at its new place; an open editor's language document closes and opens again under the
  new name (`EditorView`'s path change).
- **Move.** A tree drag (Plan 9's, `treeDrag.ts`) over a folder row or the root row shows "Move to
  src" and moves there on drop; over the item's own folder it shows nothing and does nothing;
  Escape cancels. "Move to…" opens `MoveList`, a listbox dialog of the known folder's folders
  (loaded one level at a time through `filesList`) with a filter field; Enter moves there.
- **Delete.** A file with unsaved text, or a folder holding one (`dirtyPaths()` under it), shows
  "beta.ts has unsaved changes; save or discard them first" and stops. Otherwise the core asks
  natively; `cancelled` changes nothing; `done` reloads the parent; an open clean editor shows its
  gone state through Plan 5's stamp check.
- **Save As** (`EditorHandle.saveAs`, reached by P10-T02's key and menu): after `beforeSave`, calls
  `editorSaveAs(id, text, lineEnds, dirtyPaths())`; `saved` calls `EditorProps.onRetargetTab(from,
  to)` (P10-T02), so this tab shows the new path and other tabs of the old file stay on it; a clean
  tab already open on the new path closes; the old file keeps its text; `cancelled` does nothing; an
  error shows its line in the editor's bar.

**Accessibility:** the name field is a labelled text box with its error as its description; the
drag has the "Move to…" equivalent; the move list is a WAI-ARIA listbox in a dialog; focus returns
to the tree item after each action.

## Interfaces

Copied from P10-T02:

```ts
export const filesCreate: (cwd: string, rel: string, name: string, kind: "file" | "folder") =>
  Promise<FileOpOutcome>;
export const filesRename: (cwd: string, from: string, to: string) => Promise<FileOpOutcome>;
export const filesDelete: (cwd: string, rel: string) => Promise<FileOpOutcome>;
export const editorSaveAs: (id: string, text: string, lineEnds: "lf" | "crlf", dirty: string[]) =>
  Promise<SavedAs>;
type FileOpOutcome = { kind: "done"; from: string | null; to: string } | { kind: "cancelled" };
type SavedAs = { kind: "saved"; id: string; path: string; base: EditBase } | { kind: "cancelled" };
export const MAX_NAME_BYTES = 255;                       // releaseLimits.ts
// ExplorerProps gains onRetarget: (from: string, to: string) => void (P10-T02)
// EditorHandle gains saveAs?: () => Promise<void> (P10-T02)
type DropTarget = /* Plan 9's */ | { kind: "terminal"; el: HTMLElement; onInsert(text: string): void }
  | { kind: "folder"; el: HTMLElement; rel: string; onMove(rel: string): void };   // this task
```

## Tests

UI, `app/ui/tests/p10-file-actions/`: `menus_offer_new_rename_move_delete`,
`keys_have_no_single_letter`, `name_field_checks_as_you_type` (255 and 256 bytes; `CON` on
Windows rules), `enter_creates_and_opens_a_new_file`, `escape_cancels`,
`rename_selects_up_to_the_last_dot`, `rename_retargets_open_tabs`, `a_drag_onto_a_folder_moves`,
`move_to_lists_folders`, `delete_stops_on_unsaved_text`, `delete_cancelled_changes_nothing`,
`core_refusals_show_in_place`, `a_rename_keeps_unsaved_text`,
`the_actions_chunk_loads_on_first_use`, `focus_returns_to_the_tree`.

UI, `app/ui/tests/p10-save-as/`: `save_as_retargets_this_tab_only`,
`cancelled_save_as_does_nothing`.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T09)`.
- [ ] Implementer until green; the chunk within 4 KiB and `ExplorerPanel` within 8 KiB;
  `cargo xtask check`; `feat(P10-T09)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **Keys (P10).** With Alt held, match the letter by `code` (`KeyN`); ⌥N is a dead key on macOS. The
  keys act only while the tree has focus.
