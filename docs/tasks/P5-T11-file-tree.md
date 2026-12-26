---
id: P5-T11
title: "File tree"
plan: plan-5-editor
status: done
depends_on: [P5-T02]
test_commit: 922139c13cfe98ad35e08eca604b9d4d882ba8e7
feat_commit: d1877638d34cae2658d6ffdddfef3f7034afe1c3
---

# P5-T11: File tree

Lane G, first. The lazy `ExplorerPanel` shows a known folder as a tree that loads one level as a
folder opens, with git marks, dimmed ignored entries and "not saved" marks, and opens files for
editing.

## Files

- Modify: `app/ui/src/explorer/ExplorerPanel.tsx` (the placeholder)
- Create: `app/ui/src/explorer/{Tree.tsx,useFolders.ts,marks.ts,ContextMenu.tsx,explorer.css}`
- Tests: `app/ui/tests/explorer/**`, with `../../src/editor/editorApi` mocked (`filesList`,
  `gitStatus`), `../../src/api` and `../../src/viewer/viewerApi` mocked, and
  `../../src/editor/dirty` real
- Changelog: `changelog.d/file-tree.added.md` ("A Files view shows a folder as a tree with git
  marks; files open for editing from it.")

## Behaviour

- **Header.** The folder's name, a menu button listing `folders` (the shown one checked; choosing
  one calls `onFolder`), and "Refresh". No folder → "Open a session or a repository to see its
  files".
- **Tree.** The root level from `filesList(folder, "")`; a folder's children from `filesList(folder,
  rel)` the first time it opens (a "Loading…" item meanwhile; an error as one item with the
  core's text and "Retry"). Folders and links to folders open and close; a link whose `inside` is
  false shows its mark, is dimmed and never opens. `total` above the returned count adds a last
  item "<shown> of <total> shown"; `unreadable` above 0 adds "<n> names could not be shown".
- **Marks** (`marks.ts`): `gitStatus(folder)` with each refresh; an entry's mark is its status's
  (`unstaged` before `staged`): "M" modified, "A" added, "D" deleted, "R" renamed, "T" type changed;
  "U" untracked; "!" conflicted; ignored entries (an ignored folder entry ending in `/` covers
  everything under it) are dimmed with no letter. The letter is text with the Changes view's
  colours; a folder holding any changed or untracked path gets a dot ("changes inside"). A deleted
  file still in the index shows in its folder from the status, dimmed and struck, when `filesList`
  no longer lists it. A path in `dirtyPaths()` (the registry's keys are the core's canonical plain
  paths; the tree builds the same form from `FolderList.root` joined with the entry's relative path
  by the system's separator, `<root>/<rel>` below) gets a filled circle "not saved", following
  `subscribeDirty`.
- **Opening.** Enter or a double-click on a file: `openFile(<root>/<rel>, { edit: true })`; a
  single click or the arrows select. Context menu (Shift+F10 or the menu key too): "Open", "Open to
  the side" (`side: true`), "Copy path", "Copy relative path", "Show in folder" and "Open in
  default app" (the last two through `viewerOpen`, then `viewerReveal` or `viewerOpenDefault`,
  then `viewerClose`, so Plan 4's access and link rules apply).
- **Refresh.** When `visible` becomes true, when the window gains focus (at most once in 5 s), when
  `epoch` grows, after a save of a file inside the folder (a registry change from dirty to clean),
  and with "Refresh": every opened folder is listed again (opened folders stay open; a folder that
  is gone closes), and the status is read again. At most one refresh runs; one asked for during it
  runs after.
- **Keys** (WAI-ARIA tree): one tab stop; Up and Down; Right opens a folder or moves to its first
  child; Left closes or moves to the parent; Home and End; Enter opens; typing letters moves to the
  next item starting with them (type-ahead, 500 ms).
- Names render as text; a name with bidirectional or zero-width characters shows them as visible
  marks (Plan 4's `visibleText`).

**Accessibility:** `role="tree"` with `treeitem`s, `aria-expanded` on folders, `aria-level`,
`aria-setsize`, `aria-posinset`, the git mark and "not saved" in each item's accessible name.

**Budget:** `ExplorerPanel` at most 6 KiB gzip.

## Interfaces

```ts
// explorer/ExplorerPanel.tsx
export default function ExplorerPanel(props: ExplorerProps): JSX.Element;   // P5-T02's props
// explorer/marks.ts
export type TreeMark = { letter: "M" | "A" | "D" | "R" | "T" | "U" | "!" | null; ignored: boolean;
  changesInside: boolean };
export function markFor(rel: string, folder: boolean, status: StatusList): TreeMark;
```

## Tests

UI, `app/ui/tests/explorer/`:

- `shows_the_folder_root`: `filesList` answering `src/`, `README.md` → two tree items, folders
  first; no folder → the empty line.
- `folder_menu_switches`: choosing another folder calls `onFolder` with it.
- `folders_load_when_opened`: Right on `src` calls `filesList(folder, "src")` once and shows its
  children at level 2; closing and opening again does not call it again.
- `errors_show_with_retry`.
- `git_marks_and_ignored_dim`: a status with `src/a.ts` modified, `b.ts` untracked, `dist/`
  ignored and `c.ts` conflicted → "M", "U", dimmed `dist`, "!"; `markFor` gives the same, with
  `unstaged` before `staged`.
- `changed_folders_get_a_dot`: `src` holding a modified file has "changes inside".
- `deleted_files_still_show`: a staged deletion of `old.ts` → a struck, dimmed `old.ts` item.
- `not_saved_marks`: `setDirty("<root>/src/a.ts", true)` adds "not saved" to that item's name
  and removes it when cleared.
- `links_outside_do_not_open`: a link with `inside: false` is dimmed, has no `aria-expanded` and
  Enter does nothing.
- `enter_opens_for_editing`: Enter on `README.md` → `openFile("<root>/README.md", { edit: true
  })`; "Open to the side" adds `side: true`.
- `context_menu_actions`: "Copy path" and "Copy relative path" write the paths to the clipboard;
  "Show in folder" calls `viewerOpen`, `viewerReveal` and `viewerClose` in that order.
- `refresh_keeps_open_folders`: after "Refresh", `src` is still open and listed again; a folder
  answering an error after it vanished closes.
- `refreshes_on_epoch_visibility_and_saves`: a new `epoch`, `visible` turning true and a dirty file
  turning clean each refresh once; two requests during a refresh make one more; two window focus
  events 1 s apart refresh once.
- `bounds_notes`: `total` 12,000 with 10,000 entries → "10,000 of 12,000 shown"; `unreadable` 2 →
  "2 names could not be shown".
- `tree_keys_follow_the_aria_pattern`: Up, Down, Right, Left, Home, End; one tab stop;
  `aria-level`, `aria-setsize`, `aria-posinset`.
- `type_ahead`: typing `re` selects `README.md`.
- `names_are_inert`: a name `<img src=x>` with U+202E shows as text with `<U+202E>`; no `img`.
- `explorer_is_lazy`: `ExplorerSlot` imports `./ExplorerPanel` dynamically.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/explorer`; they fail. Commit `test(P5-T11): …`.
- [ ] The panel, the tree, the marks, the context menu, the refresh rules.
- [ ] The tests pass; `cargo xtask check` passes; `ExplorerPanel` within 6 KiB.
- [ ] `feat(P5-T11): …`.
