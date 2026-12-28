---
id: P4-T36
title: "Drop to open"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T21]
test_commit: e3ce7c0abea9b7f83fe687e076c91bc719c4eb02
feat_commit: 343609d413a112323d970d6e54ce6eef9a7d34e7
---

# P4-T36: Drop to open

Lane L. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 11. Files dropped on a pane,
outside a message box, open in viewer tabs there; the core opens only paths the system dropped.

## Files

- Modify: `app/ui/src/workspace/drop/**` (not `limits.ts`): `PaneDrop.tsx` (the stub P4-T21
  mounted), new `paneDrop.css`; `app/src-tauri/src/viewer/dropped.rs`
- Tests: new `app/ui/tests/pane-drop/**`, `app/src-tauri/tests/viewer_dropped.rs`. The test author
  deletes `app/src-tauri/tests/stubs_4b_l.rs` in the `test(P4-T36)` commit
- Changelog: `changelog.d/viewers-drop-to-open.added.md` ("Files dropped on a pane open in a
  viewer tab.")

## Behaviour

- **Core.** `open_dropped_with(state, drops, paths, now)` takes any number of paths. The whole
  drop is claimed with `drops.claim(paths, now)` before any path is read (all or nothing;
  `NotDropped` answers `DROP_AGAIN`), so a path the system did not drop refuses the drop
  untouched. Folders are counted in `folders`, not opened; anything else (devices, missing paths)
  is counted in `refused`; the files past the first `DROP_OPEN_MAX` are counted in `more` and go
  back to the drop log as a new drop, with a new 60 s window, so a later drop of them still opens.
  Each of the first `DROP_OPEN_MAX` files is granted as its own root
  (`ViewerState::admit_dropped`: the file itself, origin picked, regular files only), giving one
  `ViewerFile` each, in order. The drop log's 60 s window is the attachments' (`DROP_TTL`).
- **UI.** `PaneDropTarget` registers one native drag-and-drop listener per pane (through the same
  `getCurrentWebview().onDragDropEvent` the message box uses, positions in physical pixels divided
  by the device pixel ratio), keyed by the pane's box. While a drag is over the pane and not over
  a message box inside it (the message box's box wins, so its attachment drop happens as today),
  the pane shows an outline (`--focus-ring` colour, 2 px, inset) and "Drop to open" centred, with
  `aria-hidden` (a drop is a pointer action; the menu's Open File… is its keyboard twin). On drop,
  `viewerOpenDropped(paths)`; each answered file goes to `onOpen(files, paneId)`, which opens or
  focuses its viewer tab in that pane (the workspace's existing `openViewer`, with the pane named);
  then a notice in the pane: "10 of 14 files opened" when `more`, "Folders open from the sidebar"
  when `folders`, and the core's line on an error.
- **Initial JS.** `PaneDrop.tsx` is initial code; together with P4-T21's share it keeps initial JS
  within the plan cap, 173,920 B: P4-S2's M1 measured P4-T21's mounts at 345 B over 0.11.0's
  173,408 B, a minimal drop target included, so this task has about 260 B for the rest of it
  (measure with the gate). The listener module (`@tauri-apps/api/webview`) is already in
  the first chunk for the message box; nothing new is imported.

## Interfaces

Copied verbatim from P4-T21:

```rust
pub fn open_dropped_with(state: &ViewerState, drops: &DropLog, paths: &[PathBuf], now: Instant)
    -> Result<DroppedOpen, String>;
```

```ts
export const viewerOpenDropped = (paths: string[]) =>
  invoke<DroppedOpen>("viewer_open_dropped", { paths });
type PaneDropProps = { paneId: string; onOpen: (files: ViewerFile[], paneId: string) => void };
type DroppedOpen = { opened: ViewerFile[]; folders: number; refused: number; more: number };
```

`DROP_OPEN_MAX` is in `workspace/drop/limits.ts` and mirrored in `viewer/limits.rs`; `DROP_AGAIN`
("Drop the file again") in `viewer/limits.rs`. `DropLog::claim(&self, paths: &[PathBuf], now:
Instant) -> Result<(), AttachError>` is Plan 3c's.

## Tests

- `only_dropped_paths_open`: a path recorded by `DropLog::record` opens; another answers
  `DROP_AGAIN` and opens nothing.
- `a_drop_is_claimed_once`: the same drop opened twice; the second answers `DROP_AGAIN`.
- `drops_expire`: a drop older than `DROP_TTL` (injected `now`) is refused.
- `dropped_files_are_their_own_root`: `viewer_open_relative` from a dropped Markdown file to its
  neighbour is refused.
- `folders_are_counted_not_opened`, `drop_cap_holds` (10 open, 11 gives `more: 1`).
- `pane_shows_drop_to_open`: with a mocked drag event over the pane.
- `message_box_drops_win`: a drop over a message box inside the pane calls no `viewerOpenDropped`.
- `dropped_files_open_in_that_pane`: two panes; the drop on the right one opens its tabs there.
- `more_than_ten_say_so`, `folders_say_where_they_open`.

## Steps

- [ ] Test author (blind): the tests above, deleting `app/src-tauri/tests/stubs_4b_l.rs`, in the
  `test(P4-T36)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check` (initial JS within the cap).
- [ ] Reviewer: spec compliance, the test diff empty, the gate and the initial measure.
