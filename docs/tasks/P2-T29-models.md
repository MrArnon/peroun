---
id: P2-T29
title: "Models"
plan: plan-2c-usability
status: in-progress
depends_on: [P2-T24]
test_commit: 1787b93
feat_commit: null
---

# P2-T29: Models

**Files:** `sidecar/src/claude/backend.ts`, `sidecar/src/protocol.ts`, `app/ui/src/agent-types.ts`,
`app/ui/src/chat/Composer.tsx` (model and effort pickers), `app/ui/src/profiles/ProfileForm.tsx`,
`app/src-tauri/src/profiles.rs`; Tests: `app/ui/tests/models/*.test.tsx`,
`sidecar/tests/models.test.ts`, `app/src-tauri/tests/profiles_models.rs`.

**Behaviour:** at session start the sidecar sends the agent's models (value, display name,
description, effort levels) and the current model as a `models` event; the composer picker lists
them, marks the current one and changes it with the agent's set-model call; an effort picker shows
only for models with effort levels. Profiles have one `defaultModel` (or none = provider's
default); the Opus/Sonnet/Haiku mapping moves to a collapsed Advanced group, shown for gateway
connections. Saved 0.3.0 profiles keep their tier values.

**Tests:** `models_event_lists_agent_models`, `picker_marks_current_and_sets_model`,
`effort_picker_only_when_supported`, `profile_default_model_round_trip`,
`advanced_tiers_only_for_gateway`, `old_profiles_keep_tiers`.
