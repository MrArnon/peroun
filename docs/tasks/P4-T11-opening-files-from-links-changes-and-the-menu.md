---
id: P4-T11
title: "Opening files from links, Changes and the menu"
plan: plan-4-viewers
status: done
depends_on: [P4-T02]
test_commit: d4c9c0251c72ac3c95cf4125de07c22ce98f9c22
feat_commit: 55c6056524aea8df3a13f5017573ab619d75114b
---

# P4-T11: Opening files from links, Changes and the menu

Lane F. The workspace gains the viewer tab kind and the ways to open it: chat file links, "Open"
in the Changes view, File → Open File… with ⌘O or Ctrl+O, and ⌘⇧T. This task holds most of the
plan's initial JS (at most 0.9 KiB of the 1.2 KiB, with the four `api.ts` wrappers and the
open-file context it puts to use; P4-S1).

## Files

- Modify: `app/ui/src/workspace/{store,closedTabs}.ts`, `app/ui/src/workspace/Workspace.tsx`,
  `app/ui/src/workspace/SettingsView.tsx`, `app/ui/src/keyboard.ts`,
  `app/ui/src/chat/FileLink.tsx`, `app/ui/src/changes/ChangesView.tsx`, `app/src-tauri/src/menu.rs`
- Tests: `app/ui/tests/viewer-routing/**`; `app/src-tauri/tests/menu.rs` (extended)
- Changelog: `changelog.d/file-links-open-viewer.changed.md` ("Chat file links open in Peroun's
  viewer at their line; ⌘-click or Ctrl-click, or the setting, opens the default app as before.")

## Behaviour

- **Tab kind.** `Tab` gains `{ id: "viewer:" + path; kind: "viewer"; path; title; line; mode;
  cwd }`; the action `openViewer { path, line?, mode?, cwd?, paneId?, afterTabId? }` adds the tab
  after `afterTabId` in `paneId` (else the focused pane's end) and activates it, or, when a tab
  for that path exists anywhere, activates it and sets its `line` and `mode`. `title` is the last
  path segment. Viewer tabs are left out of the saved layout; `closedTabs` remembers them, and
  ⌘⇧T (Ctrl+Shift+T) reopens one with its path, line and mode.
- **Render.** The workspace renders a viewer tab as `ViewerSlot` with `visible` (it is the active
  tab of a pane), `epoch` and `openFile`. `epoch` starts at 0 and grows each time a live session
  whose `cwd` is the tab's `cwd`, or contains its `path`, ends a turn (the same signal the Changes
  view refreshes on).
- **Open a file.** `openFile(path, { line, mode, cwd })` from a tab: `viewerOpen(path)` → for kind
  `other` call `viewerOpenDefault(id)`; otherwise dispatch `openViewer` beside that tab with the
  answer's `path` (canonical, without a Windows verbatim prefix), so one file reached from a
  link, from the Changes view or through a symlink gets one tab; then `viewerClose(id)` (the tab
  opens its own id). A refused `viewerOpen` falls back to
  `openPath(path)` (the link rule of before) for a chat link, and to the fixed error line of the
  pane for the others.
- **Context.** Each chat, transcript and Changes tab's content is wrapped in an
  `OpenFileContext.Provider` whose `openFile` opens beside that tab with its folder as `cwd`;
  viewer tabs pass the same function to `ViewerSlot` (so a Markdown link opens beside the viewer).
- **File links.** `FileLink`'s click and Enter: when a context exists, `linksOpenInViewer()` is
  true and neither ⌘ (macOS) nor Ctrl (others) is held → `openFile(abs, { line })` with the
  link's parsed line; otherwise `openPath(abs)` as before. "Show in folder" does not change.
- **Changes view.** "Open" calls `openFile(abs, { mode: "diff", cwd })` when a context exists,
  else `openPath` as before.
- **Open File….** A File menu item "Open File…" with ⌘O (Ctrl+O elsewhere), and the same key in
  the window: `viewerPick()`; `null` does nothing; a file opens in the focused pane at its end (kind
  `other` → the default app), then the picked id is closed.
- **Setting.** Settings → Sessions gains a switch "Open file links in Peroun" (on by default)
  bound to `linksOpenInViewer` and `setLinksOpenInViewer`.

## Interfaces

```ts
// workspace/store.ts
export type ViewerTab = { id: string; kind: "viewer"; path: string; title: string;
  line: number | null; mode: "file" | "diff"; cwd: string | null };
// Action gains:
//   | { type: "openViewer"; path: string; line?: number; mode?: "file" | "diff";
//       cwd?: string; paneId?: number; afterTabId?: string }
//   | { type: "turnEnded"; cwd: string }
export function viewerTabId(path: string): string;      // "viewer:" + the probe's ViewerFile.path
// closedTabs.ts: ClosedTab gains { kind: "viewer"; path; line; mode; cwd }
// keyboard.ts: the action "openFile" with ⌘O / Ctrl+O; menu.rs: the item `openFile`, like
// `newSession` and `reopenTab`, so `menu::on_event` emits it as that action
```

Existing interfaces the tests rely on (unchanged by this task):

```ts
// workspace/store.ts
export type Tab = { id: string; kind: "start" } | { id: string; kind: "transcript"; … }
  | { id: string; kind: "chat"; key: string; title: string; cwd: string }
  | { id: string; kind: "changes"; key: string; cwd: string; title: string }
  | { id: string; kind: "terminal"; … };               // gains ViewerTab
export type Layout = { panes: { tabs: string[]; active: string | null }[]; focus: number };
export function layoutOf(state: WorkspaceState): Layout;
export function saveLayout(layout: Layout): void;     // localStorage "peroun.workspace.layout"
export function loadLayout(): Layout | null;
// workspace/closedTabs.ts
export const MAX_CLOSED = 10;
export type ClosedTab = { kind: "chat"; … } | { kind: "transcript"; … }
  | { kind: "changes"; key: string; cwd: string };
export function pushClosed(t: ClosedTab): void; export function popClosed(): ClosedTab | null;
// api.ts
export const openPath = (abs: string) => invoke<void>("open_path", { path: abs });
export const resolvePath = (cwd: string, path: string) =>
  invoke<string | null>("resolve_path", { cwd, path });
// chat/FileLink.tsx
export const LinkRoot: React.Context<string | undefined>;   // the session folder
export function FileLink(props: { text: string; epoch?: string }): ReactNode;
  // text like "src/beta.ts:42"; a resolved link renders a role="link" span and a button
  // "Reveal <text>"; the line comes from `parsePathRef(text)` in chat/links.ts
// changes/ChangesView.tsx: the shown file's header has a button named "Open"; its handler
//   resolves the path with `resolvePath(cwd, path)` and today calls `openPath(abs)`
```

The workspace state gains `viewerEpochs: Record<string, number>` (by folder); `turnEnded` bumps
the folder's entry.

## Tests

UI, `app/ui/tests/viewer-routing/`, with `../../src/api` mocked:

- `link_opens_a_viewer_tab_at_the_line`: a chat with a resolved link `src/beta.ts:42`; a click →
  `viewerOpen` with the absolute path, a viewer tab after the chat tab, `line` 42, `mode` `file`,
  `cwd` the chat's folder; `viewerClose` of the probe id.
- `modifier_click_uses_the_default_app`: ⌘-click (macOS platform mocked) and Ctrl-click (others)
  → `openPath(abs)`, no tab.
- `setting_off_uses_the_default_app`: with `peroun.viewer.openLinks` = `"system"` → `openPath`.
- `other_kind_goes_to_the_default_app`: `viewerOpen` answering kind `other` →
  `viewerOpenDefault(id)`, no tab.
- `refused_link_falls_back_to_the_default_app`: `viewerOpen` rejecting → `openPath(abs)`.
- `one_tab_per_file`: opening the same path twice from two chats → one tab, activated; a link to
  `/r/link/a.ts` and Changes' `/r/a.ts`, both probes answering `path` `/r/a.ts` → one tab keyed
  `viewer:/r/a.ts`.
- `reopening_moves_to_the_new_line`: the second open with line 7 sets the tab's `line` to 7.
- `opens_beside_the_source_tab`: from a chat in pane 2 at index 0 of three tabs → the viewer tab
  is at index 1 of pane 2.
- `changes_open_shows_the_diff`: "Open" in a Changes tab → a viewer tab with `mode` `diff` and the
  Changes tab's folder as `cwd`.
- `open_file_uses_the_core_dialog`: ⌘O → `viewerPick`; its answer opens a tab in the focused pane;
  the picked id is closed.
- `cancelled_dialog_opens_nothing`: `viewerPick` answering `null` → no tab, no error.
- `viewer_tabs_are_not_saved`: the saved layout after opening a viewer tab holds no `viewer:` id.
- `closed_viewer_tab_reopens`: close it, then ⌘⇧T → the same path, line and mode.
- `turn_end_bumps_the_epoch`: a session in `/r` ends a turn → the viewer tab for `/r/a.ts` gets
  `epoch` 1; one in `/s` leaves it at 0.
- `settings_switch_round_trips`: the "Open file links in Peroun" switch is on by default; turning
  it off stores `"system"`; a remount shows it off.

Rust, `app/src-tauri/tests/menu.rs`:

- `menu_has_action_items_with_accelerators` (extended): the File menu holds `openFile` with
  `CmdOrCtrl+O`.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/viewer-routing` and `cargo nextest run -p peroun --test menu`; they fail. Commit
  `test(P4-T11): …`.
- [ ] The store's tab kind, actions and epochs; the closed-tab stack; rendering and contexts.
- [ ] `FileLink`, the Changes view's "Open", the menu item and key, the setting.
- [ ] The tests pass; `cargo xtask check` passes; initial JS grows by at most 0.9 KiB over
  P4-T02's (record both in the commit message).
- [ ] `feat(P4-T11): …`.
