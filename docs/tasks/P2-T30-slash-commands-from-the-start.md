---
id: P2-T30
title: "Slash commands from the start"
plan: plan-2c-usability
status: in-progress
depends_on: [P2-T24]
test_commit: 43bc6f9
feat_commit: null
---

# P2-T30: Slash commands from the start

**Files:** `sidecar/src/claude/backend.ts`, `sidecar/src/claude/map.ts`, `app/ui/src/chat/reducer.ts`,
`app/ui/src/chat/Composer.tsx`; Tests: `sidecar/tests/commands.test.ts`,
`app/ui/tests/commands/*.test.tsx`, an e2e check in `app/src-tauri/tests/e2e_agent.rs`.

**Behaviour:** on session open the sidecar asks the agent for its commands and sends a `commands`
event (name, description, argument hint); a later push replaces the list. Suggestions show
description and hint. The e2e probe asserts that no API request reaches the gateway before the
first prompt.

**Tests:** `commands_sent_on_open`, `pushed_list_replaces`, `suggestions_show_description_and_hint`,
`suggestions_before_first_prompt`; e2e `no_model_request_before_first_prompt`.
