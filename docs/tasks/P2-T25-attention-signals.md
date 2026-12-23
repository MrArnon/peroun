---
id: P2-T25
title: "Attention signals"
plan: plan-2b-design-pass
status: in-progress
depends_on: [P2-T20, P2-T21, P2-T22]
test_commit: c06ad61
feat_commit: null
---

# P2-T25: Attention signals

**Files:** `app/ui/src/workspace/attention.ts`, `app/ui/src/workspace/store.ts`,
`app/ui/src/workspace/TabStrip.tsx`, `app/ui/src/workspace/LiveSessions.tsx`,
`app/ui/src/StatusBar.tsx`, `app/ui/src/workspace/SettingsView.tsx`,
`app/ui/src/notify.ts`, `app/ui/src/api.ts`, `app/ui/src/App.css`, `app/src-tauri/src/lib.rs`,
`app/src-tauri/Cargo.toml`, `app/src-tauri/capabilities/default.json`; Tests:
`app/ui/tests/attention/*.test.ts(x)`, `app/src-tauri/tests/capabilities.rs`.

**Interfaces:** `attention.ts` exports `type Attention = "needsYou" | "finished" | "failed"` and
`nextAttention(prev: Attention | null, event: AgentEvent, shown: boolean, pending: number):
Attention | null` where `pending` is the number of requests still waiting after the event.
Rules: a request event → `needsYou`; `requestCancelled` or an answer leaving `pending === 0` →
the state before the request (or null); `turnEnd` with `isError` false → `finished` unless
`shown` or `pending > 0`; `turnEnd` with `isError` true, `error`, or `closed` while not shown →
`failed`; `needsYou` always wins while `pending > 0`; showing the tab clears `finished` and
`failed`. `notify.ts` exports `notifyAttention(title: string, state: Attention): Promise<void>`
which posts an OS notification with body "needs your input" / "finished" / "failed" only when the
window is not focused and the setting is on (localStorage `peroun.notifications`, default on),
and `setBadge(count: number)`; both swallow platform errors. Labels: "Needs you", "Finished",
"Failed". Status bar button named "<n> need you" (n ≥ 1); hidden at 0.

**Behaviour:** Tab and Live sessions row show the marker with icon and label (accessible
description on the tab, label text in the row). The badge count equals the sessions in
`needsYou`. Notification body never includes agent or user text. Settings has a Notifications
section with a checkbox named "Notify me when a session needs me or finishes".

**Tests:** attention — `request_sets_needs_you`, `cancel_restores_previous`,
`turn_end_unseen_is_finished`, `turn_end_shown_is_none`, `error_unseen_is_failed`,
`needs_you_wins_while_pending`, `showing_clears_finished_and_failed`; UI — `tab_shows_marker_label`,
`live_row_shows_state_label`, `status_bar_counts_and_focuses_first`,
`notification_only_when_unfocused_and_enabled`, `notification_body_has_no_agent_text`,
`badge_counts_needs_you`, `settings_toggle_persists`; Rust — `notification_permission_granted`.
