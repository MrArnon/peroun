---
id: P3-T36
title: "Changes, terminal and fork tabs"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T19]
test_commit: 021fe384d5760a6c2a0ca10246def5cde150a415
feat_commit: c194f9590a3a378a18e9874ae070dbe64eabb7b7
---

# P3-T36: Changes, terminal and fork tabs

Lane I, first. A chat's header gains "Changes" and "Terminal"; the workspace opens a Changes tab, a
shell terminal tab, and a forked session's tab with its draft. The core and the views land in
other lanes; tests mock them.

## Files

- Modify: `app/ui/src/workspace/Workspace.tsx`, `app/ui/src/workspace/store.ts`,
  `app/ui/src/workspace/TabStrip.tsx`, `app/ui/src/workspace/Pane.tsx`
- Create: `app/ui/lazy-chunks.d/ChangesView.json` (`{ "kb": 16 }`)
- Tests: `app/ui/tests/workspace-3c/changes-tab.test.tsx`,
  `app/ui/tests/workspace-3c/terminal-tab.test.tsx`, `app/ui/tests/workspace-3c/fork-tab.test.tsx`
- Changelog: `changelog.d/terminal-tab.added.md`

## Behaviour

- **Header actions.** Every chat tab passes ChatView an `actions` node with two buttons:
  - "Changes" with the diff glyph and, when the session touched files, their count
    (`touchedFiles(items, cwd)`: inside plus outside), named "Changes, 3 files" (or "Changes" with
    none). It opens the session's Changes tab.
  - "Terminal" with the terminal icon, named "Open a terminal in this folder".
- **Changes tab.** A new tab kind `{ id: "changes:<key>", kind: "changes", key, cwd, title }` with
  the title "Changes — <folder name>". Opening it when it exists activates it; else it is added to
  the pane that holds the session's chat tab, right after that tab, and activated. It renders
  `ChangesSlot` with the shared chat store. Changes tabs are not saved in the layout (a reload
  closes them). The tab strip shows the diff glyph for this kind.
- **Terminal tab.** "Terminal" calls `ptyOpenShell(cwd, { cols: 120, rows: 30 })` and adds a
  terminal tab with the title "Terminal — <folder name>" and an empty `sessionId` to the focused
  pane; a failure shows in that pane's error line, as other failures do. `openShell(cwd | null)` is
  the one function P3-T37's key reuses.
- **Fork tab.** ChatView's `onForked(session, draft)`: the chat store is settled for the new key,
  its draft set to `draft`, the requested mode recorded (`modeRequested` with the session's
  `permissionMode`), and the chat tab added to the same pane right after the source chat's tab and
  activated; the message box of the new tab gets focus.
- New tabs and buttons use existing tokens and icons. Initial JS grows by at most 0.2 KiB for the
  Changes entry and 0.15 KiB for the terminal.

## Interfaces

```ts
// store.ts
// Tab gains | { id: string; kind: "changes"; key: string; cwd: string; title: string }
// Action gains
//   | { type: "openChanges"; key: string; cwd: string }
//   | { type: "addChat"; session: LiveSession; paneId?: number; afterTabId?: string }  // changed
//   | { type: "addTerminal"; ptyId: string; sessionId: string; title?: string }        // as today
// layoutOf leaves out tabs of kind "changes".
export const changesTabId: (key: string) => string;   // "changes:<key>"
```

## Tests

UI, through `Workspace` with `../../src/api` mocked as the existing workspace tests do, a live
chat `s-1` in `/repo/alpha`, and `../../src/changes/touched` mocked to answer three files.

`app/ui/tests/workspace-3c/changes-tab.test.tsx`:

- `changes_button_counts_files`: the chat header has "Changes, 3 files".
- `changes_opens_beside_the_chat`: pressing it adds "Changes — alpha" right after the chat tab in
  its pane and activates it; pressing again adds nothing and activates it.
- `changes_tab_renders_the_slot`: the active Changes tab renders the slot (its fallback "Loading
  changes…" or the mocked view).
- `changes_tabs_are_not_saved`: `layoutOf` of a state holding one leaves it out.

`app/ui/tests/workspace-3c/terminal-tab.test.tsx`:

- `terminal_opens_in_the_folder`: "Open a terminal in this folder" → `ptyOpenShell("/repo/alpha",
  { cols: 120, rows: 30 })`; a terminal tab "Terminal — alpha" is added and active.
- `terminal_failure_shows_in_the_pane`: a rejection "Not a folder Peroun knows" → the pane's error
  line says it; no tab.

`app/ui/tests/workspace-3c/fork-tab.test.tsx`:

- `fork_opens_beside_with_the_draft`: calling the chat's `onForked` with a session `s-2` and the
  draft "try again" → a chat tab for `s-2` right after `s-1`'s, active, its message box holding
  "try again" and focused.
- `fork_records_the_mode`: the new key's chat state has `requestedMode` equal to the session's
  `permissionMode`.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace app/ui test:run -- tests/workspace-3c`; they fail. Commit
  `test(P3-T36): …`.
- [ ] The tab kind and actions in `store.ts`; the header actions, `openShell`, the fork handler and
  the Changes tab in `Workspace.tsx`; the glyph in the tab strip; the budget file.
- [ ] The tests pass, and every existing workspace test; `npm run --workspace app/ui typecheck`;
  `cargo xtask check` (the `ChangesView` chunk now exists and is within 16 KiB).
- [ ] Changelog fragment ("Open a shell terminal in a session's folder from its header.") and
  `feat(P3-T36): …`.

## Measured

Initial JS, gzip -9, against the merged tests (169165 B), at the first fix round:

- Header "Changes" button and count: 129 B; the Changes tab in the store and the tab strip: 128 B;
  `ChangesSlot` (its lazy import and fallback): 131 B. Together 388 B, over the 0.2 KiB line.
- The glyph module (`chat/glyphs.tsx`) newly in the initial chunk: 620 B, shared with the message
  box once it imports the same module.
- Terminal button and `openShell`: 133 B, within 0.15 KiB.
- Total 170487 B (166.5 KiB), under the 170 KiB gate.

At the third fix round, measured by removing each piece from the build (170512 B in all):

- Header "Changes" button and count with the Changes tab: 251 B, over the 0.2 KiB line (205 B).
  Removing either one alone shows less (86 B and 94 B), because the other keeps the glyph module.
- `ChangesSlot` entry: 115 B. With it, the Changes entry is 366 B.
- The glyph module: 620 B, as before.
