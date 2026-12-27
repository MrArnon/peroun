---
id: P8-T10
title: "Hooks panel and test-runs"
plan: plan-8-agent-configuration
status: planned
depends_on: [P8-T09]
test_commit: null
feat_commit: null
---

# P8-T10: Hooks panel and test-runs

Lane F, branched from lane E's reviewed P8-T09 commit. Plan:
`docs/plans/plan-8-agent-configuration.md`; spec Sections 2, 5 and 6. The lazy `HookEditor` the
Hooks tab opens: the hook form, the switches, removal, and the test-run panel.

## Files

- Modify: `app/ui/src/config/HookEditor.tsx` (the placeholder's body)
- Create: `app/ui/src/config/hooks/**`, `app/ui/src/config/hooks.css`
- Tests: new `app/ui/tests/config-hooks/**`, against a mock of `config/configApi.ts`
- Changelog: none (P8-T06's fragment covers hooks)

## Behaviour

- **The form** (`add`, `edit`): the level (writable levels only), the event (a select of
  `HOOK_EVENTS`, fixed when editing), the matcher (shown only for events that have one, with the
  event's suggestions as a list the field offers; empty means every), the command (a multi-line code
  field) and the timeout in seconds (empty: the agent's default). Fields are checked by
  `config/limits.ts` before "Review", which calls `configHookEdit(target, hook, hookId)` and opens
  `ConfigDiffSlot`; the dialog says a command confirmation follows.
- **The switch** (`switch`): turning a hook off calls `configHookSetOn(id, false)`, on calls
  `configHookSetOn(id, true)`; both open the review dialog; the row's state changes only after the
  view reads again. **All hooks** (`allOff`): "Turn off all hooks at <Level>" and "Turn them on"
  call `configPreview` with `set ["disableAllHooks"] true` or `remove ["disableAllHooks"]`.
- **Remove**: `configHookRemove(id)` and the review dialog.
- **Test run** (`run`): a panel titled "Test run" with the hook's event, matcher and command (code
  text), the line "The command runs as you, in an empty scratch folder, for at most 60 seconds, with
  this input and without Peroun's keys. You will be asked to confirm it.", the sample from
  `configHookSample(id)` in a code field the owner may edit (checked: parses as a JSON object, at
  most `MAX_SAMPLE_BYTES`), and "Run". While it runs: "Running…" and the button disabled. A `null`
  answer shows "Not run". A result shows the outcome as words ("Continues", "Continues; the output
  is added as context", "Blocks; the agent sees the error output", "A non-blocking error the agent
  shows you"), "Stopped at the time limit" when `timedOut`, the exit code and the duration, the
  decision lines, and standard output and standard error each in a scrollable code block with "N
  bytes not shown" when cut. A hook that cannot run (managed, off, not a command) shows why and no
  "Run".
- **Text.** Commands, matchers, samples and outputs are text nodes in code style, with visible
  marks for hidden characters; colour never alone (outcomes are words).

## Interfaces

As P8-T02 placed them: `HookEditor` and its slot props, `HookRequest`, `ConfigDiffSlot`, the
wrappers, `HookRow`, `HookInput`, `HookRun`, `HOOK_EVENTS`, the limits.

## Tests

- `hook_form_fields_by_event`: the matcher shows for `PreToolUse` with its suggestions and hides for
  `Stop`.
- `hook_form_checks_limits`: command and matcher at N + 1 and a timeout of 0 keep "Review" disabled.
- `switch_turns_a_hook_off_and_on`: the calls and the review dialog for each.
- `all_hooks_switch_per_level`.
- `remove_goes_through_review`.
- `test_run_panel_shows_sample`.
- `sample_must_parse`: a JSON list and text past `MAX_SAMPLE_BYTES` keep "Run" disabled.
- `run_shows_outcome_and_outputs`: each outcome, a time-out, cut outputs.
- `cancelled_run_shows_nothing`: a `null` answer shows "Not run".
- `managed_hooks_cannot_run`.
- `hook_commands_are_code_text`: a command with `<script>`, ANSI and U+202E renders as code text with
  a visible mark.
- `hook_editor_is_lazy`.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec.
- [ ] Implement until green; `cargo xtask check` (`HookEditor` within 6 KiB).
- [ ] Commits `test(P8-T10): …` and `feat(P8-T10): …`; review; set this task `done`.
