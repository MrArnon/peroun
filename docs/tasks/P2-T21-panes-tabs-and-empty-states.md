---
id: P2-T21
title: "Panes, tabs and empty states"
plan: plan-2b-design-pass
status: in-progress
depends_on: [P2-T20]
test_commit: 32fcb22
feat_commit: null
---

# P2-T21: Panes, tabs and empty states

**Files:** `app/ui/src/workspace/{Workspace.tsx,Pane.tsx,TabStrip.tsx,EmptyState.tsx,store.ts}`,
`app/ui/src/App.css`; Tests: `app/ui/tests/panes/*.test.tsx`.

**Interfaces:** each tab is `role="tab"` (existing) with a leading icon by kind and, when it has
unseen activity, a dot with the accessible description "New activity". Transcripts open as normal
tabs (several allowed; opening an already open one focuses it). `EmptyState({ variant: "app" |
"pane" | "history" })`: "app" — heading "No sessions open", buttons "New session" and "Open a recent
session" (a list of the five most recent history rows); "pane" — heading "This pane is empty",
buttons "New session", "Move the current tab here" (enabled when another pane has an active tab);
"history" — heading "No sessions yet" with one line of help.

**Behaviour:** Split adds an empty pane after the focused one (max 4, existing). Closing a pane's
last tab closes the pane unless it is the only pane. Unseen: a chat tab gets the dot when a
`textDelta`, `assistantMessage`, request or `turnEnd` event arrives while it is not the active tab
of the focused pane; showing it clears the dot. Saved layouts from 0.2.0 load: unknown fields
ignored, missing tabs dropped, an unusable layout becomes one empty pane.

**Tests:** `transcripts_open_as_tabs_and_refocus`, `tab_icons_by_kind`, `unseen_dot_set_and_cleared`,
`last_tab_close_closes_pane_unless_only`, `empty_pane_actions`, `app_empty_state_lists_recent`,
`old_layout_loads`.
