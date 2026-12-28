---
id: P9-T11
title: "Drag from the file tree"
plan: plan-9-release-1-0
status: todo
depends_on: [P9-T10]
test_commit: null
feat_commit: null
---

# P9-T11: Drag from the file tree

Lane D, after P9-T10. Spec: Goal 15, Research R8, Design 16, Decision 27. The owner: dragging a file
from the tree to a chat or a pane does nothing; make it work, possibly with a modifier, and make it
clear.

## Cause

The tree has no drag source at all. The webview's own drag events would not reach a drop target
anyway: the window's native drop handler takes them (P9-S1 E8), which is why Peroun's tabs use a
pointer-driven drag of their own.

## Files

- Modify: `app/ui/src/explorer/{Tree,ExplorerPanel}.tsx`, `app/ui/src/explorer/explorer.css`,
  `app/ui/src/chat/treeDrop.ts`
- Create: `app/ui/src/workspace/treeDrag/{treeDrag.ts,treeDrag.css}` (the lazy chunk `treeDrag`)
- Create tests: `app/ui/tests/p9-tree-drag/**`
- Changelog: `changelog.d/tree-drag.added.md`

## Behaviour

- A primary-button press on a tree row loads the `treeDrag` chunk; a move of `TREE_DRAG_START_PX`
  (6 px) or more before release starts a drag of that row's file or folder. A press released
  sooner is a click, as today.
- While dragging, a label follows the pointer (offset 12 px, `pointer-events: none`, `role="status"`
  so the action is announced): the row's name and, by the target under the pointer:
  - a message box (an element registered by `useTreeDrop`): "Attach"; with Shift held "Insert as
    @mention";
  - a pane (`.pane` with its pane id): a file "Open here", a folder "Folders do not open here";
  - elsewhere: the name only.
  The target is outlined as `PaneDrop` outlines one (`--focus`, 2 px). The label follows Shift as
  it is pressed and released during the drag.
- Release over a message box: without Shift, `onAttach([path])` (the attach path of a dropped system
  file, through `attachmentAddPaths`); with Shift, `onInsert(mention)`, where `mention` is
  `mentionText` of the path relative to the session's folder when it is inside it, else the full
  path quoted as `mentionText` quotes. Release over a pane: a file opens there through
  `openFile(path, { pane })`; a folder does nothing. Escape, a release elsewhere, or a lost pointer
  ends the drag with no action.
- `useTreeDrop(box, target)` registers the box as a drop target for the drag chunk while mounted.
- The tree's header hint (below the folder picker): "Drag a file to a message box to attach it,
  with Shift to mention it." It shows until the first successful drop, then is remembered as seen
  in the webview's storage.

## Interfaces

```ts
// app/ui/src/chat/treeDrop.ts
export function useTreeDrop(box: RefObject<HTMLElement | null>,
  target: { sessionKey: string; cwd?: string; onAttach: (paths: string[]) => void;
    onInsert: (text: string) => void }): void;
// app/ui/src/workspace/treeDrag/treeDrag.ts
export function startTreeDrag(press: PointerEvent, item: { path: string; kind: "file" | "folder";
  name: string }, deps: { openFile: OpenFile; targets: () => DropTarget[] }): void;
export type DropTarget = { el: HTMLElement; kind: "box"; sessionKey: string; cwd?: string;
  onAttach: (paths: string[]) => void; onInsert: (text: string) => void }
  | { el: HTMLElement; kind: "pane"; paneId: number };
// app/ui/src/releaseLimits.ts
export const TREE_DRAG_START_PX = 6;
```

Tests drive pointer events with `elementFromPoint` stubbed to the target under the pointer.

## Tests

- `a_press_that_moves_starts_a_drag`: 6 px starts it, 5 px does not.
- `a_click_still_opens`: a press and release without movement opens the file as today.
- `drop_labels_match_the_action`: over a box "Attach", with Shift "Insert as @mention", over a pane
  "Open here", a folder over a pane "Folders do not open here".
- `dropping_on_a_message_box_attaches`: `onAttach` gets the file's path once.
- `shift_inserts_a_mention`: with Shift, `onInsert` gets `@src/app.ts` and a space for a file inside
  the session's folder, and `@"src/my notes.md"` and a space for one with a space.
- `paths_outside_the_session_insert_whole`: a file outside the session's folder inserts its full
  path as a mention.
- `dropping_on_a_pane_opens_there`: `openFile` gets the path with that pane's id.
- `folders_do_not_open_in_a_pane`: a folder dropped on a pane calls nothing; on a box it attaches.
- `escape_cancels`: Escape during a drag ends it with no call.
- `the_drag_chunk_loads_on_press`: the chunk is not imported before the first press.

## Steps

- [ ] Test author: the tests above; commit `test(P9-T11)`.
- [ ] Implementer until green; `cargo xtask check`; `feat(P9-T11)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate, the `treeDrag` and `ExplorerPanel`
  budgets.
