---
id: P9-T03
title: "The agent's options before the first turn"
plan: plan-9-release-1-0
status: todo
depends_on: [P9-T02]
test_commit: null
feat_commit: null
---

# P9-T03: The agent's options before the first turn

Lane A, first. Spec: Goal 1, Research R1, Design 1, Decisions 9 to 12. Fixes the owner's bug: in a
new session, before anything has happened, the mode cannot be changed and no model or effort shows.

## Cause

The agent answers Peroun's first requests only after its session-start hooks finish (R1: 0.4 s
without hooks, 6.5 s with a 6 s hook). Until then the model list is empty, so the model and effort
pills are not rendered (`Composer.tsx:513`, `:538`); the applied settings, where the effort comes
from, are dropped if they come after 3 s (`backend.ts:463`); a mode change waits inside the agent
library and the pill does not move until the agent reports (`Composer.tsx:502`, the host's 30 s
limit).

## Files

- Modify: `sidecar/src/claude/{backend,settings}.ts`, `app/ui/src/chat/{Composer,ChatView}.tsx`,
  `app/ui/src/chat/{reducer,modelCache,values}.ts`
- Create tests: `sidecar/tests/pending-options.test.ts`, `sidecar/tests/late-settings.test.ts`,
  `app/ui/tests/p9-start/**`; delete `app/ui/tests/interfaces-9/lane-a.test.ts`
- Changelog: `changelog.d/options-before-first-turn.fixed.md`

## Behaviour

### Sidecar

- The backend's session is **waiting** from its start until the agent has answered: the first of
  `supportedModels` resolving or an init frame arriving.
- While waiting, `setMode(mode)`, `setModel(model)` and `setEffort(level)` check their value as
  today (`bypassPermissions` and unknown values refused with today's errors, before anything is
  kept), keep it as the pending value of its kind (replacing an earlier one), emit
  `{ kind: "optionsQueued", mode?, model?, effort? }` with every pending value, and answer
  `{ queued: true }` without calling the agent.
- When the agent answers, the pending values are sent in the order P9-S1 E1 rules (the design:
  model, effort, mode), each as today's call does with its usual events (`models` through
  `updateModels(true)`, `modeChanged`). A call that fails emits
  `{ kind: "notice", text: "Could not set the <model | effort | mode>: <reason>" }` and the rest go
  on. Nothing that was not asked is sent.
- After the answer every call goes straight through and answers `{ queued: false }`.
- The applied settings (`getSettings`) are still asked at the start; the display waits at most
  `SETTINGS_READ_TIMEOUT_MS` as today, but an answer that arrives later, up to `SETTINGS_LATE_MS`
  (120,000 ms) after the ask, is applied under today's ranking (an answer is older than any pick
  made after its ask). An answer past that limit is dropped.
- A closed session drops its pending values.

### UI

- The reducer handles `optionsQueued`: the pending values show at once in the state's `mode`,
  `model` and `effort`, and `pendingOptions` keeps which are pending until the agent's own `models`
  or `modeChanged` event for that kind.
- `ChatView` passes `lastModels(key)` as the model list while the session has none from the agent,
  marking it `modelsKnown: "last"`; the agent's list replaces it and is remembered
  (`rememberModels`). `modelCache.ts` keeps at most `MODEL_CACHE_KEYS_MAX` keys (least recently
  written dropped first) of at most `MODEL_CACHE_ROWS_MAX` rows, `MODEL_CACHE_BYTES_MAX` bytes in
  all (a list that would pass it is not kept), in the webview's storage under
  `peroun.models.last`; only each row's value, display name, description and effort levels; a read
  that fails or does not parse answers `null`.
- The mode pill shows "Default" when no mode is known yet (value `default`), and can be picked.
- A pill whose value is pending has the tooltip "Applies when the agent is ready" and the hidden
  status line says "Mode: Plan, applies when the agent is ready". A model list marked "last" has
  the model pill's tooltip "Model (last known list)"; with no list at all the pill reads "Model"
  and its menu holds one disabled line "The agent has not listed its models yet".
- The composer's status line says "Starting the agent…" once the session has been open
  `AGENT_START_NOTE_MS` (1,000 ms) without the agent's answer (no `models` and no `ready` event),
  and clears when either arrives. A send meanwhile works as today.

## Interfaces

```ts
// sidecar: the default agent's backend session (as P9-T02 types it)
setMode(mode: PermissionMode): Promise<{ queued: boolean }>;
setModel(model: string): Promise<{ queued: boolean }>;
setEffort(level: string): Promise<{ queued: boolean }>;
// sidecar/src/claude/limits.ts
export const SETTINGS_LATE_MS = 120_000;
// app/ui/src/releaseLimits.ts
export const AGENT_START_NOTE_MS = 1_000;
export const MODEL_CACHE_KEYS_MAX = 16;
export const MODEL_CACHE_ROWS_MAX = 64;
export const MODEL_CACHE_BYTES_MAX = 32_768;
// app/ui/src/chat/modelCache.ts
export function rememberModels(key: string, rows: ModelOption[]): void;
export function lastModels(key: string): ModelOption[] | null;
// event
{ kind: "optionsQueued"; mode?: string; model?: string; effort?: string }
```

The sidecar's tests use the existing fake `queryFn` of `sidecar/tests/` with a `supportedModels`
that resolves when the test says, and an injected clock for the late answer.

## Tests

- `options_asked_before_the_answer_apply_after_it`: with `supportedModels` held, `setMode("plan")`,
  `setModel("m2")` and `setEffort("low")` answer `{ queued: true }` and call nothing; after it
  resolves the fake sees `setModel`, `applyFlagSettings`, `setPermissionMode` in the ruled order and
  the events follow.
- `the_last_pick_wins`: two mode picks while waiting send only the second.
- `bypass_is_refused_before_queueing`: `setMode("bypassPermissions")` while waiting is refused and
  keeps nothing; an unknown effort likewise.
- `nothing_is_sent_unasked`: with no pick while waiting, the answer sends no mode, model or level.
- `a_failed_pending_option_is_a_notice`: a pending model the fake refuses gives the notice and the
  pending mode is still sent.
- `after_the_answer_calls_go_straight_through`: after the answer a pick calls the agent at once and
  answers `{ queued: false }`.
- `a_late_settings_answer_counts`: `getSettings` answering at 5 s (injected clock) sets the effort;
  a pick made after the ask still wins over it.
- `an_answer_past_the_late_limit_is_dropped`: at `SETTINGS_LATE_MS` it counts, at
  `SETTINGS_LATE_MS + 1` it does not.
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

- [ ] Test author: the tests above; commit `test(P9-T03)`.
- [ ] Implementer: sidecar, then UI, until green; `cargo xtask check`; `feat(P9-T03)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
