---
id: P2-T32
title: "Live sessions"
plan: plan-2c-usability
status: in-progress
depends_on: [P2-T24]
test_commit: d754dab
feat_commit: null
---

# P2-T32: Live sessions

**Files:** `app/ui/src/workspace/LiveSessions.tsx`, `app/ui/src/workspace/store.ts`,
`app/ui/src/workspace/SettingsView.tsx`, `app/ui/src/App.css`; Tests: `app/ui/tests/live/*.test.tsx`.

**Behaviour:** the remove button is a 16 px icon button named "Remove from Live" with a tooltip,
always visible (the title truncates); closed sessions leave Live after the chosen time (15 min,
60 min default, 4 h, never; `peroun.liveRemoval`); a Failed session stays until seen; "Clear closed"
on the Live heading; running and idle sessions are never removed.

**Tests:** `remove_button_named_and_visible`, `closed_removed_after_60_minutes`,
`failed_stays_until_seen`, `clear_closed_removes_only_closed`, `removal_setting_persists`,
`running_never_removed`.
