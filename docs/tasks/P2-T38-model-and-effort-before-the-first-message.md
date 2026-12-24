---
id: P2-T38
title: "Model and effort before the first message"
plan: plan-2d-feedback
status: done
depends_on: [P2-T40]
test_commit: d6dba27d8441b49fe8aec57430690ce4630387d1
feat_commit: 79245a4c7cc4ce5308c293d70ff96bd5bae99f04
---

# P2-T38: Model and effort before the first message

Lane A, second task (after P2-T40, which owns the same files). Spec:
`docs/specs/2026-12-24-feedback-pass.md` (Values at session open). Plan:
`docs/plans/plan-2d-feedback.md`.

## Files

- Create: `sidecar/src/claude/settings.ts`
- Modify: `sidecar/src/claude/backend.ts`, `sidecar/src/protocol.ts`, `app/ui/src/agent-types.ts`,
  `app/ui/src/chat/reducer.ts`, `app/ui/src/chat/Composer.tsx` (only if the pills need it)
- Tests: `sidecar/tests/agent-settings.test.ts`, `sidecar/tests/defaults-at-open.test.ts`,
  `app/ui/tests/pills/at-open.test.tsx`; one ignored probe in `app/src-tauri/tests/e2e_agent.rs`
- Changelog: `changelog.d/values-at-open.added.md`

## Behaviour

- The agent's init frame, which carries the model, mode and effort, comes only with the first turn.
  Until then the sidecar reports its best local knowledge; the agent's report replaces it.
- A requested mode shows on the pill at once. With "Use my agent settings" (no mode requested) the
  sidecar reports the mode the agent's settings files give, Manual when they set none.
- The model and effort pills show at open with the values below, and all three pills can be
  changed before the first message.
- The reads behind this are local (no model call, no network) and never delay the session.

## Interfaces

Produces, `sidecar/src/claude/settings.ts`:

```ts
export type SettingsSnapshot = { model: string | null; effort: string | null; mode: string | null };
export const UNKNOWN_SETTINGS: SettingsSnapshot; // all three null
export const SETTINGS_READ_TIMEOUT_MS = 3000;
export type ReadSettings = (cwd: string) => Promise<SettingsSnapshot>;
export type ResolveFn = (opts: {
  cwd: string;
  settingSources: string[];
  readRegistryPolicy?: () => { hklm: null; hkcu: null };
}) => Promise<unknown>;
export type FilterFn = (resolved: unknown) => unknown;
export function readAgentSettings(
  cwd: string,
  deps?: { resolve?: ResolveFn; filter?: FilterFn; platform?: string; timeoutMs?: number },
): Promise<SettingsSnapshot>;
export function clampEffort(level: string | null, levels: string[]): string | null;
```

The defaults of `resolve` and `filter` are the SDK's `resolveSettings` and
`filterEscalatingDefaultMode`; `platform` defaults to `process.platform`.

`createClaudeBackend(queryFn?, versionFn?, readSettings?: ReadSettings)`: the third argument
defaults to `readAgentSettings`. The local query type gains `getSettings?(): Promise<unknown>`.

New event (sidecar `protocol.ts`, mirrored in `agent-types.ts`):

```ts
| { kind: "settingsMode"; mode: string }
```

Consumes: the `models` event of Plan 2c (`{ kind: "models"; models; current; effort }`), unchanged
in shape.

## Rulings

1. `readAgentSettings` calls `resolve` with `cwd`, `settingSources: ["user", "project", "local"]`
   and, only when `platform` is `"win32"`, `readRegistryPolicy: () => ({ hklm: null, hkcu: null })`.
   From the result: `model` is `effective.model` when a non-empty string, else null; `effort` is
   `effective.effortLevel` when it is one of `low`, `medium`, `high`, `xhigh`, `max`, else null;
   `mode` is `permissions.defaultMode` of `filter(result)` when it is one of the five Peroun modes
   or `bypassPermissions`, else `"default"`. A throw, a rejection or no answer within `timeoutMs`
   (default `SETTINGS_READ_TIMEOUT_MS`) gives `UNKNOWN_SETTINGS`. It never rejects.
2. `clampEffort(level, levels)`: null for a null level; the level itself when `levels` is empty or
   holds it; otherwise the highest entry of `levels` that ranks at or below `level` in the order
   `low < medium < high < xhigh < max`, or the lowest entry of `levels` when all rank above.
3. At `start`, the backend asks `readSettings(p.cwd)` and, when the query has it, `getSettings()`
   (with its own `SETTINGS_READ_TIMEOUT_MS` race), without awaiting either before `start` returns.
   `getSettings()` gives an effort only through `applied.effort`, when that is an effort level.
4. **`settingsMode`** is emitted at most once, only when no `permissionMode` was requested, the
   session is open and no `ready` has arrived. Its mode is the profile's
   `settings.permissions.defaultMode` when that is a string, else the snapshot's mode; with an
   unknown snapshot and no profile mode, nothing is emitted. It is never sent to the agent:
   `bypassPermissions` here is shown, as the reported mode, and never passed to
   `setPermissionMode` or the `permissionMode` option.
5. **Current model**, first that applies: the newer of a model the user picked and the latest
   `ready` model (as in Plan 2c); the profile's `settings.model`; the snapshot's model; the row whose
   value is `"default"`, when the agent lists one; else null. A named model maps to a row as in
   Plan 2c (value, then resolved id).
6. **Effort**, first that applies: the newer of a level the user picked and the latest `ready`
   frame's `effort`; the `getSettings()` applied effort; the profile's `settings.effortLevel`; the
   snapshot's effort; else null. The emitted effort is
   `clampEffort(effort, levels of the current row)`.
7. A `models` event is emitted when the list arrives and again whenever the current model or the
   effort changes, as in Plan 2c; never before the list.
8. **UI reducer.** `modeRequested` with a mode, while `mode` is null, sets `mode` to it. `settingsMode`,
   while `mode` is null, sets `mode` to its mode and `modeFromSettings: true`; once `mode` is set it
   changes nothing. `ready`, `modeChanged` and `modeUnavailable` behave as in 0.4.0.
9. No prompt is sent and no model is called by any of this; the existing e2e check
   `no_model_request_before_first_prompt` must stay green.

## Tests

Sidecar, `agent-settings.test.ts` (fake `resolve` and `filter`, fake timers where needed):

- `reads_model_effort_and_mode`: `{ effective: { model: "m-1", effortLevel: "low" } }` with a filter
  returning `{ permissions: { defaultMode: "plan" } }` gives `{ model: "m-1", effort: "low",
  mode: "plan" }`; `resolve` saw `settingSources` user, project, local.
- `mode_comes_from_the_filtered_settings`: `effective.permissions.defaultMode` "acceptEdits" but a
  filter result without it gives mode "default".
- `missing_or_odd_values`: no model, effortLevel "turbo", defaultMode "sideways" give model null,
  effort null, mode "default".
- `registry_skipped_on_windows_only`: with platform "win32" the call has `readRegistryPolicy`
  returning both hives null; with "darwin" it has none.
- `failure_and_hang_are_unknown`: a throwing resolve, and one that never settles (after
  `timeoutMs`), both give `UNKNOWN_SETTINGS`.
- `clamp_effort`: ("max", ["low", "high"]) is "high"; ("low", ["medium", "high"]) is "medium";
  ("high", []) is "high"; (null, ["low"]) is null.

Sidecar, `defaults-at-open.test.ts` (`createClaudeBackend` with a fake query as in
`models-at-open.test.ts`, and a fake `readSettings`):

- `settings_mode_sent_when_no_mode_requested`: snapshot mode "plan", no `permissionMode`: a
  `settingsMode` "plan" event arrives before any prompt; none arrives a second time after `ready`.
- `no_settings_mode_when_a_mode_is_requested`: with `permissionMode: "auto"` no `settingsMode`.
- `profile_mode_wins`: profile settings `permissions.defaultMode` "acceptEdits" beats snapshot "plan".
- `current_model_known_before_the_first_prompt`: rows `default`, `big`, `small`; snapshot model
  "small" gives `current: "small"`; a profile model "big" gives "big"; neither gives "default".
- `effort_known_before_the_first_prompt`: `getSettings` answers `{ applied: { effort: "high" } }`
  and the snapshot says "low": effort "high"; without `getSettings`, "low".
- `effort_clamped_to_the_model_levels`: current row levels `["low", "high"]`, snapshot effort
  "max": effort "high".
- `agent_report_replaces_the_guess`: after a `ready` with model "big" and `effort: "medium"`, the
  next `models` event says `current: "big"`, effort "medium"; a later snapshot answer changes
  nothing.
- `settings_read_failure_or_hang_never_delays_the_session`: with a `readSettings` that never settles,
  `start` resolves, the `models` event arrives with the list, and a prompt is accepted; with one
  that rejects, the same.
- `bypass_from_settings_is_shown_not_sent`: snapshot mode "bypassPermissions": a `settingsMode`
  "bypassPermissions" is emitted; `setPermissionMode` is never called and the query options have no
  `permissionMode`.
- `no_prompt_sent_by_open_time_reads`: after all reads settle, the fake query received no prompt.

UI, `pills/at-open.test.tsx` (`ChatView` with a shared `createChatStore()`, `api` mocked as in the
existing models tests):

- `requested_mode_shows_at_once`: `modeRequested` "auto", no `ready`: a pill named "Mode: Auto" is
  there and enabled; choosing Plan from its menu calls `agentSetMode("k1", "plan")`.
- `settings_mode_shows_from_settings`: `modeRequested` null then `settingsMode` "plan": a pill named
  "Mode: Plan (from your settings)".
- `settings_mode_after_ready_is_ignored`: `ready` with mode "default", then `settingsMode` "plan":
  the pill still says Manual.
- `pills_show_at_open_and_change_before_the_first_prompt`: a `models` event with rows `big` (levels
  low, high) and `small`, `current: "big"`, `effort: "high"`: pills "Model: Big" and "Effort: High"
  are there before any prompt; choosing Small calls `agentSetModel("k1", "small")`; choosing Low
  calls `agentSetEffort("k1", "low")`.

End to end, `values_known_before_first_prompt` (ignored; in the fake-gateway set, spends no
tokens): a gateway-profile session started without a mode emits a `models` event whose `current`
is not null and a `settingsMode` event, before any prompt, and the fake gateway receives no model
request.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace sidecar test:run -- tests/agent-settings.test.ts
  tests/defaults-at-open.test.ts` and `npm run --workspace app/ui test:run -- tests/pills`; they fail.
  Commit `test(P2-T38): …`.
- [ ] Implement rulings 1–2 in `settings.ts`, 3–7 in `backend.ts`, 8 in `reducer.ts`.
- [ ] The two commands pass, and so do the existing models, modes and commands suites.
- [ ] `cargo xtask check` passes.
- [ ] Changelog fragment ("The composer shows the session's mode, model and effort as soon as it
  opens, and each can be changed before the first message.") and `feat(P2-T38): …`.
