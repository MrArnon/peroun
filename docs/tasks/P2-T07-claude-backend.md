---
id: P2-T07
title: "Claude backend"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: [P2-T06]
test_commit: de86d26
feat_commit: null
---

# P2-T07: Claude backend

**Files:** `sidecar/src/claude/{backend.ts,map.ts,requests.ts}`; Tests:
`sidecar/tests/claude-map.test.ts`, `sidecar/tests/claude-backend.test.ts`.

**Interfaces (Produces):** `createClaudeBackend(queryFn = query): AgentBackend`;
`mapMessage(m: SDKMessage): AgentEvent[]`.

**Behaviour:**

- `query()` runs in streaming-input mode with `pathToClaudeCodeExecutable: claudePath`,
  `settingSources: ["user","project","local"]`, `cwd`, `includePartialMessages: true`,
  `resume` when given, `permissionMode` only when given, `settings` only when given, and `env` =
  the sidecar's environment without `CLAUDECODE`/`CLAUDE_CODE_*` (keeping `CLAUDE_CONFIG_DIR`),
  merged with `StartParams.env`.
- Mapping: `system/init` → `ready`; `stream_event` text deltas → `textDelta` (messageId = the
  stream's message id); `assistant` → `assistantMessage` (text, thinking, tool_use blocks in
  order); `user` tool_result blocks → one `toolResult` each (text joined, `is_error`); `result`
  with `num_turns: 0` and `result` starting `"UserPromptSubmit operation blocked by hook:"` →
  `promptBlocked` (reason = the rest, trimmed) and then `turnEnd`; other `result` → `turnEnd`;
  `system/informational` and hook messages with text → `notice`; permission-mode changes →
  `modeChanged`; anything else → `other` with its `type`/`subtype`.
- `canUseTool`: `AskUserQuestion` → `questionRequest`, answered as `{ behavior: "allow",
  updatedInput: { ...input, answers } }`; `ExitPlanMode` → `planRequest` (plan = `input.plan`),
  approve → allow, reject → deny with the feedback as message; any other tool →
  `permissionRequest` (`canAllowAlways` = suggestions present), `allowAlways` → allow with
  `updatedPermissions: suggestions`, `deny` → deny with message (default "Denied by the user").
  Request ids are unique per session. If the SDK aborts the request (`signal`), or the session is
  interrupted or closed while a request is pending, the request resolves as deny/cancel and the
  backend emits `requestCancelled`.
- `prompt` pushes a user message stamped `origin: { kind: "human" }`; `interrupt` calls
  `query.interrupt()`; `setMode` calls `query.setPermissionMode()` then emits `modeChanged`;
  `close` calls `query.close()` and emits `closed` with reason `"closed by user"`. An exception
  from the SDK iterator emits `error` then `closed` with the error message.

**Tests (fake `queryFn` yielding scripted SDK messages and recording options):**
`options_use_installed_claude_and_all_setting_sources`, `permission_mode_only_when_given`,
`env_strips_nested_session_vars`, `init_maps_to_ready`, `text_deltas_and_assistant_blocks`,
`tool_results_map_per_block`, `blocked_prompt_maps_to_prompt_blocked`, `unknown_message_maps_to_other`,
`permission_allow_once_and_always_and_deny`, `question_answers_are_passed_back`,
`plan_approve_and_reject_with_feedback`, `pending_request_cancelled_on_interrupt`,
`pending_request_cancelled_on_abort_signal`, `sdk_error_emits_error_then_closed`.
