---
id: P6-T04
title: "Sessions and prompt turns"
plan: plan-6-other-providers
status: todo
depends_on: [P6-T03]
test_commit: null
feat_commit: null
---

# P6-T04: Sessions and prompt turns

Lane A, after P6-T03. Plan: `docs/plans/plan-6-other-providers.md`; spec Section 4 and the Limits
table. `createAcpBackend` turns one agent process into an `AgentSession`: opening the session,
sending prompts, mapping every update onto the chat's events, interrupting and closing.
Permissions, modes, options and sign-in follow in P6-T05; until then every agent request gets
"method not found".

## Files

- Modify: `sidecar/src/acp/backend.ts` (the stub)
- Create: `sidecar/src/acp/{decode,map}.ts` (the capped decoders and the turn mapper, lane A's own)
- Tests: new `sidecar/tests/acp-sessions.test.ts`, `sidecar/tests/acp-turns.test.ts`
- Changelog: none

## Behaviour

- **Start.** `start(p, emit)` with `p.agent` opens the connection (`openAgent(p.agent, p.cwd,
  env)`, where `env` is `deps.env` or `process.env`, as the core already prepared it), emits
  `{ kind: "agentProcess", pid }` when the pid is known, sends `initialize` with
  `INITIALIZE_PARAMS` (`TIMEOUTS_MS.initialize`), refuses a wrong version with `checkVersion`, and
  resolves with the session once `initialize` has answered. A 17th open session rejects with
  "Sixteen agent sessions are running; close one first" before anything starts. A failure before
  resolving stops the process and rejects with the reason.
- **Opening.** Then, in the background: with `p.resumeId` and `loadSession`, `session/load`
  (`load` limit); else with `p.resumeId` and `sessionCapabilities.resume`, `session/resume`; else
  `session/new` (and, when there was a `resumeId`, the notice "This agent cannot reopen sessions;
  this is a new one"); each with `{ cwd: p.cwd, mcpServers: [] }` and the session id where it
  applies. Updates that arrive during `session/load` are mapped as below as they arrive. Then
  `ready`: `agentSessionId` (the new or reopened id; a new id outside `SESSION_ID` fails the
  session with "The agent gave an invalid session id"), `model` (P6-T05 fills it; "" here),
  `permissionMode` (the current mode id or ""), `cwd`, `mcpServers: []`, `slashCommands: []`,
  `agent` (`agentInfo`'s `name` and `version` cut to `MAX_INFO_CHARS`, or the launch's name and
  ""), and `features`: `images` when `promptCapabilities.image`, `agentModes` when the answer had
  modes, `options` when it had configuration options. A failure emits `error` with the reason and
  `closed`.
- **Prompts.** `prompt(text, extra)` sends `session/prompt` with `[{ type: "text", text }]`,
  then per image `{ type: "image", mimeType, data }` (refused with `promptBlocked` "This agent does
  not take images" and nothing sent when `images` is not a feature); attached files and folders
  are already mentions in `text` (the core writes them) and stay there. It resolves when the
  prompt is sent; the turn's events follow, and its answer ends the turn.
  A prompt while a turn runs, or before `ready`, is refused with "The agent is busy"; the core's
  queue holds it.
- **The turn mapper.** Per turn: agent chunks and thought chunks go through the shared delta
  buffer as `textDelta`s of one message id (`acp-<turn>-<run>`); a run ends at a tool call, a
  user chunk or the turn's end, and emits an `assistantMessage` with the run's `text` and
  `thinking` blocks. Text kept per turn stops at `MAX_TURN_TEXT_CHARS` with one `notice` "The reply
  is too long to show in full"; each chunk is cut to `MAX_CHUNK_CHARS` first. User chunks (a
  replay) collect into one `userMessage` per run.
- **Tool calls.** `tool_call` emits an `assistantMessage` with id `acp-tool-<toolCallId>` and one
  `toolUse` block: `id` the tool call id (cut to 128 characters), `name` by the spec's kind table,
  `input` `{ title, kind, file_path?, command?, old_string?, new_string?, content?, edits?,
  raw_input? }` with the title cut to `MAX_TITLE_CHARS`, at most `MAX_TOOL_CONTENT_ITEMS` content
  items and `MAX_LOCATIONS` locations read, diffs as the spec says (a diff whose old or new text
  passes `MAX_DIFF_CHARS` is left out and `" (diff too large to show)"` is added to the title),
  and the raw input as JSON only when it is at most `MAX_RAW_INPUT_CHARS`. `tool_call_update` for a
  known call merges the new fields and emits `toolUpdate` when the mapped `name` or `input`
  changed; when its status becomes `completed` or `failed`, once, `toolResult` with the text of its
  `content` items of type `content` and text blocks, joined by blank lines and cut to
  `MAX_RESULT_CHARS`, and `isError` for `failed`. Updates for unknown calls are dropped and
  counted. After `MAX_TOOL_CALLS_PER_TURN` calls a turn drops later ones with one notice.
- **Other updates.** `plan` → `plan` with at most `MAX_PLAN_ENTRIES` entries cut to
  `MAX_PLAN_ENTRY_CHARS` (`in_progress` → `inProgress`; an entry with an unknown status or
  priority is left out); `plan_removed` → `plan` with none; `available_commands_update` →
  `commands` (`name`, `description`, `argumentHint` from `input.hint`, capped); `usage_update` →
  `contextUsage` with `used` and `size`, and a `cost` with `currency` `USD` kept as the turn's
  cost; `notice` → `notice` cut to `MAX_NOTICE_CHARS`; `current_mode_update` → `modeChanged`
  (P6-T05 adds `agentModes`); any other kind → one `other` per kind per turn, the rest counted.
- **The turn's end.** `session/prompt`'s answer emits `turnEnd` with `durationMs`, `costUsd` when
  known, `isError` and `text` for `refusal`, `max_tokens` and `max_turn_requests` (the spec's
  lines), and, when unknown kinds or unknown tool updates were dropped, the text gains "(N updates
  not shown)". An error answer emits `turnEnd` with `isError` and the error's message.
- **Interrupt.** `interrupt()` sends `session/cancel`; when the prompt has not answered after
  `TIMEOUTS_MS.cancelGrace`, the turn ends with `turnEnd` (not an error) and the notice "The agent
  did not stop; it was ended", and the session closes as if the process had ended.
- **The process ending.** Mid-turn or idle: `error` with the reason, then `closed`; a pending
  prompt's turn ends first with `isError`.
- **Closing.** `close()` sends `session/close` when `sessionCapabilities.close` (`close` limit,
  errors ignored), then `stop()`; idempotent.
- **Unsupported calls.** `setMode` rejects with `RpcError(-32601, "This agent uses its own
  modes")`; the methods the protocol lacks are absent, so the server answers "method not found".

## Interfaces

`createAcpBackend(deps?)` as P6-T02 states it; the events and types of `protocol.ts` and the
limits of `acp/types.ts`. The fake agent's scenarios used: `initialize`, `session`, `history`,
`turn`, `stopReason`, `ignoreCancel`, `flood`, `exitOn`, `log`.

## Tests

Through `createAcpBackend` with the fake agent and a recording `emit`; `acp-sessions.test.ts` for
opening and closing, `acp-turns.test.ts` for turns.

- `start_answers_after_initialize`: `start` resolves after `initialize` and before `session/new`
  answers (`delayMs` on `session/new`); an `agentProcess` event carries the pid.
- `new_session_sends_folder_and_no_servers`: the fake agent's log shows `session/new` with the
  session's `cwd` and `mcpServers: []`.
- `ready_carries_agent_and_features`: `agentSessionId`, `agent` from `agentInfo`, and `features`
  `images`, `agentModes` and `options` each present exactly when the answers offered them.
- `resume_uses_load_then_resume_then_new`: with `loadSession` → `session/load`; with only
  `resume` → `session/resume`; with neither → `session/new` and the notice.
- `load_replays_history_as_events`: `history` of user and agent chunks becomes `userMessage`,
  `textDelta` and `assistantMessage` events in order, before `ready`.
- `text_and_thoughts_stream_and_end_in_a_message`: chunks become `textDelta`s of one id and one
  `assistantMessage` with `text` and `thinking` blocks at the turn's end.
- `tool_calls_become_tool_uses`: each kind maps to its name; `title`, `file_path` and `command`
  are set as the spec says; a later text run gets a new message id.
- `diffs_become_edit_write_or_multiedit`: one diff with old text, one without, and three diffs.
- `too_large_diffs_show_their_path`: a diff of `MAX_DIFF_CHARS + 1` characters is left out and the
  title says so.
- `tool_updates_and_results`: a title change emits `toolUpdate`; `completed` emits one
  `toolResult`; a second `completed` emits nothing; `failed` sets `isError`.
- `tool_results_are_capped`: a result of `MAX_RESULT_CHARS + 10` characters is cut.
- `plans_replace_the_last`: two `plan` updates emit two `plan` events with all entries; statuses
  are renamed; `plan_removed` empties it; 201 entries keep 200.
- `commands_are_capped`: 501 commands keep 500 with cut names.
- `usage_and_cost`: `usage_update` emits `contextUsage`; a USD cost reaches `turnEnd`; another
  currency does not.
- `stop_reasons_end_the_turn`: each stop reason's `isError` and text.
- `unknown_updates_are_counted`: three updates of one unknown kind give one `other` and "(2
  updates not shown)".
- `reply_text_is_capped_per_turn`: `flood` past `MAX_TURN_TEXT_CHARS` keeps that much and one
  notice.
- `tool_calls_are_capped_per_turn`: `MAX_TOOL_CALLS_PER_TURN + 1` calls give that many tool uses
  and one notice.
- `images_need_the_capability`: without `image`, a prompt with an image emits `promptBlocked` and
  the log shows no `session/prompt`; with it, an `image` block is sent.
- `mentions_stay_in_the_text`: the prompt's text, mentions included, is one `text` block.
- `interrupt_sends_cancel_and_ends_the_turn`: `session/cancel` is logged and the `cancelled`
  answer ends the turn without an error.
- `a_stuck_cancel_ends_the_turn_and_the_agent`: with `ignoreCancel`, after `cancelGrace` the turn
  ends with the notice and the process is stopped (fake timers for the grace, a real process).
- `a_crash_mid_turn_closes_the_session`: `exitOn: "session/prompt"` gives `turnEnd` with
  `isError`, `error` and `closed`.
- `close_uses_session_close_when_offered`: the log shows `session/close`, then the process ends;
  without the capability only the process ends.
- `sixteen_sessions_at_most`: the 17th `start` rejects with the line and starts no process.
- `notices_are_capped`: a notice of `MAX_NOTICE_CHARS + 1` characters is cut.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commit `feat(P6-T04): …`; review; set this task `done`.
