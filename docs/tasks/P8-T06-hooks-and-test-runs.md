---
id: P8-T06
title: "Hooks and test-runs"
plan: plan-8-agent-configuration
status: planned
depends_on: [P8-T05]
test_commit: null
feat_commit: null
---

# P8-T06: Hooks and test-runs

Lane B, after P8-T05. Plan: `docs/plans/plan-8-agent-configuration.md`; spec Sections 5 and 6. Hooks
listed, added, edited, removed, turned off and on through Peroun's records, the all-hooks switch,
and the test-run: a hook's command run once with sample input after a native confirmation, in an
empty scratch folder, with a cleaned environment, a time limit and output caps.

## Files

- Modify: `crates/peroun-config/src/hooks.rs`, `app/src-tauri/src/config/{hooks,off,run}.rs` (the
  stubs' bodies and the commands `config_hook_edit`, `config_hook_remove`, `config_hook_set_on`,
  `config_hook_sample`, `config_hook_run`)
- Tests: new `crates/peroun-config/tests/hooks.rs`, `app/src-tauri/tests/{config_hooks,config_run}.rs`
  (the runs use small shell commands the tests write, such as `printf`, `cat`, `sleep` and `env`,
  in temporary folders; the Windows cases run on the hosted runner)
- Changelog: `changelog.d/agent-configuration-hooks.added.md` ("Add, edit, turn off and test-run the
  agent's hooks, with sample input, from Agent configuration.")

## Behaviour

### The model (`peroun-config`)

- `hooks_of(level, folder, value)` lists the hooks of `value["hooks"]` in file order: for each event,
  each group, each hook, a `Hook` with its `event`, the group's `matcher` (`None` when absent, empty
  or `*`), `kind` (the hook's `type`), `command` and `timeout` when present, `group` and `index`,
  `json` (the hook object as the file holds it) and `editable` (the event in `HOOK_EVENTS`, the kind
  `command`, no member outside `type`, `command` and `timeout`, and the level not managed). `id` is
  the first 16 hex digits of the SHA-256 of the level's name, the folder (or empty), the event, the
  matcher (or empty) and the compact JSON of `json`, each followed by a NUL. A malformed `hooks`
  value lists nothing (the checks name the problem).
- `hook_edits(value, hook, change)` answers the `Edit`s for a change:
  - `Add { event, matcher, json }`: appended to the `hooks` list of the first group of that event
    whose matcher equals `matcher` (both `None` count as equal), else a new group
    `{ "matcher": …, "hooks": [json] }` (no `matcher` member for `None`) at the end of the event's
    list, creating the event and `hooks` when absent;
  - `Replace { json }`: the hook's members set to `json`'s (only `command` and `timeout` change; a
    removed `timeout` is removed);
  - `Remove`: the hook removed, its group when it becomes empty, the event when it has no group, and
    `hooks` when it has no event;
  - `Restore { event, matcher, json }`: as `Add`.
  A `hook` whose `group` and `index` no longer hold the same JSON answers a `Problem` ("The hook
  changed since it was read; review it again").

### Commands

- `config_hook_edit(target, hook, hookId)`: `hookId` `None` adds, else replaces; the input is checked
  by the Limits (`event` in `HOOK_EVENTS`; `matcher` at most `MAX_MATCHER_CHARS`, only for events
  with matchers, else refused; `command` 1 to `MAX_COMMAND_CHARS`, no NUL; `timeout` 1 to
  `MAX_HOOK_TIMEOUT_S` or `None`); the JSON is `{ "type": "command", "command": …, "timeout": … }`;
  the answer is P8-T05's preview of the level's settings file, so the save asks the command
  confirmation.
- `config_hook_remove(hookId)`: the preview of `Remove`; no confirmation at the save.
- `config_hook_set_on(hookId, false)`: the preview of `Remove` with `then: RecordOff(record)`, where
  the record holds the hook's level, folder, event, matcher, JSON and the time; after the write
  `OffRecords::add` keeps it (a failure there answers "The hook was removed, but Peroun could not
  keep it; its JSON is in the backups"). `config_hook_set_on(id, true)` for a record id: the preview
  of `Restore` with `then: DropOff(id)`, which the save confirms like any new command; the record is
  dropped only after the write.
- The all-hooks switch is a P8-T05 preview with `set ["disableAllHooks"] true` or `remove
  ["disableAllHooks"]`, sent by the view; nothing here.

### Records (`off.rs`)

- `agent-config.json` in Peroun's config folder: `{ "version": 1, "offHooks": [OffRecord…] }`, read
  up to `MAX_PEROUN_CONFIG_BYTES`, at most `MAX_OFF_HOOKS` records (an `add` past it answers "Too
  many hooks are turned off; turn some on or remove them"); written atomically through a temporary
  file in the same folder (`0600`); a file that does not parse, or holds an entry the checks refuse,
  is set aside as `agent-config.json.corrupt-<ms>` (the newest three kept, as Plan 3's
  `extensions.json`), and the run starts with no records and one line in the overview's status
  ("Turned-off hooks could not be read; the file was kept as …"). A record's id is the hook id its
  JSON would have at its level, so `rows` can list it in place as `on: false`.

### Test-runs (`run.rs`)

- `config_hook_sample(hookId)` answers the fixture of the hook's event
  (`fixtures/config/hook-inputs/<Event>.json`, built in with `include_str!`), pretty-printed, with
  `cwd` `"<scratch>"` and `transcript_path` `"<scratch>/transcript.jsonl"`.
- `config_hook_run(hookId, sample)` refuses, each with one line: a managed hook or a turned-off
  record ("This hook cannot be test-run"), a hook that is not `editable` ("Only command hooks can be
  test-run"), a sample that does not parse as a JSON object or passes `MAX_SAMPLE_BYTES`, a second
  run while one runs ("A test run is already running"), and on Windows whatever P8-S1's E5 ruled
  (`TEXT_NO_WINDOWS_RUN` until a runner reports). Then it asks `consent.confirm_run(command)` every
  time; `false` answers `null`.
- `run_with` makes `<temp>/hook-run-<16 hex digits>` (`0700` on Unix) with an empty
  `transcript.jsonl`; replaces the sample's `cwd` and `transcript_path` when they start with
  `<scratch>` by the real folder; starts `shell.program` with `shell.args` and the command as the
  last argument (`hook_shell`: on Unix `/bin/sh` with `-c`, or what P8-S1 ruled; `TEXT_NO_SHELL`
  when the program is missing), the scratch folder as its working folder, the given variables as
  its whole environment, standard input a pipe that gets the sample and is closed, standard output
  and standard error pipes; on Unix in a new process group. The variables are the sidecar's
  environment (the login shell's, Plan 6) less `peroun_paths::NESTED_SESSION_VARS`, the
  `SIDECAR_LOADER_VARS`, every `AGENT_ENV_PREFIX` name, the connection profiles' variables
  (`profiles::{CREDENTIAL_ENV, PROVIDER_SWITCHES, ENDPOINT_ENV}`), and every variable whose name
  passes `is_secret_name` or whose value passes `is_secret_value`; plus `CLAUDE_PROJECT_DIR` set to
  the scratch folder.
- Two threads read the outputs, keeping the first `MAX_RUN_OUTPUT_BYTES` of each and counting the
  rest, so the program never blocks on a full pipe. The limit is the hook's `timeout` or
  `MAX_RUN_SECS`, whichever is lower; at it the group gets `SIGTERM`, then `SIGKILL` after
  `RUN_KILL_GRACE` (on Windows `guard::kill_tree`), and the run is `timedOut`. Then the folder is
  removed (best effort; a leftover `hook-run-*` older than an hour is removed at the next run).
- `HookRun`: `code` (`None` when killed), `timedOut`, `ms`, both outputs decoded lossily, cleaned of
  ANSI and control characters but tab and newline, masked (every value of the sidecar's environment
  of at least `MIN_MASKED_VALUE_CHARS` characters, longest first, and every word `is_secret_value`
  catches, replaced by `MASK`), `stdoutCut` and `stderrCut` (bytes not kept), `outcome` (`continues`
  for 0, `context` for 0 with non-empty output that is not JSON on `UserPromptSubmit` and
  `SessionStart`, `blocks` for 2, `error` for any other code or a kill) and `decision` (from output
  that parses as a JSON object: `decision`, `continue`, `stopReason`, `reason` and the
  `hookSpecificOutput` members as `key: value` lines, cut to `MAX_DESCRIPTION_CHARS`, or `None`).

## Interfaces

As P8-T02 placed them: `Hook`, `HookChange`, `hooks_of`, `hook_edits`, `HOOK_EVENTS`; `OffRecord`,
`OffRecords`, `Then`, `Held`; `Shell`, `hook_shell`, `run_with`, `Consent`; `HookRow`, `HookInput`,
`HookRun`; the limits and lines.

## Tests

- `hooks_are_listed_with_ids` (`crates/peroun-config/tests/hooks.rs`): order, matchers (`*` and empty
  as every), ids stable across a reformat and different across levels and folders.
- `unknown_events_and_types_are_kept`: listed not editable; an edit elsewhere keeps them byte for
  byte.
- `new_hooks_join_their_matcher_group`: an existing group, a new group, a new event, no `hooks` key.
- `edits_change_only_that_hook`: `command` and `timeout`, a removed timeout.
- `removing_prunes_empty_groups`: the hook, then the group, then the event, then `hooks`.
- `turning_off_removes_and_records` (`app/src-tauri/tests/config_hooks.rs`): the file loses the hook,
  the record appears only after the write, and a cancelled or conflicting save leaves no record.
- `turning_on_restores_after_confirmation`: the confirmation names the command; "Cancel" keeps the
  record; "Save" restores into the matcher's group and drops the record.
- `records_are_capped_and_set_aside`: `MAX_OFF_HOOKS` + 1 refused; a broken file set aside with the
  newest three kept; `MAX_PEROUN_CONFIG_BYTES` + 1 read as broken.
- `all_hooks_switch`: the preview sets and removes `disableAllHooks`.
- `hook_limits_hold_at_n_and_n_plus_one`: matcher, command and timeout; a matcher on an event
  without one.
- `test_runs_ask_every_time` (`config_run.rs`): two runs ask twice; "Cancel" starts nothing.
- `test_runs_use_a_scratch_folder`: `pwd` prints the scratch folder, `CLAUDE_PROJECT_DIR` equals it,
  the transcript exists and is empty, the folder is gone after.
- `test_runs_clean_the_environment`: with a synthetic environment holding `API_TOKEN`, a JWT-shaped
  value, a profile variable, a nested-session variable and `PEROUN_AGENT_ENV_NODE_OPTIONS`, `env`
  prints none of them and keeps `PATH` and `HOME`.
- `test_runs_stop_at_the_limit` (Unix): `sleep 30` with a 1 s timeout ends within the grace, with its
  child `sleep` in the group gone too; `timedOut` true.
- `test_run_output_is_capped`: 1 MiB on each stream gives `MAX_RUN_OUTPUT_BYTES` kept and the rest
  counted, and the run ends.
- `outcomes_follow_exit_codes`: 0, 0 with context on `UserPromptSubmit`, 2 and 1.
- `decisions_are_parsed`: a JSON object with `decision` and `hookSpecificOutput`; non-JSON output.
- `one_test_run_at_a_time`.
- `managed_and_off_hooks_do_not_run`.
- `samples_are_synthetic`: every event's sample parses, names `<scratch>`, and holds no path of the
  machine the tests run on.
- `sample_must_parse_and_fit`: `MAX_SAMPLE_BYTES` at N and N + 1; a JSON list refused.
- `test_run_output_is_masked`: a command printing a synthetic environment value of 8 characters and
  a token shape shows `MASK`; a 7-character value shows.
- `windows_runs_use_the_probed_shell` (Windows runner): the shell P8-S1 ruled runs `echo sample`, or
  the run is refused with `TEXT_NO_WINDOWS_RUN` as ruled.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec.
- [ ] Implement until green on macOS and Linux; the Windows case on the hosted runner;
  `cargo xtask check`.
- [ ] Commits `test(P8-T06): …` and `feat(P8-T06): …`; review; set this task `done`.
