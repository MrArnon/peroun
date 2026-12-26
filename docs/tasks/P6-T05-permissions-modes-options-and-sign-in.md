---
id: P6-T05
title: "Permissions, modes, options and sign-in"
plan: plan-6-other-providers
status: todo
depends_on: [P6-T04]
test_commit: null
feat_commit: null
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
  id is given), `canAllowAlways` when an `allow_always` option is offered. At most
  `MAX_PERMISSION_OPTIONS` options are read, each name cut to 100 characters.
- **Answers.** `respond(requestId, { kind: "permission", decision })` picks the option by the spec's
  rule (`allowOnce` → first `allow_once`; `allowAlways` → first `allow_always`; `deny` → first
  `reject_once`, else first `reject_always`) and answers `{ outcome: { outcome: "selected",
  optionId } }`. A decision whose kind is not offered answers the first option of the other
  allow kind for an allow decision, never a reject for an allow or an allow for a deny; when none
  fits, `cancelled`. Any other response kind, or an unknown request id, is ignored. `interrupt()`
  and the session's end answer every open request `cancelled` and emit `requestCancelled` for
  each.
- **Modes.** The session's answer's `modes` (`currentModeId`, `availableModes`, at most
  `MAX_MODES`, capped strings; a mode with an empty id is left out) emit `agentModes` after
  `ready`; `current_mode_update` emits `modeChanged` and `agentModes` with the new current id.
  `setAgentMode(modeId)` sends `session/set_mode` (`setting` limit) only for a listed id, else
  rejects with "This agent has no such mode"; the answer emits `agentModes`. No mode is ever sent
  without the owner.
- **Options.** `configOptions` from the answer and `config_option_update` (at most `MAX_OPTIONS`;
  a `select`'s grouped values flattened in order, at most `MAX_OPTION_VALUES`; capped strings; an
  option of unknown type left out) emit `configOptions`. `setConfig(configId, value)` sends
  `session/set_config_option` with `{ configId, value }` for a select's listed value or `{
  configId, type: "boolean", value }` for a boolean, else rejects with "This agent has no such
  option"; the answer's full list emits `configOptions`.
- **Models.** When an option has the category `model`, `models` is emitted with its values as
  `ModelOption`s (`value`, `displayName` the name, `description` or "", `effortLevels: []`) and
  `current` its value, and `ready`'s `model` is the current value's name; `setModel(model)` sends
  `setConfig` for that option. With no such option but the unstable `models` field
  (`availableModels` of `modelId`, `name`, `description`; `currentModelId`), the same `models`
  event, and `setModel` sends `session/set_model` with `{ modelId }`. Neither: `setModel` rejects
  "method not found".
- **Sign-in.** When opening the session fails with the protocol's authentication error (code
  `-32000` whose message or data says authentication is required; P6-S1's E1 records the exact
  shapes of the table's agents), the backend emits `authRequired` with `initialize`'s
  `authMethods` (at most `MAX_AUTH_METHODS`, capped) and waits. `authenticate(methodId)` sends
  `authenticate` with `{ methodId }` for a listed id (`authenticate` limit), then opens the session
  again as P6-T04 does; `authenticate("")` only opens it again (the card's "Try again"). A second
  failure emits `authRequired` again. Prompts meanwhile are refused with "Sign in first"; the
  core's queue holds them.

## Interfaces

The `AgentSession` methods `respond`, `setModel`, `setAgentMode`, `setConfig` and
`authenticate` as `backend.ts` and P6-T02 state them; the events of `protocol.ts`. The fake
agent's scenarios used: `session` with `modes`, `configOptions` and `models`; `authRequired`;
`turn` with `request` (`session/request_permission`) and `update` (`current_mode_update`,
`config_option_update`); `log`.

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
- `requests_for_other_sessions_are_cancelled`: another `sessionId` → `cancelled`, no event.
- `interrupt_answers_open_requests_cancelled`: two open requests are answered `cancelled` and two
  `requestCancelled` events follow.
- `modes_become_agent_modes`: the answer's modes emit `agentModes` with the current id; 51 modes
  keep 50.
- `only_listed_modes_are_sent`: `setAgentMode` of a listed id sends `session/set_mode`; of another
  rejects and sends nothing.
- `mode_updates_follow`: `current_mode_update` emits `modeChanged` and `agentModes`.
- `model_options_become_models`: a `model` option emits `models` and sets `ready.model`.
- `set_model_uses_config_option`: `setModel` sends `session/set_config_option` for that option.
- `unstable_models_fall_back_to_set_model`: with only the `models` field, `setModel` sends
  `session/set_model`.
- `other_options_and_their_answers`: a select and a boolean option, each set once; the answer's
  list replaces the event; an unknown value is refused.
- `option_lists_are_capped`: 51 options, 201 values and grouped values flatten and cap.
- `auth_required_sends_methods`: with `authRequired`, `authRequired` lists the methods and no
  `ready` comes.
- `authenticate_then_open_again`: `authenticate("m1")` is logged, then `session/new` succeeds and
  `ready` follows.
- `try_again_opens_again`: `authenticate("")` sends no `authenticate` and opens again.
- `prompts_wait_while_signing_in`: a prompt before `ready` rejects with "Sign in first".

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commit `feat(P6-T05): …`; review; set this task `done`.
