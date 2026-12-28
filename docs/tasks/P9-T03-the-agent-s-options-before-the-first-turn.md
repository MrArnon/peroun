---
id: P9-T03
title: "The agent's options before the first turn"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T02]
test_commit: aea6caf2d6aef5ff90e79a94417e995fadd01734
feat_commit: 8d23f96cd3b6e3926d18b7d1672660d8aea3294f
---

# P9-T03: The agent's options before the first turn

Lane A, first. Spec: Goal 1, Research R1, Design 1, Decisions 9 to 12, 37 and 49. Fixes the owner's
bug: in a new session, before anything has happened, the mode cannot be changed and no model or
effort shows.

## Cause

The agent answers Peroun's first requests only after its session-start hooks finish (R1: 0.4 s
without hooks, 6.5 s with a 6 s hook). Until then the model list is empty, so the model and effort
pills are not rendered (`Composer.tsx:513`, `:538`); the applied settings, where the effort comes
from, are dropped if they come after 3 s (`backend.ts:463`); a mode change waits inside the agent
library and the pill does not move until the agent reports (`Composer.tsx:502`, the host's 30 s
limit). A message sent meanwhile goes into the agent's input at once (`backend.ts:513`), so any
change held for later must hold that message too.

## Files

- Modify: `sidecar/src/claude/{backend,settings}.ts`, `app/ui/src/chat/{Composer,ChatView}.tsx`,
  `app/ui/src/chat/{reducer,modelCache,values}.ts`
- Create tests: `sidecar/tests/pending-options.test.ts`, `sidecar/tests/late-settings.test.ts`,
  `app/ui/tests/p9-start/**`; delete `app/ui/tests/interfaces-9/lane-a.test.ts`
- Changelog: `changelog.d/options-before-first-turn.fixed.md`

## Behaviour

### Sidecar

- The backend's session is **waiting** from its start until the agent has answered: the first of
  `supportedModels` resolving or an init frame arriving. Waiting ends at once if `supportedModels`
  rejects or the library does not offer it; pending options are then sent through the library, which
  holds them until the agent can take them.
- While waiting, `setMode(mode)`, `setModel(model)` and `setEffort(level)` check their value as
  today (`bypassPermissions` and unknown values refused with today's errors, before anything is
  kept), keep it as the pending value of its kind (replacing an earlier one), emit
  `{ kind: "optionsQueued", mode?, model?, effort? }` with every pending value, and answer
  `{ queued: true }` without calling the agent.
- When waiting ends, the pending values are sent in the order model, effort, mode (P9-S1 E1: the
  agent took all three on the first turn in every order tried, so the order only keeps an effort
  checked against the model it applies to), one after the other, each as today's call does with
  its usual events (`models`
  through `updateModels(true)`, `modeChanged`). A call that fails emits
  `{ kind: "notice", text: "Could not set the <model | effort | mode>: <reason>" }` and the rest go
  on. A call that has not settled `PENDING_APPLY_MAX_MS` (30,000 ms) after it was sent counts as
  failed with the reason "the agent did not answer"; an answer that comes later is ignored. Nothing
  that was not asked is sent.
- **A prompt sent while any option is pending** answers as today, but its user message is pushed
  into the agent's input only after every pending option has been sent and has answered or failed.
  Messages keep their order. With nothing pending, a prompt is pushed at once, as today. (P9-S1
  E1 saw the agent apply a mode asked 50 ms after a prompt, both sent during the start hooks, to
  that prompt's turn; the library promises no such order, so the hold stays.)
- **A held message never goes out in a mode the owner did not pick.** When the pending mode fails
  or times out, no held message is pushed: the sidecar emits
  `{ kind: "promptsReturned", prompts: [{ uuid?, text }] }` with every held message in order and
  the notice "Could not set the mode: <reason>; your message was not sent" (in place of the plain
  mode notice). A failed or timed-out model or effort still releases the held messages, with its
  own notice. A message sent after waiting ends goes as today.
- After waiting ends every call goes straight through and answers `{ queued: false }`.
- The applied settings (`getSettings`) are still asked at the start; the display waits at most
  `SETTINGS_READ_TIMEOUT_MS` as today, but an answer that arrives later, up to `SETTINGS_LATE_MS`
  (120,000 ms) after the ask, is applied under today's ranking (an answer is older than any pick
  made after its ask). An answer past that limit is dropped. (P9-S1 E1: the agent answered it when
  the start hooks ended, 40.1 s after the ask for a 40 s hook; `getSettings` reports the applied
  model and effort as they were before any pick.)
- Once a mode is pending, `settingsMode` is not emitted.
- Stop (`interrupt`) while messages are held drops them and emits `promptsReturned` for them; the
  pending options still go. A closed session drops its pending values and any held message, as a
  closed session drops input today.

### UI

- The reducer handles `promptsReturned`: the user messages with those `uuid`s leave the
  transcript, and `ChatView` hands the texts to the composer, which puts them back in the message
  box in order, one blank line apart, before any text typed since (their images are not kept). The
  notice shows as other notices do.
- The reducer handles `optionsQueued`: the pending values show at once in the state's `mode`,
  `model` and `effort`, and `pendingOptions` keeps which are pending until the agent's own `models`
  or `modeChanged` event for that kind. A `settingsMode` that arrives while a mode is pending is
  ignored.
- `ChatView` passes `lastModels(key)` as the model list while the session has none from the agent,
  marking it `modelsKnown: "last"`; the agent's list replaces it and is remembered
  (`rememberModels`). `modelCache.ts` keeps at most `MODEL_CACHE_KEYS_MAX` keys (least recently
  written dropped first) of at most `MODEL_CACHE_ROWS_MAX` rows, `MODEL_CACHE_BYTES_MAX` bytes in
  all (a list that would pass it is not kept), in the webview's storage under `peroun.models.last`;
  only each row's value, display name, description and effort levels; a read that fails or does not
  parse answers `null`.
- The mode pill shows "Default" when no mode is known yet (value `default`), and can be picked.
- A pill whose value is pending has the tooltip "Applies when the agent is ready" and the hidden
  status line says "Mode: Plan, applies when the agent is ready". A model list marked "last" has
  the model pill's tooltip "Model (last known list)"; with no list at all the pill reads "Model"
  and its menu holds one disabled line "The agent has not listed its models yet".
- The composer's status line says "Starting the agent…" once the session has been open
  `AGENT_START_NOTE_MS` (1,000 ms) without the agent's answer (no `models` and no `ready` event),
  and clears when either arrives.

## Interfaces

```ts
// sidecar: the default agent's backend session (as P9-T02 types it)
setMode(mode: PermissionMode): Promise<{ queued: boolean }>;
setModel(model: string): Promise<{ queued: boolean }>;
setEffort(level: string): Promise<{ queued: boolean }>;
prompt(text: string, extra?: PromptExtra): Promise<void>;   // unchanged signature
// sidecar/src/claude/limits.ts
export const SETTINGS_LATE_MS = 120_000;
export const PENDING_APPLY_MAX_MS = 30_000;
// app/ui/src/releaseLimits.ts
export const AGENT_START_NOTE_MS = 1_000;
export const MODEL_CACHE_KEYS_MAX = 16;
export const MODEL_CACHE_ROWS_MAX = 64;
export const MODEL_CACHE_BYTES_MAX = 32_768;
// app/ui/src/chat/modelCache.ts
export function rememberModels(key: string, rows: ModelOption[]): void;
export function lastModels(key: string): ModelOption[] | null;
// events
{ kind: "optionsQueued"; mode?: string; model?: string; effort?: string }
{ kind: "promptsReturned"; prompts: { uuid?: string; text: string }[] }
```

The sidecar's tests use the existing fake `queryFn` of `sidecar/tests/` with a `supportedModels`
that resolves (or rejects) when the test says, control calls that answer, reject or never settle
as the test says, a log of every control call and of every user message the fake reads from the
input stream, and an injected clock for the late answer and the apply limit.

## Tests

The fake query's timings follow `fixtures/release-1-0/start-timings.json` (P9-S1 E1): every answer
held until the hook's end, no init frame before the first prompt, the init frame's mode the one
asked.

- `options_asked_before_the_answer_apply_after_it`: with `supportedModels` held, `setMode("plan")`,
  `setModel("m2")` and `setEffort("low")` answer `{ queued: true }` and call nothing; after it
  resolves the fake sees `setModel`, `applyFlagSettings`, `setPermissionMode` in the ruled order and
  the events follow.
- `the_last_pick_wins`: two mode picks while waiting send only the second.
- `bypass_is_refused_before_queueing`: `setMode("bypassPermissions")` while waiting is refused and
  keeps nothing; an unknown effort likewise.
- `nothing_is_sent_unasked`: with no pick while waiting, the answer sends no mode, model or level.
- `a_prompt_while_waiting_follows_the_pending_options`: `setMode("plan")` then a prompt while
  waiting; after `supportedModels` resolves, the fake's log shows `setPermissionMode("plan")`
  answered before it reads the user message; two prompts keep their order.
- `a_prompt_without_pending_options_goes_at_once`: with nothing pending, the fake reads the message
  before `supportedModels` resolves.
- `waiting_ends_when_supported_models_fails`: a rejected `supportedModels` (and a fake without it)
  sends the pending options at once, then the held message.
- `a_failed_pending_option_is_a_notice`: a pending model the fake refuses gives the notice, and the
  pending mode and the held message still go.
- `a_failed_pending_mode_holds_back_the_message`: `setMode("plan")` and two prompts while waiting,
  the fake refusing `setPermissionMode`: the fake reads no user message, the sidecar emits
  `promptsReturned` with both in order and the "your message was not sent" notice; in the UI the
  two messages leave the transcript and their texts are back in the message box, before a draft
  typed since.
- `a_pending_option_that_never_answers_times_out`: a pending mode whose call never settles counts
  as failed at `PENDING_APPLY_MAX_MS`, not at `PENDING_APPLY_MAX_MS - 1` (injected clock), and the
  held message comes back as above; a pending model that never settles times out too, and the held
  message then goes.
- `stop_returns_held_messages`: Stop while a message is held drops it and emits `promptsReturned`;
  closing the session drops it with no event.
- `after_the_answer_calls_go_straight_through`: after the answer a pick calls the agent at once and
  answers `{ queued: false }`.
- `a_late_settings_answer_counts`: `getSettings` answering at 5 s (injected clock) sets the effort;
  a pick made after the ask still wins over it.
- `an_answer_past_the_late_limit_is_dropped`: at `SETTINGS_LATE_MS` it counts, at
  `SETTINGS_LATE_MS + 1` it does not.
- `a_pending_mode_wins_over_the_settings_mode`: a settings read that finishes after a mode pick
  emits no `settingsMode`; the reducer ignores one while a mode is pending.
- `pills_show_before_the_agent_answers` (UI): a new session with no events shows the mode pill
  "Default" and, with a kept list, the model and effort pills; picking a mode calls `agentSetMode`.
- `last_known_models_are_kept_per_agent_and_profile`: two profiles keep their own lists; the
  agent's list replaces the shown one.
- `model_cache_caps`: the 17th key drops the least recently written; a list of 65 rows keeps 64; a
  list past 32,768 B is not kept; broken storage answers `null`.
- `a_pick_before_the_answer_says_it_waits`: after `optionsQueued` the pill shows the value with the
  tooltip, and the status line says it; the agent's event clears it.
- `starting_note_after_one_second`: with fake timers the line shows at 1,000 ms, not at 999 ms, and
  goes with the first `models` event.

## Steps

- [x] Test author: the tests above; commit `test(P9-T03)`.
- [x] Implementer: sidecar, then UI, until green; `cargo xtask check`; `feat(P9-T03)`.
- [x] Reviewer: spec compliance, the test diff empty, the gate.
