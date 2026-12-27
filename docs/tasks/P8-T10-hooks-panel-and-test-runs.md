---
id: P8-T10
title: "Hooks panel and test-runs"
plan: plan-8-agent-configuration
status: done
depends_on: [P8-T09]
test_commit: 390f49271e9bffc90fa3c2daf4abe62384dab480
feat_commit: 76ec35d5b7247b5841177f49105c2dda6eef2a38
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

- **The form** (`add`, `edit`): the level (writable levels only, fixed when editing), the event (a
  select of `HOOK_EVENTS`, fixed when editing), the matcher (shown only for events that have one,
  with the event's suggestions as a list the field offers; empty means every; fixed when editing,
  with "To move a hook, add a new one and remove this one"), the command (a multi-line code field)
  and the timeout in seconds (empty: the agent's default). When editing a hook whose
  `commandHidden` is set, the command field starts empty with "Hidden; leave empty to keep the
  command, or type a new one in full", and an empty field sends `command: null`; otherwise it starts
  with the command. A command holding `MASK` keeps "Review" disabled. Fields are checked by
  `config/limits.ts` before "Review", which calls `configHookEdit(target, hook, hookId)` and opens
  `ConfigDiffSlot`; the dialog says a command confirmation follows.
- **The switch** (`switch`): turning a hook off calls `configHookSetOn(id, false)`, on calls
  `configHookSetOn(id, true)`; both open the review dialog; the row's state changes only after the
  view reads again. **All hooks** (`allHooks`): one merged setting. "Turn all hooks off" asks the
  writable level to set it at and calls `configPreview` with `set ["disableAllHooks"] true` there;
  "Turn hooks back on" calls `configPreview` with `remove ["disableAllHooks"]` for each writable
  level
  in `allHooksOff`, one review after another; a managed level in it is named with `TEXT_MANAGED` and
  stays.
- **Remove**: `configHookRemove(id)` and the review dialog.
- **Test run** (`run`): a panel titled "Test run" with the hook's event, matcher and command (code
  text), the line "The command runs as you, starting in an empty scratch folder, for at most 60
  seconds, with this input and without Peroun's keys. You will be asked to confirm it." followed by
  `NOT_SANDBOX_LINE`, the sample from
  `configHookSample(id)` in a code field the owner may edit (checked: parses as a JSON object, at
  most `MAX_SAMPLE_BYTES`), and "Run". While it runs: "Running…" and the button disabled. A `null`
  answer shows "Not run". A result shows the outcome as words ("Continues", "Continues; the output
  is added as context", "Blocks; the agent sees the error output", "A non-blocking error the agent
  shows you"), "Stopped at the time limit" when `timedOut`, the exit code and the duration, the
  decision lines, `TEXT_OUTPUT_OPEN`'s words ("Output still open; stopped reading") when
  `stillOpen`, and standard output and standard error each in a scrollable code block with "N bytes
  not shown" when cut. A hook that cannot run (managed, off, not a command) shows why and no
  "Run".
- **Text.** Commands, matchers, samples and outputs are text nodes in code style, with visible
  marks for hidden characters; colour never alone (outcomes are words).

## Interfaces

From P8-T02, copied verbatim:

```ts
// HookEditorSlot's props, and ConfigDiffSlot's as P8-T09 copies them
type HookEditorProps = { request: HookRequest; overview: ConfigOverview; onDone(saved: boolean): void };
// config/configApi.ts (used here)
function configHookEdit(target: ConfigTarget, hook: HookInput, hookId: string | null): Promise<Preview>;
function configHookRemove(hookId: string): Promise<Preview>;
function configHookSetOn(hookId: string, on: boolean): Promise<Preview>;
function configHookSample(hookId: string): Promise<string>;
function configHookRun(hookId: string, sample: string): Promise<HookRun | null>;
function configPreview(target: ConfigTarget, edits: SettingsEdit[], baseHash: string | null): Promise<Preview>;
function configSave(previewId: string): Promise<ConfigSaved>;
// config/types.ts (P8-T02, frozen), copied verbatim
type FormKind = "permissions" | "environment" | "model" | "statusLine" | "outputStyle";
type FormRequest =
  | { kind: FormKind; target: ConfigTarget }
  | { kind: "new"; target: ConfigTarget; itemKind: ItemKind }
  | { kind: "delete" | "backups"; itemId: string };
type HookRequest =
  | { kind: "add"; target: ConfigTarget; event: string | null }
  | { kind: "edit" | "run" | "remove"; hookId: string }
  | { kind: "switch"; hookId: string; on: boolean }
  | { kind: "allHooks"; target: ConfigTarget; off: boolean };
  // allHooks off: set disableAllHooks at target; on: remove it at target (one level per request)
```

The types `HookRequest` (`add`, `edit`, `run`, `remove`, `switch`, `allHooks`), `HookRow` with
`commandHidden`, `HookInput` with `command: string | null`, `HookRun` with `stillOpen`; from
`config/limits.ts` `HOOK_EVENTS`, the hook limits, `MAX_SAMPLE_BYTES`, `MASK` and
`NOT_SANDBOX_LINE`.

## Tests

- `hook_form_fields_by_event`: the matcher shows for `PreToolUse` with its suggestions and hides for
  `Stop`.
- `hook_form_checks_limits`: command and matcher at N + 1 and a timeout of 0 keep "Review" disabled.
- `editing_fixes_event_and_matcher`: when editing, the level, event and matcher are read-only.
- `hidden_commands_are_kept`: a `commandHidden` hook's field starts empty and "Review" sends
  `command: null`; a typed command is sent in full; a command holding `•••` keeps "Review" disabled.
- `switch_turns_a_hook_off_and_on`: the calls and the review dialog for each.
- `all_hooks_switch_per_level`: "Turn all hooks off" sets it at the chosen level; "Turn hooks back
  on" removes it at each writable level in `allHooksOff`, and a managed one is named and stays.
- `remove_goes_through_review`.
- `test_run_panel_shows_sample`.
- `sample_must_parse`: a JSON list and text past `MAX_SAMPLE_BYTES` keep "Run" disabled.
- `run_shows_outcome_and_outputs`: each outcome, a time-out, cut outputs, and the still-open line.
- `run_panel_says_it_is_not_a_sandbox`: the panel shows `NOT_SANDBOX_LINE` before "Run".
- `cancelled_run_shows_nothing`: a `null` answer shows "Not run".
- `managed_hooks_cannot_run`.
- `hook_commands_are_code_text`: a command with `<script>`, ANSI and U+202E renders as code text
  with
  a visible mark.
- `hook_editor_is_lazy`.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec.
- [ ] Implement until green; `cargo xtask check` (`HookEditor` within 6 KiB).
- [ ] Commits `test(P8-T10): …` and `feat(P8-T10): …`; review; set this task `done`.
