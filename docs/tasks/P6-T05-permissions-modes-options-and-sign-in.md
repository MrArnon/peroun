---
id: P6-T05
title: "Permissions, modes, options and sign-in"
plan: plan-6-other-providers
status: done
depends_on: [P6-T04]
test_commit: 61dc386559940589b67e8c680605ef605f0c91c7
feat_commit: df07d29ebb1068a4663c8ce8669c7b2907ede9c0
---

# P6-T05: Permissions, modes, options and sign-in

Lane A, after P6-T04. Plan: `docs/plans/plan-6-other-providers.md`; spec Sections 5, 6 and 7 and
the Limits table. What the agent asks of the owner and what the owner sets on the agent: the
permission bridge, the agent's modes, its models and other options, and signing in.

## Files

- Modify: `sidecar/src/acp/backend.ts`
- Create: `sidecar/src/acp/{requests,options,signin}.ts` (lane A's own)
- Tests: new `sidecar/tests/acp-requests.test.ts`, `sidecar/tests/acp-options.test.ts`
- Changelog: none

## Behaviour

- **Permission requests.** The session's connection answers `session/request_permission` (other
  requests keep "method not found"). A request whose `sessionId` is not the session's, or with no
  options, is answered `{ outcome: { outcome: "cancelled" } }` at once. Otherwise the bridge keeps
  it under a new request id (`p-<n>`), at most `MAX_OPEN_PERMISSIONS` open (more are answered
  `cancelled`), and emits `permissionRequest`: `toolName` and `input` from the request's
  `toolCall` mapped as P6-T04 maps a tool call (or the known call's current mapping when only its
  id is given), `canAllowAlways` when an `allow_always` option is offered, and
  `canAllowOnce: false` when no `allow_once` option is (absent otherwise; spec amendment 1). At
  most `MAX_PERMISSION_OPTIONS` options are read, each name cut to
  `MAX_PERMISSION_OPTION_NAME_CHARS`; an option whose id passes `MAX_OPTION_ID_CHARS` is left out
  (spec amendment 3).
- **Answers.** `respond(requestId, { kind: "permission", decision })` picks the option by the spec's
  rule (`allowOnce` → first `allow_once`; `allowAlways` → first `allow_always`; `deny` → first
  `reject_once`, else first `reject_always`) and answers `{ outcome: { outcome: "selected", optionId
  } }`. An `allowAlways` whose kind is not offered answers the first `allow_once`; never a reject
  for an allow or an allow for a deny; when none fits, `cancelled`. An `allowOnce` is never answered
  with an `allow_always` option: without an `allow_once`, it answers the first reject option when
  `allow_always` was offered, else `cancelled`, and emits the notice `TEXT.noAllowOnce` (spec
  amendment 2). Any other response kind, or an unknown request id, is ignored. `interrupt()` and the
  session's end answer every open request `cancelled` and emit `requestCancelled` for each.
- **Modes.** The session's answer's `modes` (`currentModeId`, `availableModes`, at most
  `MAX_MODES`; id 1 to `MAX_MODE_ID_CHARS` characters, else the mode is left out; name cut to
  `MAX_MODE_NAME_CHARS`, description to `MAX_MODE_DESCRIPTION_CHARS` or `null`) emit
  `agentModes` with `configId: null` after `ready`; `current_mode_update` emits `modeChanged` and
  `agentModes` with the new current id. `setAgentMode(modeId)` sends `session/set_mode` (`setting`
  limit) only for a listed id, else rejects with `TEXT.noSuchMode`; the answer emits
  `agentModes`. No mode is ever sent without the owner.
- **Modes from an option.** When the answer has no `modes` but a `select` option of category
  `mode`, the first such option drives the same events: `agentModes` with `configId` its id,
  `current` its value and one mode per value (`id` the value, `name`, `description`), sent again
  whenever `configOptions` change it; `setAgentMode(modeId)` then sends `session/set_config_option`
  with `{ configId, value: modeId }` for a listed value, and `modeChanged` follows its answer.
- **Options.** `configOptions` from the answer and `config_option_update` (at most `MAX_OPTIONS`;
  a `select`'s grouped values flattened in order, at most `MAX_OPTION_VALUES`; an option whose id
  is empty or over `MAX_OPTION_ID_CHARS`, or of unknown type, is left out, and so is a value whose
  value is empty or over `MAX_OPTION_VALUE_CHARS`, since a cut one would be sent back as an id the
  agent does not have (spec Decision 63); names cut to `MAX_OPTION_NAME_CHARS` and descriptions
  to `MAX_OPTION_DESCRIPTION_CHARS`) emit `configOptions`. `setConfig(configId, value)` sends
  `session/set_config_option` with `{ configId, value }` for a select's listed value or `{
  configId, type: "boolean", value }` for a boolean, else rejects with `TEXT.noSuchOption`; the
  answer's full list emits `configOptions`.
- **Models.** When an option has the category `model`, `models` is emitted with its values as
  `ModelOption`s (`value`, `displayName` the name, `description` or "", `effortLevels: []`) and
  `current` its value and `effort: null`, and `ready`'s `model` is the current value's name;
  `setModel(model)` sends
  `setConfig` for that option. With no such option but the unstable `models` field
  (`availableModels` of `modelId`, `name`, `description`; `currentModelId`), the same `models`
  event (`effort: null`), and `setModel` sends `session/set_model` with `{ modelId }`. Neither:
  `setModel` rejects "method not found".
- **Sign-in.** When opening the session fails with the protocol's authentication error (code
  `-32000`, whatever its message or data: P6-S1's E1 met "Authentication required", "Authentication
  required: Use /auth to sign in or configure a model first." with the methods in `data`,
  "<provider> API key is missing or not configured." and "Sign in to <provider> to continue."), the
  backend emits `authRequired` with `decodeAuthMethods` of `initialize`'s `authMethods` (P6-T02's
  shared decoder) and waits. `authenticate(methodId)` checks the id (listed, or `""`) and resolves
  at once, so the core's request never waits on the sign-in; a wrong id rejects with "invalid
  params". In the background it then sends `authenticate` with `{ methodId }` (`authenticate` limit;
  skipped for `""`, the card's "Try again") and opens the session again as P6-T04 does. Success ends
  in `ready`; a failure of `authenticate` or of the reopening emits the notice
  `TEXT.signInFailed(<reason>)` and `authRequired` again. A second `authenticate` while one runs
  rejects with `TEXT.busy`. Prompts meanwhile are held by P6-T04's rule and sent after `ready`.

## Interfaces

The `AgentSession` methods `respond`, `setModel`, `setAgentMode`, `setConfig` and
`authenticate` as `backend.ts` and P6-T02 state them; the events of `protocol.ts` (`agentModes`
with `configId`, `models` with `effort`); the limits and `TEXT` of `acp/types.ts`;
`decodeAuthMethods` of `acp/decode-common.ts`. The fake agent's scenarios used: `session` with
`modes`, `configOptions` and `models`; `authRequired`; `turn` with `request`
(`session/request_permission`) and `update` (`current_mode_update`, `config_option_update`);
`delayMs` (on `authenticate`); `errors`; `log`.

## Tests

- `permission_requests_become_cards`: a request emits `permissionRequest` with the mapped tool and
  `canAllowAlways`.
- `answers_pick_the_matching_option`: each decision answers the option id of the spec's kind (the
  fake agent's log).
- `missing_kinds_offer_only_what_is_there`: with only `allow_once` and `reject_always`,
  `canAllowAlways` is false, "Allow always" answers the `allow_once` option and "Deny" the
  `reject_always` one; with only allow options, "Deny" answers `cancelled`.
- `requests_without_options_are_cancelled`: no options → `cancelled`, no event.
- `too_many_open_requests_are_cancelled`: the 33rd open request is answered `cancelled`.
- `permission_requests_pass_the_budgets`: after a `flood` past `MAX_PERIOD_EVENT_BYTES` and
  `MAX_PERIOD_EVENTS` in the turn, a request still emits `permissionRequest`, and
  `respond(…, allowOnce)` answers it (the log); a request whose tool call carries 3 MiB of `"`
  characters is emitted with only `title` and `kind` in `input`.
- `auth_required_passes_the_budgets`: a `flood` with `when: "start"` past both budgets, then the
  sign-in error, still emits `authRequired`; after `authenticate`, `ready` follows.
- `requests_for_other_sessions_are_cancelled`: another `sessionId` → `cancelled`, no event.
- `interrupt_answers_open_requests_cancelled`: two open requests are answered `cancelled` and two
  `requestCancelled` events follow.
- `modes_become_agent_modes`: the answer's modes emit `agentModes` with the current id and
  `configId: null`.
- `only_listed_modes_are_sent`: `setAgentMode` of a listed id sends `session/set_mode`; of another
  rejects and sends nothing.
- `mode_updates_follow`: `current_mode_update` emits `modeChanged` and `agentModes`.
- `model_options_become_models`: a `model` option emits `models` and sets `ready.model`.
- `set_model_uses_config_option`: `setModel` sends `session/set_config_option` for that option.
- `unstable_models_fall_back_to_set_model`: with only the `models` field, `setModel` sends
  `session/set_model`.
- `other_options_and_their_answers`: a select and a boolean option, each set once; the answer's
  list replaces the event; an unknown value is refused.
- `option_lists_are_capped`: grouped values flatten in order before the cap.
- `auth_required_sends_methods`: with `authRequired`, `authRequired` lists the methods and no
  `ready` comes.
- `any_minus_32000_asks_to_sign_in`: `errors` making `session/new` answer `-32000` "Sign in to
  fake-service to continue." gives `authRequired`; `-32603` gives `error` and `closed`.
- `authenticate_then_open_again`: `authenticate("m1")` is logged, then `session/new` succeeds and
  `ready` follows.
- `authenticate_answers_at_once`: with `delayMs` of 2,000 on `authenticate`, the call resolves
  before the agent answers; `ready` comes after; an `errors` answer to `authenticate` gives the
  notice `TEXT.signInFailed(…)` and `authRequired` again; an unlisted id rejects at once.
- `try_again_opens_again`: `authenticate("")` sends no `authenticate` and opens again.
- `prompts_wait_while_signing_in`: a prompt sent during sign-in is held, not refused, and reaches
  the log after `ready`.
- `modes_from_a_mode_option`: no `modes` and a `select` option of category `mode` give
  `agentModes` with `configId` and its values; `setAgentMode` sends `session/set_config_option`
  for it; with `modes` present, `configId` is `null` and the option stays an option only.
- `models_carry_no_effort`: both kinds of `models` event have `effort: null`.
- `request_and_option_caps_hold_at_n_and_n_plus_one`: one case per limit, N kept whole and N + 1 cut
  (or the extra entry dropped, or, for an id or an option's value, the entry left out):
  `MAX_PERMISSION_OPTIONS`, `MAX_PERMISSION_OPTION_NAME_CHARS`, `MAX_MODES`, `MAX_MODE_ID_CHARS`,
  `MAX_MODE_NAME_CHARS`, `MAX_MODE_DESCRIPTION_CHARS`, `MAX_OPTIONS`, `MAX_OPTION_VALUES`,
  `MAX_OPTION_ID_CHARS`, `MAX_OPTION_VALUE_CHARS`, `MAX_OPTION_NAME_CHARS`,
  `MAX_OPTION_DESCRIPTION_CHARS`, and `MAX_AUTH_METHODS` through `authRequired`.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commit `feat(P6-T05): …`; review; set this task `done`.
