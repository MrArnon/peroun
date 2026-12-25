---
id: P3-T37
title: "Keys, reopened tabs and session names"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T36, P3-T35]
test_commit: 3335ea95866eaff5a29ca1c3b407a79c18693feb
feat_commit: 9148ba19cd776c6528d8a407371ab49f051f54b2
---

# P3-T37: Keys, reopened tabs and session names

Lane I, second, after P3-T35 (it uses `sessionMeta.ts`). New keys and menu items; a stack of
closed tabs to reopen; custom names in tabs; unread marks set and cleared by what the user sees;
live states passed to the sidebar filter.

## Files

- Modify: `app/ui/src/keyboard.ts`, `app/ui/src/workspace/Workspace.tsx`,
  `app/ui/src/workspace/store.ts`, `app/ui/src/workspace/TabStrip.tsx`, `app/src-tauri/src/menu.rs`
- Create: `app/ui/src/workspace/closedTabs.ts`
- Tests: `app/ui/tests/workspace-3c/keys.test.ts`, `app/ui/tests/workspace-3c/keys-ui.test.tsx`,
  `app/ui/tests/workspace-3c/reopen.test.tsx`, `app/ui/tests/workspace-3c/names-unread.test.tsx`,
  `app/src-tauri/tests/menu.rs` (extended)
- Changelog: `changelog.d/session-keys.added.md`

## Behaviour

### Keys (`keyboard.ts`)

| Action | macOS | Others |
| --- | --- | --- |
| `nextSession` | ⌃Tab | Ctrl+Tab |
| `previousSession` | ⌃⇧Tab | Ctrl+Shift+Tab |
| `reopenTab` | ⌘⇧T | Ctrl+Shift+T |
| `focusMessage` | ⌘L | Ctrl+L |
| `newTerminal` | ⌃\` | Ctrl+\` |

- `actionFor` keeps every existing rule and adds these: Tab with Ctrl and no Meta or Alt (Shift
  picks the previous one) on every system; Backquote (`code` `Backquote`, or the key \`) with Ctrl
  alone on every system; the primary modifier with Shift and `KeyT` (or `t`/`T` on a Latin layout);
  the primary modifier with `KeyL` (or `l`). The other existing refusals of Shift stay.
- `shortcutLabel` gives "⌃Tab", "⌃⇧Tab", "⌘⇧T", "⌘L", "⌃\`" on macOS and "Ctrl+Tab",
  "Ctrl+Shift+Tab", "Ctrl+Shift+T", "Ctrl+L", "Ctrl+\`" elsewhere.
- Keys that a terminal tab consumes stay its own (a stopped or prevented event is ignored, as
  today), so Ctrl+L still clears a shell.

### Menu (`menu.rs`)

New items in the `ACTIONS` table, each sending its id as a `menu-action`:
`` ("newTerminal", "New Terminal", "Ctrl+`", File) ``, `("reopenTab", "Reopen Closed Tab",
"CmdOrCtrl+Shift+T", File)`, `("focusMessage", "Focus Message Box", "CmdOrCtrl+L", View)`,
`("nextSession", "Next Session", "Ctrl+Tab", View)`, `("previousSession", "Previous Session",
"Ctrl+Shift+Tab", View)`. On macOS an accelerator the menu library refuses is dropped from that
item (the webview's key still works) rather than failing the menu.

### What each action does (`Workspace.tsx`)

- **Next and previous session:** the chat tabs in pane order, then tab order. From the focused
  pane's active tab (or, when it is not a chat, from the last chat tab activated) to the next or
  previous one, wrapping; that tab is activated and its pane focused. No chat tabs → nothing.
- **Focus message box:** the focused pane's active chat tab, else the chat tab activated last
  (which is activated): its message box gets focus. None → nothing.
- **New terminal:** `openShell` (P3-T36) with the focused pane's active chat's folder, else `null`.
- **Reopen closed tab:** see below.

### Closed tabs (`closedTabs.ts`)

- Closing a tab pushes it on a stack of at most 10 (the oldest dropped): a chat tab whose session
  has an agent session id as `{ kind: "chat", agentSessionId, cwd, title }`; a transcript tab as
  `{ kind: "transcript", session }`; a Changes tab as `{ kind: "changes", key, cwd }`. Terminal
  tabs and chat tabs without an id are not remembered.
- Reopen pops the newest: a chat whose session is still live gets its tab back (activated); else
  it resumes as Continue does (the folder, the id, the Settings start mode); a transcript reopens
  as one; a Changes tab reopens while its chat state is known, else the next entry is tried.

### Names and unread

- Chat tab titles show `displayName(agentSessionId, <its title>)`; transcript tabs
  `displayName(sessionId, <its title>)`; they follow renames at once.
- When a session's attention mark becomes "finished" or "failed" while it is out of view (the
  window unfocused, or its tab not the active tab of any pane, as for notifications), its agent
  session id is marked unread. Activating its chat tab or its transcript tab marks it read.
- SessionSidebar gets `liveStates`: for each live session with an agent session id, `needsYou`
  when its attention mark is "needs you", else `running` while its state is `running` or
  `waiting`.

Initial JS grows by at most 0.25 KiB with P3-T30's key.

## Interfaces

```ts
// keyboard.ts: Action gains "nextSession" | "previousSession" | "reopenTab" | "focusMessage" |
// "newTerminal"
// closedTabs.ts
export const MAX_CLOSED = 10;
export type ClosedTab =
  | { kind: "chat"; agentSessionId: string; cwd: string; title: string }
  | { kind: "transcript"; session: TranscriptSource }
  | { kind: "changes"; key: string; cwd: string };
export function pushClosed(t: ClosedTab): void;
export function popClosed(): ClosedTab | null;
export function closedCount(): number;
// store.ts
export function chatTabOrder(state: WorkspaceState): string[];   // chat tab ids in pane/tab order
```

## Tests

`app/ui/tests/workspace-3c/keys.test.ts`:

- `new_actions_on_mac`: ⌃Tab, ⌃⇧Tab, ⌘⇧T, ⌘L and ⌃\` give the five actions; ⌘Tab, ⌥⌃Tab and
  ⌘⇧L give none.
- `new_actions_elsewhere`: Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+Shift+T, Ctrl+L and Ctrl+\` give them;
  Ctrl+Alt+Tab none.
- `layouts`: a non-Latin layout's `KeyT` with Shift and the primary key gives `reopenTab`;
  Backquote by `code` gives `newTerminal`.
- `old_rules_hold`: ⌘N, ⌘W, ⌘1 still map; ⌘⇧N still gives nothing.
- `labels`: `shortcutLabel` for each new action on both platforms.

`app/ui/tests/workspace-3c/keys-ui.test.tsx`, through `Workspace`:

- `next_and_previous_session_wrap`: chats `a` and `b` in pane 1 and `c` in pane 2, `a` active →
  ⌃Tab activates `b`, again `c` (focusing pane 2), again `a`; ⌃⇧Tab from `a` gives `c`.
- `focus_message_box`: ⌘L with a chat active → its "Message" box has focus; with a transcript
  active → the last chat activated is shown and its box focused.
- `new_terminal_uses_the_chat_folder`: ⌃\` → `ptyOpenShell("/repo/alpha", …)`; with no chat →
  `ptyOpenShell(null, …)`.
- `terminal_keeps_its_keys`: Ctrl+L pressed inside a terminal tab (event stopped by it) runs no
  action.

`app/ui/tests/workspace-3c/reopen.test.tsx`:

- `closed_chat_resumes`: closing a chat whose session has id `id-1` (confirming), then ⌘⇧T →
  `agentStart` with `resumeId: "id-1"` and its folder; a chat tab opens.
- `closed_transcript_reopens`: closing a transcript tab, then ⌘⇧T → the transcript tab is back.
- `stack_is_bounded_and_skips_terminals`: closing a terminal remembers nothing; eleven closes keep
  ten.
- `live_session_gets_its_tab_back`: a chat tab removed while its session is still live (Live row
  kept) → reopen adds its tab without a new start.

`app/ui/tests/workspace-3c/names-unread.test.tsx`:

- `tabs_show_custom_names`: `setSessionMarks("id-1", { name: "Alpha work" })` → the chat tab and
  the transcript tab of `id-1` read "Alpha work"; clearing the name restores their titles.
- `finished_out_of_view_marks_unread`: `id-1`'s chat behind another tab finishes a turn →
  `sessionMarks("id-1").unread` is true; activating its tab clears it.
- `visible_finish_stays_read`: the same with its tab active in a focused window → not unread.
- `live_states_reach_the_sidebar`: a session asking a question → the sidebar's Needs you filter
  shows its row.

Rust, `app/src-tauri/tests/menu.rs`: `menu_has_action_items_with_accelerators` also expects
`` ("newTerminal", "Ctrl+`") ``, `("reopenTab", "CmdOrCtrl+Shift+T")`, `("focusMessage",
"CmdOrCtrl+L")`, `("nextSession", "Ctrl+Tab")` and `("previousSession", "Ctrl+Shift+Tab")`, each
once.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace app/ui test:run -- tests/workspace-3c` and `cargo nextest run -p
  peroun --test menu`; they fail. Commit `test(P3-T37): …`.
- [ ] `keyboard.ts`; the menu items; `closedTabs.ts` and the close path; the five actions in
  `Workspace.tsx`; names in tabs; unread marks; `liveStates`.
- [ ] The tests pass, and every existing workspace, keyboard and menu test; `npm run --workspace
  app/ui typecheck`; `cargo xtask check`; `cargo xtask windows-check` and `cargo xtask linux`
  for the menu.
- [ ] Changelog fragment ("New keys: next and previous session, reopen a closed tab, focus the
  message box, new terminal. Renamed sessions keep their names in tabs, and sessions that finish
  out of view are marked unread.") and `feat(P3-T37): …`.
