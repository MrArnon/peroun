---
id: P9-T11
title: "Drag from the file tree"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T10]
test_commit: 99641a2f5da4b4e064cdb2809d9a90c83cee4cc0
feat_commit: 472982343b2314eb6ed6cd136cb4b1f9b66cd3e9
---

# P9-T11: Drag from the file tree

Lane D, after P9-T10. Spec: Goal 15, Research R8, Design 16, Decisions 27, 36 and 52. The owner:
dragging a file from the tree to a chat or a pane does nothing; make it work, possibly with a
modifier, and make it clear.

## Causes

- The tree has no drag source at all. The webview's own drag events would not reach a drop target
  anyway: the window's native drop handler takes them (P9-S1 E8), which is why Peroun's tabs use a
  pointer-driven drag of their own.
- The attach command takes only paths the window's native drop event recorded
  (`attachment_add_paths` → `drops.claim`, `attachments/mod.rs:343`, `store.rs:326`), so a path from
  a page-driven drag would always be refused (`NotDropped`). That guard must stay: without it a
  page script could attach any file, and an image is read into the message the agent and the model
  service receive. So the tree gets its own command, bound to the known folders.

## Files

- Modify: `app/src-tauri/src/attachments/tree.rs`, `app/ui/src/explorer/{Tree,ExplorerPanel}.tsx`,
  `app/ui/src/explorer/explorer.css`, `app/ui/src/chat/treeDrop.ts`
- Create: `app/ui/src/workspace/treeDrag/{treeDrag.ts,treeDrag.css}` (the lazy chunk `treeDrag`)
- Create tests: `app/src-tauri/tests/tree_attach.rs`, `app/ui/tests/p9-tree-drag/**`
- Changelog: `changelog.d/tree-drag.added.md`

## Behaviour

### The command

- `attachment_add_tree_paths(key, paths)`: the session must be open (as `attachment_add_paths`
  checks it); at most `TREE_ATTACH_MAX` (20) paths a call, else refused before any is read; each
  path through `admit_tree_paths(paths, known)` with the app's known folders: canonicalised, it must
  lie inside a known folder (`check_known` on its folder, `resolve_inside` for the path), so a link
  that resolves outside is refused; a missing path is refused; files and folders are taken. One
  refused path refuses the call with its reason, as `add_all` does. The admitted paths go through
  `add_blocking`, so files, folders and images follow today's attachment rules and limits.
- `attachment_add_paths` and its drop log are unchanged; a page-driven path never reaches them.

### The drag

- A primary-button press on a tree row loads the `treeDrag` chunk; a move of `TREE_DRAG_START_PX`
  (6 px) or more before release starts a drag of that row's file or folder. A press released
  sooner is a click, as today.
- While dragging, a label follows the pointer (offset 12 px, `pointer-events: none`, `role="status"`
  so the action is announced): the row's name and, by the target under the pointer:
  - a message box (an element registered by `useTreeDrop`): "Attach"; with Shift held "Insert as
    @mention";
  - a pane (`.pane` with its pane id): a file "Open here", a folder "Folders do not open here";
  - elsewhere: the name only.

  The target is outlined as `PaneDrop` outlines one (`--focus`, 2 px). The label follows Shift as it
  is pressed and released during the drag. While the drag runs, every frame in the panes (`iframe`)
  and the editor take `pointer-events: none`, restored when it ends.
- Release over a message box: without Shift, `onAttach([path])` (the composer's attach path over
  `attachmentAddTreePaths`, wired by P9-T02, so chips and errors show as for a dropped file); with
  Shift, `onInsert(mention)`, where `mention` is `mentionText` of the path relative to the session's
  folder when it is inside it, else the full path quoted as `mentionText` quotes. Release over a
  pane: a file opens there through `openFile(path, { pane })`; a folder does nothing. Escape, a
  release elsewhere, or a lost pointer ends the drag with no action. The press takes pointer
  capture on the row (`setPointerCapture`), and `pointercancel` and `lostpointercapture` end the
  drag as a lost pointer (P9-S1 E8: with the window's native drop handler on, the page gets no
  `dragover` or `drop` on macOS and Windows, and pointer events over a frame go to the frame).
- `useTreeDrop(box, target)` registers the box as a drop target for the drag chunk while mounted.
- The tree's header hint (below the folder picker): "Drag a file to a message box to attach it,
  with Shift to mention it." It shows until the first successful drop, then is remembered as seen
  in the webview's storage.

## Interfaces

```rust
// app/src-tauri/src/attachments/tree.rs
pub const TREE_ATTACH_MAX: usize = 20;
pub fn admit_tree_paths(paths: &[String], known: &[PathBuf]) -> Result<Vec<PathBuf>, String>;
#[tauri::command]
pub async fn attachment_add_tree_paths(app: AppHandle, key: String, paths: Vec<String>)
    -> Result<Vec<Attachment>, String>;
```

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

Rust tests use temporary folders as known folders; UI tests drive pointer events with
`elementFromPoint` stubbed to the target under the pointer.

## Tests

- `tree_attach_refuses_paths_outside_the_folder` (Rust): a path in a temporary folder that is not
  known is refused, and nothing is attached.
- `tree_attach_refuses_links_out`: a link inside a known folder that resolves outside it is refused.
- `tree_attach_takes_a_folder`: a folder inside a known folder is admitted.
- `tree_attach_is_capped`: 20 paths are admitted, 21 refused before any is read.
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
- `frames_take_no_pointer_events_while_dragging`: during a drag every pane's frame has
  `pointer-events: none`; after it, its earlier value.
- `escape_cancels`: Escape during a drag ends it with no call.
- `the_drag_chunk_loads_on_press`: the chunk is not imported before the first press.

## Steps

- [x] Test author: the tests above; commit `test(P9-T11)`.
- [x] Implementer until green; `cargo xtask check`; `feat(P9-T11)`.
- [x] Reviewer: spec compliance, the test diff empty, the gate, the `treeDrag` and `ExplorerPanel`
  budgets.
