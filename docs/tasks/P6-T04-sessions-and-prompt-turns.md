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
  env, deps)`, where `env` is `deps.env` or `process.env`, the sidecar's own environment, which
  the core started with the login shell's; spec Section 2). `openAgent` takes the shared process
  slot and reports the pid itself; when it throws `TEXT.tooManyAgents`, `start` rejects with that
  line and nothing starts. It sends `initialize` with `INITIALIZE_PARAMS`
  (`TIMEOUTS_MS.initialize`), refuses a wrong version with `checkVersion`, and resolves with the
  session once `initialize` has answered. A failure before resolving stops the process and
  rejects with the reason.
- **Opening.** Then, in the background: with `p.resumeId` and `loadSession`, `session/load`
  (`load` limit); else with `p.resumeId` and `sessionCapabilities.resume`, `session/resume`; else
  `session/new` (and, when there was a `resumeId`, the notice `TEXT.cannotReopen`); each with
  `{ cwd: p.cwd, mcpServers: [] }` and the session id where it applies. Updates that arrive during
  `session/load` are mapped as below as they arrive. Then `ready`: `agentSessionId` (the new or
  reopened id; a new id outside `SESSION_ID` fails the session with `TEXT.invalidSessionId`),
  `model` (P6-T05 fills it; "" here), `permissionMode` (the current mode id or ""), `cwd`,
  `mcpServers: []`, `slashCommands: []`, `agent` (`decodeAgentInfo` of `agentInfo`, with the
  launch's name and "" for a `null`), and `features`: `images` when `decodeCapabilities` says
  `images`, `agentModes` when the answer had modes, `options` when it had configuration options.
  A failure emits `error` with the reason and `closed`.
- **Prompts.** `prompt(text, extra)` sends `session/prompt` with `[{ type: "text", text }]`,
  then per image `{ type: "image", mimeType, data }` (refused with `promptBlocked`
  `TEXT.noImages` and nothing sent or held when `images` is not a feature); attached files and
  folders are already mentions in `text` (the core writes them) and stay there. It resolves when
  the prompt is sent or held; the turn's events follow, and its answer ends the turn.
- **Held prompts.** A prompt that arrives before `ready`, while P6-T05's sign-in waits, or while a
  turn runs is held, in order; at most `MAX_HELD_PROMPTS` are held, and the next is refused with
  `TEXT.busy`. When `ready` comes, and when a turn ends, the first held prompt is sent. Interrupt
  keeps the held prompts; the session's end drops them.
- **Budgets.** Every event of the session passes one gate before `emit`, which measures its JSON
  (`Buffer.byteLength(JSON.stringify(event))`). A budget period is a prompt turn, the opening (a
  load's replay included), or the time between two turns. An event over `MAX_EVENT_BYTES` is not
  sent: a notice `TEXT.eventTooLarge` is sent instead and the event counted. Once a period's sent
  bytes pass `MAX_PERIOD_EVENT_BYTES`, every later event of the period but `turnEnd`, `error` and
  `closed` is counted, not sent, after one notice `TEXT.overBudget`. Once a period has sent
  `MAX_PERIOD_EVENTS` events other than `textDelta` and `assistantMessage`, later `plan`,
  `configOptions`, `agentModes`, `commands` and `contextUsage` events are held, the latest of each
  kind, and sent when the period ends; other kinds are counted. A turn's counted events add to its
  "(N updates not shown)".
- **The turn mapper.** Per turn: agent chunks and thought chunks go through the shared delta
  buffer as `textDelta`s of one message id (`acp-<turn>-<run>`); a run ends at a tool call, a
  user chunk or the turn's end, and emits an `assistantMessage` with the run's `text` and
  `thinking` blocks; when that message's JSON would pass `MAX_EVENT_BYTES`, the run's text is cut
  with `cutBytes` into several `assistantMessage`s (ids `acp-<turn>-<run>`, `acp-<turn>-<run>-2`,
  …), each under it. Each chunk is cut to `MAX_CHUNK_CHARS` first; text kept per turn stops at
  `MAX_TURN_TEXT_BYTES` (UTF-8) with one notice `TEXT.replyTooLong`. User chunks (a replay)
  collect into one `userMessage` per run.
- **Tool calls.** `tool_call` emits an `assistantMessage` with id `acp-tool-<toolCallId>` and one
  `toolUse` block whose `id` is the tool call id cut to `MAX_TOOL_ID_CHARS`. Its `input` is
  `{ title, kind, file_path?, command?, old_string?, new_string?, content?, edits?, raw_input? }`:
  `title` cleaned and cut to `MAX_TITLE_CHARS`; `kind` the protocol's kind, or `"other"`; at most
  `MAX_TOOL_CONTENT_ITEMS` content items and `MAX_LOCATIONS` locations read, each path cut to
  `MAX_PATH_CHARS`; `raw_input` the raw input as JSON text only when it is at most
  `MAX_RAW_INPUT_CHARS`. The `name`:

  | Kind | `name` | | Kind | `name` |
  | --- | --- | --- | --- | --- |
  | `read` | `Read` | | `execute` | `Run` (and `command` = the title) |
  | `edit` | `Edit` | | `think` | `Think` |
  | `delete` | `Delete` | | `fetch` | `Fetch` |
  | `move` | `Move` | | `switch_mode` | `Mode` |
  | `search` | `Search` | | anything else | `Tool` |

  Diffs are the content items of type `diff` (`path`, `oldText` absent or `null` for a new file,
  `newText`). `file_path` is the first diff's path, else the first location's. Only diffs of
  `file_path`'s path are kept, in order; while a diff's `oldText` or `newText` is over
  `MAX_DIFF_BYTES`, or the kept diffs' texts would pass `MAX_CALL_DIFF_BYTES` together, that diff
  is left out and the title gains `TEXT.diffTooLarge` once. With kept diffs the name comes from
  them, whatever the kind: one with old text is `Edit` with `old_string` and `new_string`; one
  without is `Write` with `content` (its `newText`); two or more are `MultiEdit` with `edits:
  [{ old_string, new_string }, …]` (`old_string` `""` for a diff without old text). Diffs of other
  paths are left out and the title gains `TEXT.otherFiles(n)`, after any `TEXT.diffTooLarge`.
- **Tool updates.** `tool_call_update` for a known call merges the new fields and emits
  `toolUpdate` when the mapped `name` or `input` changed, at most `MAX_TOOL_UPDATES_PER_CALL`
  times a call; later changes are merged silently, and the last state is sent as one more
  `toolUpdate` just before the call's `toolResult` (or at the turn's end). When its status becomes
  `completed` or `failed`, once, `toolResult` with the text of its `content` items of type
  `content` and text blocks, joined by blank lines and cut to `MAX_RESULT_CHARS`, and `isError`
  for `failed`. Updates for unknown calls are dropped and counted. After
  `MAX_TOOL_CALLS_PER_TURN` calls a turn drops later ones with one notice
  `TEXT.tooManyToolCalls`.
- **Other updates.** `plan` → `plan` with at most `MAX_PLAN_ENTRIES` entries cut to
  `MAX_PLAN_ENTRY_CHARS` (`in_progress` → `inProgress`; an entry with an unknown status or
  priority is left out); `plan_removed` → `plan` with none; `available_commands_update` →
  `commands` (at most `MAX_COMMANDS`: `name` cut to `MAX_COMMAND_NAME_CHARS`, `description` to
  `MAX_COMMAND_DESCRIPTION_CHARS`, `argumentHint` from `input.hint` to `MAX_COMMAND_HINT_CHARS`);
  `usage_update` → `contextUsage` with `usedTokens: used` and `windowTokens: size ?? null`, and a
  `cost` with `currency` `USD` kept as the turn's cost; `notice` → `notice` cut to
  `MAX_NOTICE_CHARS`; `current_mode_update` → `modeChanged` (P6-T05 adds `agentModes`); any other
  kind → one `other` per kind per turn, the rest counted.
- **The turn's end.** `session/prompt`'s answer emits `turnEnd` with `durationMs` and `costUsd`
  when known. `end_turn`, `cancelled` and any unknown stop reason: `isError: false`, no `text`.
  `refusal`: `isError: true`, `text` `TEXT.refused`; `max_tokens`: `TEXT.tokenLimit`;
  `max_turn_requests`: `TEXT.turnLimit`. When updates were counted (unknown kinds, unknown tool
  updates, events the budgets held back), `text` gains `TEXT.notShown(n)` (a `turnEnd` without
  text then has only that, trimmed). An error answer emits `turnEnd` with `isError` and the error's
  message.
- **Interrupt.** `interrupt()` sends `session/cancel`; when the prompt has not answered after
  `TIMEOUTS_MS.cancelGrace`, the turn ends with `turnEnd` (not an error) and the notice
  `TEXT.didNotStop`, and the session closes as if the process had ended.
- **The process ending.** Mid-turn or idle: `error` with the reason and `output` the connection's
  `stderrTail(STDERR_TAIL_CHARS)` (left out when empty), then `closed`; a pending prompt's turn
  ends first with `isError`.
- **Closing.** `close(opts)` sends `session/close` when `sessionCapabilities.close` and not
  `opts?.quitting` (`close` limit, errors ignored), then `stop()`; idempotent. With `quitting`,
  `stop()` starts at once, so 16 sessions closed together all end within 3 s.
- **Unsupported calls.** `setMode` rejects with `RpcError(-32601, TEXT.ownModes)`; the methods
  the protocol lacks are absent, so the server answers "method not found".

## Interfaces

`createAcpBackend(deps?)` as P6-T02 states it, with `deps.timeouts` to shorten limits in tests;
the events and types of `protocol.ts`; the limits and `TEXT` of `acp/types.ts`; `cut`,
`cutBytes` and `clean` of `acp/limits.ts`; `decodeAgentInfo` and `decodeCapabilities` of
`acp/decode-common.ts`; `INITIALIZE_PARAMS` and `checkVersion` of P6-T03. The fake agent's
scenarios used: `initialize`, `session`, `history`, `turn`, `stopReason`, `ignoreCancel`,
`flood` (with `when`), `delayMs`, `stderr`, `exitOn`, `log`.

## Tests

Through `createAcpBackend` with the fake agent and a recording `emit`; `acp-sessions.test.ts` for
opening and closing, `acp-turns.test.ts` for turns.

- `start_answers_after_initialize`: `start` resolves after `initialize` and before `session/new`
  answers (`delayMs` on `session/new`); no session event carries a pid.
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
- `tool_calls_become_tool_uses`: each kind of the table maps to its name, an unknown kind to
  `Tool`; `title`, `kind`, `file_path` and `command` are set as above; a later text run gets a new
  message id.
- `diffs_become_edit_write_or_multiedit`: one diff with old text gives `Edit` with
  `old_string`/`new_string`; one with `oldText: null` gives `Write` with `content`; three of one
  path give `MultiEdit` with three `edits`, `old_string` `""` for the new file's; with kind
  `read`, a diff still names it `Edit`.
- `diffs_of_other_paths_are_named_in_the_title`: two diffs of `a.txt` and one each of `b.txt` and
  `c.txt` give `MultiEdit` of `a.txt` and the title ending " (and 2 other files)"; one other
  gives " (and 1 other file)".
- `too_large_diffs_show_their_path`: a diff whose `newText` is `MAX_DIFF_BYTES + 1` bytes of
  2-byte characters is left out, `file_path` stays and the title ends " (diff too large to
  show)"; three diffs of 1.5 MiB each keep two (`MAX_CALL_DIFF_BYTES`) and say so once.
- `tool_updates_and_results`: a title change emits `toolUpdate`; `completed` emits one
  `toolResult`; a second `completed` emits nothing; `failed` sets `isError`.

- `plans_replace_the_last`: two `plan` updates emit two `plan` events with all entries; statuses
  are renamed; `plan_removed` empties it.
- `usage_and_cost`: `usage_update` with `used` 10 and `size` 100 emits `contextUsage` with
  `usedTokens: 10, windowTokens: 100`, without `size` `windowTokens: null`; a USD cost reaches
  `turnEnd`; another currency does not.
- `stop_reasons_end_the_turn`: `end_turn`, `cancelled` and `"other"` end without an error or
  text; `refusal`, `max_tokens` and `max_turn_requests` with `isError` and their `TEXT` lines.
- `unknown_updates_are_counted`: three updates of one unknown kind give one `other` and "(2
  updates not shown)".
- `reply_text_is_capped_per_turn`: `flood` (`when: "prompt"`) of 4-byte characters past
  `MAX_TURN_TEXT_BYTES` keeps at most that many bytes and sends one `TEXT.replyTooLong`.
- `no_event_passes_the_byte_limit`: a run of `MAX_TURN_TEXT_BYTES` of `"` characters (escaped to
  two bytes each) becomes several `assistantMessage`s, each under `MAX_EVENT_BYTES` as JSON, whose
  texts join to the run; a `plan` of 200 entries of 1,000 escaped characters fits; an event the
  test forces over the limit (a stubbed mapper) becomes `TEXT.eventTooLarge`.
- `period_budgets_count_what_they_hold_back`: with `MAX_PERIOD_EVENT_BYTES` reached, later
  updates are not emitted, one `TEXT.overBudget` notice is, and `turnEnd` says "(N updates not
  shown)" with the right N; `flood` of 10,001 `plan` updates emits 10,000 events and then the last
  plan once at the turn's end; a `flood` with `when: "start"` is budgeted as the opening period.
- `tool_updates_are_capped_per_call`: 150 title changes of one call emit 100 `toolUpdate`s, then
  one more with the 150th title just before its `toolResult`.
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
- `quit_skips_session_close_and_stops_within_3_s`: three sessions with `ignoreEof`, the
  capability and `delayMs` of 5,000 on `session/close`, closed with `{ quitting: true }` together:
  no `session/close` in any log, and every process is gone within 3 s.
- `sixteen_sessions_at_most`: the 17th `start` rejects with `TEXT.tooManyAgents` and starts no
  process.
- `prompts_before_ready_are_held_in_order`: with `delayMs` of 500 on `session/new`, two prompts
  sent before `ready` reach the log after `session/new` answered, in order, the second after the
  first turn's answer; the 17th held prompt is refused with `TEXT.busy`.
- `the_ending_error_carries_the_agent_output`: `stderr` of 5,000 bytes and `exitOn:
  "session/prompt"` give `error` whose `output` is the last 2,000 characters; without standard
  error `output` is absent.
- `field_caps_hold_at_n_and_n_plus_one`: one case per limit, N kept whole and N + 1 cut (or the
  extra entry dropped): `MAX_CHUNK_CHARS`, `MAX_TOOL_ID_CHARS`, `MAX_TITLE_CHARS`,
  `MAX_TOOL_CONTENT_ITEMS`, `MAX_LOCATIONS`, `MAX_PATH_CHARS`, `MAX_RAW_INPUT_CHARS` (N + 1 leaves
  `raw_input` out), `MAX_RESULT_CHARS`, `MAX_PLAN_ENTRIES`, `MAX_PLAN_ENTRY_CHARS`,
  `MAX_COMMANDS`, `MAX_COMMAND_NAME_CHARS`, `MAX_COMMAND_DESCRIPTION_CHARS`,
  `MAX_COMMAND_HINT_CHARS`, `MAX_NOTICE_CHARS`, and `MAX_INFO_CHARS` for `ready.agent`.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commit `feat(P6-T04): …`; review; set this task `done`.
