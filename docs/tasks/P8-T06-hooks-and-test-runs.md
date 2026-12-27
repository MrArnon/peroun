---
id: P8-T06
title: "Hooks and test-runs"
plan: plan-8-agent-configuration
status: done
depends_on: [P8-T05]
test_commit: 3ab432dbcb3db8e46f652db03cd4e82e88cdf086
feat_commit: bf9f85c1d8b3989f4b8f0a59164c8f28731012a3
---

# P8-T06: Hooks and test-runs

Lane B, after P8-T05. Plan: `docs/plans/plan-8-agent-configuration.md`; spec Sections 5 and 6. Hooks
listed, added, edited, removed, turned off and on through Peroun's records, the all-hooks switch,
and the test-run: a hook's command run once with sample input after a native confirmation, in an
empty scratch folder, with a cleaned environment, a time limit and output caps.

## Files

- Modify: `crates/peroun-config/src/hooks.rs`, `app/src-tauri/src/config/{hooks,off,run}.rs` (the
  stubs' bodies; the commands `config_hook_edit`, `config_hook_remove`, `config_hook_set_on`,
  `config_hook_sample` and `config_hook_run` are P8-T02's frozen wrappers in `config/mod.rs`, which
  call these functions)
- Tests: new `crates/peroun-config/tests/hooks.rs`,
  `app/src-tauri/tests/{config_hooks,config_run}.rs`
  (the runs use small shell commands the tests write, such as `printf`, `cat`, `sleep` and `env`,
  in temporary folders; the Windows cases run on the hosted runner)
- Changelog: `changelog.d/agent-configuration-hooks.added.md` ("Add, edit, turn off and test-run the
  agent's hooks, with sample input, from Agent configuration.")

## Behaviour

### The model (`peroun-config`)

- `hooks_of(level, folder, value)` lists the hooks of `value["hooks"]` in file order: for each
  event,
  each group, each hook, a `Hook` with its `event`, the group's `matcher` (`None` when absent, empty
  or `*`), `kind` (the hook's `type`), `command` and `timeout` when present, `group` and `index`,
  `json` (the hook object as the file holds it) and `editable` (the event in `HOOK_EVENTS`, the kind
  `command`, no member outside `type`, `command` and `timeout`, and the level not managed). `key`
  is the first 16 hex digits of the SHA-256 of the level's name, the folder (or empty), the event,
  the matcher (or empty), the compact JSON of `json` and the decimal `occurrence` (how many earlier
  hooks of that event and matcher have the same JSON), each followed by a NUL, so identical hooks
  have different keys and a reformat changes none. A malformed `hooks` value lists nothing (the
  checks name the problem). The webview's ids are `<settings item id>/<key>` for a hook and
  `<settings item id>/off-<key>` for a record; the host splits an id at its last `/` and finds the
  file through `ConfigIds::entry`.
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
  A `hook` whose `group` and `index` no longer hold the same JSON answers a `Problem`
  (`TEXT_HOOK_CHANGED`).

### Commands

- `hook_edit_with(deps, target, hook, hook_id)` (`config_hook_edit`): `hook_id` `None` adds, else
  replaces; the input is checked by the Limits (`event` in `HOOK_EVENTS`; `matcher` at most
  `MAX_MATCHER_CHARS`, only for events with matchers, else refused; `command` 1 to
  `MAX_COMMAND_CHARS`, no NUL, no `MASK` (`TEXT_MASK_SENT`), or `null`, which keeps the hook's
  command as the file holds it and is refused when adding; `timeout` 1 to `MAX_HOOK_TIMEOUT_S` or
  `None`). When replacing, `event` and `matcher` must equal the hook's (else "A hook's event and
  matcher are fixed; add a new hook instead"; spec Decision 49). The JSON is `{ "type": "command",
  "command": …, "timeout": … }`; the answer is P8-T05's preview of the level's settings file, so
  the save asks the code confirmation.
- `hook_remove_with(deps, hook_id)` (`config_hook_remove`): the preview of `Remove`; no
  confirmation at the save.
- `hook_set_on_with(deps, hook_id, false)` (`config_hook_set_on`): the preview of `Remove` with
  `then: RecordOff(record)`, where the record holds the hook's key, level, folder, event, matcher,
  JSON and the time; after the write `deps.state.off.add` keeps it (a failure there answers "The
  hook was removed, but Peroun could not keep it; its JSON is in the backups").
  `hook_set_on_with(deps, id, true)` for a record id: the preview of `Restore` with
  `then: DropOff(key)`, which the save confirms like any new code; the record is dropped only after
  the write. The hook comes back by the rule for a new hook, so the file means what it meant,
  though its place in its group may differ (spec Decision 47).
- The all-hooks setting is a P8-T05 preview with `set ["disableAllHooks"] true` at one writable
  level, or `remove ["disableAllHooks"]` at each level that sets it, sent by the view; nothing here.
  Turning hooks back on is a lost guard, which P8-T05's save confirms natively.

### Records (`off.rs`)

- `agent-config.json` in Peroun's config folder: `{ "version": 1, "offHooks": [OffRecord…] }`, read
  up to `MAX_PEROUN_CONFIG_BYTES`, at most `MAX_OFF_HOOKS` records (an `add` past it answers "Too
  many hooks are turned off; turn some on or remove them"); written atomically through a temporary
  file in the same folder (`0600`); a file that does not parse, or holds an entry the checks refuse,
  is set aside as `agent-config.json.corrupt-<ms>` (the newest three kept, as Plan 3's
  `extensions.json`), and the run starts with no records and one line in the overview's status
  ("Turned-off hooks could not be read; the file was kept as …"), which `status` answers. A record's
  `key` is the hook key its JSON had at its level, so `rows` can list it in place as `on: false`
  under the id `<settings item id>/off-<key>`.

### Test-runs (`run.rs`)

- `hook_sample(deps, hook_id)` (`config_hook_sample`) answers the fixture of the hook's event
  (`fixtures/config/hook-inputs/<Event>.json`, built in with `include_str!`), pretty-printed, with
  `cwd` `"<scratch>"` and `transcript_path` `"<scratch>/transcript.jsonl"`; an event of
  `HOOK_EVENTS` without a fixture (P8-S1 recorded 16 of the 35) answers the four fields every
  input has (`session_id`, `transcript_path`, `cwd`, `hook_event_name`).
- `hook_run_with(deps, temp, hook_id, sample)` (`config_hook_run`) reads the hook from its settings
  file at that moment (the hook gone or changed: `TEXT_HOOK_CHANGED`), and refuses, each with one
  line: a managed hook or a turned-off record (`TEXT_NOT_RUNNABLE`), a hook that is not `editable`
  ("Only command hooks can be test-run"), a sample that does not parse as a JSON object or passes
  `MAX_SAMPLE_BYTES`, a second run while `deps.state.running` is held (`TEXT_RUN_BUSY`, by
  `try_lock`), and on Windows `TEXT_NO_WINDOWS_RUN` (refused in 0.11.0, P8-S1's E5 as amended;
  P8-T13). Then it asks `deps.consent.confirm_run(command)` every time, the command as the file
  holds it (`TEXT_CONFIRM_RUN` says it is not a sandbox); `false` answers `None`. Then
  `run_with(RunInput { command, event, sample, vars: run_vars(<deps.env.vars>), mask: <every value
  of deps.env.vars>, shell: &hook_shell(deps.env)?, temp, limit })`, the limit the hook's `timeout`
  or `MAX_RUN_SECS`, whichever is lower. Neither function logs the command, the sample or the
  outputs.
- `run_vars(source)` answers the child's whole environment: `source` less
  `peroun_paths::NESTED_SESSION_VARS`, the `SIDECAR_LOADER_VARS`, every `AGENT_ENV_PREFIX` name,
  the connection profiles' variables (`profiles::{CREDENTIAL_ENV, PROVIDER_SWITCHES,
  ENDPOINT_ENV}`), `RUN_DROP_VARS` (the agent sockets, and every name ending `_AGENT_SOCK`), and
  every variable whose name passes `is_secret_name` or whose value passes `is_secret_value`; `HOME`
  and `PATH` stay. `run_with` adds `CLAUDE_PROJECT_DIR`.
- `run_with(input)` makes `<temp>/hook-run-<16 hex digits>` (`0700` on Unix) with an empty
  `transcript.jsonl`; replaces the sample's `cwd` and `transcript_path` when they start with
  `<scratch>` by the real folder; starts `shell.program` with `shell.args` and the command as the
  last argument (`hook_shell`: on Unix `/bin/sh` with `-c`, as P8-S1's E5 found the agent does on
  macOS and Linux; on Windows `Err(TEXT_NO_WINDOWS_RUN)` in 0.11.0, the runner test's shell being
  P8-T13's; `TEXT_NO_SHELL` when the program is missing), the scratch folder
  as its working folder, `vars` plus `CLAUDE_PROJECT_DIR` (the scratch folder) as its whole
  environment, standard input a pipe that gets the sample and is closed, standard output and
  standard error pipes; on Unix in a new process group.
- Two threads read the outputs, keeping the first `MAX_RUN_OUTPUT_BYTES` of each and counting the
  rest, so the program never blocks on a full pipe. At `limit` the group gets `SIGTERM`, then
  `SIGKILL` after `RUN_KILL_GRACE` (on Windows `guard::kill_tree`), and the run is `timedOut`.
  After the shell exits or is killed, the readers get one more `RUN_KILL_GRACE`; a reader still
  blocked (a child that left the group holds the pipe) is abandoned, its output so far kept,
  and `stillOpen` set (the panel shows `TEXT_OUTPUT_OPEN`), so the run always ends and `running` is
  released. Then the folder is removed (best effort; a leftover `hook-run-*` older than
  an hour is removed at the next run).
- `HookRun`: `code` (`None` when killed), `timedOut`, `ms`, both outputs decoded lossily, cleaned of
  ANSI and control characters but tab and newline, masked (every value of the sidecar's environment
  of at least `MIN_MASKED_VALUE_CHARS` characters, longest first, and every word `is_secret_value`
  catches, replaced by `MASK`; `mask` holds the values), `stdoutCut` and `stderrCut` (bytes not
  kept), `outcome` (`continues`
  for 0, `context` for 0 with non-empty output that is not JSON on `UserPromptSubmit` and
  `SessionStart`, `blocks` for 2, `error` for any other code or a kill) and `decision` (from output
  that parses as a JSON object: `decision`, `continue`, `stopReason`, `reason` and the
  `hookSpecificOutput` members as `key: value` lines, cut to `MAX_DESCRIPTION_CHARS`, or `None`)
  and `stillOpen`.

## Interfaces

From P8-T02, copied verbatim:

```rust
// peroun-config (hooks.rs)
pub struct Hook { pub key: String, pub occurrence: usize, pub event: String, pub matcher: Option<String>,
    pub kind: String, pub command: Option<String>, pub timeout: Option<u32>,
    pub group: usize, pub index: usize, pub json: Value, pub editable: bool }
pub fn hooks_of(level: Level, folder: Option<&Path>, value: &Value) -> Vec<Hook>;
pub enum HookChange { Add { event: String, matcher: Option<String>, json: Value },
    Replace { json: Value }, Remove, Restore { event: String, matcher: Option<String>, json: Value } }
pub fn hook_edits(value: &Value, hook: Option<&Hook>, change: HookChange) -> Result<Vec<Edit>, Problem>;
pub const HOOK_EVENTS: &[&str];
// host
pub struct ConfigDeps<'a> { pub env: &'a Env, pub known: &'a [PathBuf],
    pub state: &'a ConfigState, pub viewer: &'a ViewerState, pub consent: &'a dyn Consent,
    pub live: &'a [LiveSession], pub announce: &'a dyn Fn(&Written), pub now_ms: u64 }
pub trait Consent: Send + Sync {
    fn confirm_code(&self, changes: &[CodeChange]) -> bool;
    fn confirm_secret(&self, names: &[String]) -> bool;
    fn confirm_run(&self, command: &str) -> bool; }
pub enum Then { RecordOff(off::OffRecord), DropOff(String) }
impl ConfigIds { pub fn entry(&self, id: &str) -> Option<ConfigEntry>; }
pub fn preview_with(deps: &ConfigDeps, target: &ConfigTarget, edits: &[SettingsEdit],
    base_hash: Option<&str>) -> Result<Preview, String>;                   // write.rs (P8-T05)
pub fn preview_then_with(deps: &ConfigDeps, target: &ConfigTarget, edits: &[Edit],
    base_hash: Option<&str>, then: Option<Then>) -> Result<Preview, String>;   // write.rs (P8-T05)
// config/hooks.rs (P8-T06); hook ids are "<settings item id>/<key>" or "<settings item id>/off-<key>"
pub fn hook_edit_with(deps: &ConfigDeps, target: &ConfigTarget, hook: &HookInput,
    hook_id: Option<&str>) -> Result<Preview, String>;
pub fn hook_remove_with(deps: &ConfigDeps, hook_id: &str) -> Result<Preview, String>;
pub fn hook_set_on_with(deps: &ConfigDeps, hook_id: &str, on: bool) -> Result<Preview, String>;
pub fn hook_sample(deps: &ConfigDeps, hook_id: &str) -> Result<String, String>;
// config/off.rs (P8-T06)
pub struct OffRecord { pub key: String, pub level: Level, pub folder: Option<PathBuf>,
    pub event: String, pub matcher: Option<String>, pub json: serde_json::Value, pub off_ms: u64 }
impl OffRecords { pub fn open(path: PathBuf) -> OffRecords;
    pub fn rows(&self, level: Level, folder: Option<&Path>) -> Vec<OffRecord>;
    pub fn add(&self, r: OffRecord) -> Result<(), String>;
    pub fn drop(&self, key: &str) -> Result<(), String>;
    pub fn status(&self) -> Option<String>; }                // the set-aside line, once
// config/run.rs (P8-T06)
pub struct Shell { pub program: PathBuf, pub args: Vec<String> }        // the command goes last
pub fn hook_shell(env: &Env) -> Result<Shell, &'static str>;
pub fn run_vars(source: &[(String, String)]) -> Vec<(String, String)>;  // the child's whole env
pub struct RunInput<'a> { pub command: &'a str, pub event: &'a str, pub sample: &'a str,
    pub vars: Vec<(String, String)>, pub mask: Vec<String>, pub shell: &'a Shell,
    pub temp: &'a Path, pub limit: Duration }
pub fn run_with(input: RunInput) -> Result<HookRun, String>;
pub fn hook_run_with(deps: &ConfigDeps, temp: &Path, hook_id: &str, sample: &str)
    -> Result<Option<HookRun>, String>;          // the refusals, `running`, consent; None: cancelled
```

Also used: `Held`, `Previews::hold` and `save_with` as P8-T05 copies them; `HookRow`,
`HookInput`, `HookRun`; the limits, `RUN_DROP_VARS` and the lines.

## Tests

- `hooks_are_listed_with_ids` (`crates/peroun-config/tests/hooks.rs`): order, matchers (`*` and
  empty
  as every), keys stable across a reformat and different across levels and folders; two identical
  hooks in one group get occurrences 0 and 1 and different keys.
- `unknown_events_and_types_are_kept`: listed not editable; an edit elsewhere keeps them byte for
  byte.
- `new_hooks_join_their_matcher_group`: an existing group, a new group, a new event, no `hooks` key.
- `edits_change_only_that_hook`: `command` and `timeout`, a removed timeout.
- `kept_commands_and_fixed_matchers` (`app/src-tauri/tests/config_hooks.rs`): an edit with
  `command: null` keeps the file's command byte for byte (one with an embedded token included); a
  `command` holding `•••` is refused with `TEXT_MASK_SENT`; `null` when adding is refused; a changed
  event or matcher on an edit is refused.
- `removing_prunes_empty_groups`: the hook, then the group, then the event, then `hooks`.
- `turning_off_removes_and_records` (`app/src-tauri/tests/config_hooks.rs`): the file loses the
  hook,
  the record appears only after the write, and a cancelled or conflicting save leaves no record.
- `turning_on_restores_after_confirmation`: the confirmation names the command; "Cancel" keeps the
  record; "Save" puts it at the end of the first group with its matcher (or a new group at the end
  of its event when that group was pruned) and drops the record.
- `records_are_capped_and_set_aside`: `MAX_OFF_HOOKS` + 1 refused; a broken file set aside with the
  newest three kept; `MAX_PEROUN_CONFIG_BYTES` + 1 read as broken.
- `all_hooks_switch`: the preview sets and removes `disableAllHooks`.
- `hook_limits_hold_at_n_and_n_plus_one`: matcher, command and timeout; a matcher on an event
  without one.
- `test_runs_ask_every_time` (`config_run.rs`): two runs ask twice; "Cancel" starts nothing.
- `test_runs_read_the_hook_at_run_time`: a hook moved within its file after the overview is
  confirmed and run; a hook whose command changed, or a hook gone, answers `TEXT_HOOK_CHANGED` and
  asks nothing.
- `test_runs_use_a_scratch_folder`: `pwd` prints the scratch folder, `CLAUDE_PROJECT_DIR` equals it,
  the transcript exists and is empty, the folder is gone after.
- `test_runs_clean_the_environment`: `run_vars` of a synthetic environment holding `API_TOKEN`, a
  JWT-shaped value under `FOO`, one name of each profile list (the lists are `pub(crate)`, so the
  test names them: `ANTHROPIC_API_KEY` for `CREDENTIAL_ENV`, `CLAUDE_CODE_USE_BEDROCK` for
  `PROVIDER_SWITCHES`, `ANTHROPIC_UNIX_SOCKET` for `ENDPOINT_ENV`), the nested-session variables
  `CLAUDECODE` and `CLAUDE_CODE_ENTRYPOINT`, `PEROUN_AGENT_ENV_NODE_OPTIONS`, `NODE_OPTIONS`,
  `SSH_AUTH_SOCK`, `SSH_AGENT_PID`, `GPG_AGENT_INFO` and `ALPHA_AGENT_SOCK` drops each and keeps
  `PATH` and `HOME`; a run of `env` through `hook_run_with` prints none of them.
- `test_runs_stop_at_the_limit` (Unix): `sleep 30` with a 1 s timeout ends within the grace, with
  its
  child `sleep` in the group gone too; `timedOut` true.
- `test_run_output_is_capped`: 1 MiB on each stream gives `MAX_RUN_OUTPUT_BYTES` kept and the rest
  counted, and the run ends.
- `a_held_output_never_holds_the_run` (Unix): `set -m; (sleep 30) & echo started` (a child in its
  own process group that keeps standard output open) ends within the limit plus two graces with
  `stillOpen` true and "started" kept, and a second run can start at once.
- `outcomes_follow_exit_codes`: 0, 0 with context on `UserPromptSubmit`, 2 and 1.
- `decisions_are_parsed`: a JSON object with `decision` and `hookSpecificOutput`; non-JSON output.
- `one_test_run_at_a_time`: a run while another holds `running` answers `TEXT_RUN_BUSY` without
  asking.
- `managed_and_off_hooks_do_not_run`.
- `samples_are_synthetic`: every event's sample parses, names `<scratch>`, and holds no path of the
  machine the tests run on; an event without a fixture gives the four common fields.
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
