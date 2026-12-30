---
id: P10-T23
title: "Terminal attention and the settings switches"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T22]
test_commit: 225da5a7e18f4911615f407a8172d04e9a9e58a6
feat_commit: 9a8e0c2c0ffe36dd1ab7117e498d6994505c3705
---

# P10-T23: Terminal attention and the settings switches

Lane M, after P10-T22. Spec: Section 20, Decisions 50 to 52. The tests mock the core.

## Files

- Modify: `app/ui/src/workspace/{terminalNotify.ts,TerminalNotifySettings.tsx}`
- Tests: new `app/ui/tests/p10-terminal-notify/**`
- Changelog: `changelog.d/terminal-notify-settings.added.md`

## Behaviour

- **Settings → Notifications** (`TerminalNotifySettings`, lazy): "Also notify for agent sessions in
  terminals" (off). Turning it on calls `notifyHooksPreview(true)` and shows Plan 8's preview (the
  two entries, the file they go in, the backup) with "Add" and "Cancel"; "Add" applies it; Cancel
  leaves the switch off. Turning it off shows the removal's preview the same way. The switch reads
  its state from the agent's settings each time the view opens (the entries are there or not). A
  second switch, "Also from other terminals" (off), shown under the first, is kept by the core.
  Both read `notifyHooksState()` when the view opens; the second calls `notifyOthersSet(on)`.
- **Attention** (`terminalNotify.ts`, loaded after the first paint by P10-T02's wire): on
  `terminal-attention`, dispatches `terminalAttention { tab, kind }` and calls `notifyAttention`
  with "Terminal: `<tab title>` needs you" (`waiting`) or "Terminal: `<tab title>` finished"
  (`finished`), the tab's id as its key, so Show opens the tab; a call with no tab says "An agent
  in another terminal needs you" (or "… finished") and opens nothing. Plan 9's rules (in front,
  the test, the in-window notice) apply unchanged.
- No text from the agent ever appears: the notice holds the kind and the tab's own title.
- Budgets: `terminalNotify` within 2 KiB; nothing in the first chunk beyond P10-T02's wire.

## Interfaces

```ts
export const notifyHooksPreview: (on: boolean) => Promise<Preview>;   // agentsApi.ts (P10-T02)
export const notifyHooksApply: (previewId: string) => Promise<void>;
export const notifyOthersSet: (on: boolean) => Promise<void>;
export const notifyHooksState: () => Promise<{ on: boolean; others: boolean }>;
export function onTerminalAttention(cb: (e: { tab: string | null;
  kind: "waiting" | "finished" }) => void): () => void;
type WorkspaceAction = /* … */ | { type: "terminalAttention"; tab: string;
  kind: "waiting" | "finished" };                                   // P10-T02
```

## Tests

UI, `app/ui/tests/p10-terminal-notify/`: `the_switch_shows_the_entries_and_asks`,
`off_removes_them`,
`the_other_terminals_switch`, `a_waiting_call_marks_the_tab_and_notifies`,
`finished_marks_and_clears_when_shown`, `notices_carry_no_agent_text`,
`the_listener_loads_after_the_first_paint`.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T23)`.
- [ ] Implementer until green; the budget; `cargo xtask check`; `feat(P10-T23)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
