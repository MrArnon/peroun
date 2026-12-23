---
id: P2-T28
title: "Modes"
plan: plan-2c-usability
status: in-progress
depends_on: [P2-T24]
test_commit: 6448574
feat_commit: null
---

# P2-T28: Modes

**Files:** `app/ui/src/chat/Composer.tsx` (mode menu), `app/ui/src/chat/ChatView.tsx` (remove the
header select), `app/ui/src/StatusBar.tsx` (remove the mode), `app/ui/src/workspace/SettingsView.tsx`,
`sidecar/src/claude/backend.ts` (start mode, availability); Tests: `app/ui/tests/modes/*.test.tsx`,
`sidecar/tests/modes.test.ts`, plus the older tests that used the header select, moved to the pill.

**Behaviour:** menu Auto, Plan, Accept edits, Manual, More → Don't ask; never bypass. New and resumed
sessions start in Settings → Sessions → "Default mode for new sessions" (Auto by default, stored in
localStorage `peroun.defaultMode`). When the agent reports Auto unavailable, start in the settings
mode and show the reason on the pill. The pill shows the agent-reported mode with "(from your
settings)" when it came from settings.

**Tests:** `menu_lists_real_modes_without_bypass`, `new_session_starts_in_default_mode`,
`resume_starts_in_default_mode`, `auto_unavailable_falls_back_and_explains`,
`pill_shows_reported_mode`, `header_and_status_bar_have_no_mode`, sidecar
`start_mode_passed_to_agent`, `bypass_never_sent`.
