---
id: P8-T18
title: "Samples from a session"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T17]
test_commit: 90d3cd834a7b23e39d01780d2d3608613bf79e6c
feat_commit: 725bdca4789bcd894c19466e7014dd0bdfd6d839
---

# P8-T18: Samples from a session

Lane B, after P8-T17. Plan: `docs/plans/plan-8b-agent-configuration-follow-up.md`; spec Section 6
and the Research table "A session's last input" as P8-S2's E6 ruled it. A test-run's sample can be
built from an open session's last tool call, prompt or answer.

## Files

- Modify: `app/src-tauri/src/config/samples.rs`
- Tests: new `app/src-tauri/tests/config_samples.rs` (reads `fixtures/config/history/`)
- Changelog: `changelog.d/config-session-samples.added.md` ("A hook's test-run can use an open
  session's last input as its sample.")

## Behaviour

- **`sample_sessions_with(deps, hook_id)`.** For a live hook of a writable level (Plan 8's
  `named`), the sessions in `deps.live` that `notice::reached` names for a `Written` at the hook's
  level, folder and kind `Settings`, each `{ key, label }`: the label is the session's folder's last
  name, a middle dot and the first 8 characters of its key (`work · 3f9a1c2e`); no time, since the
  list reads no history and `LiveSession` holds no start time. A managed hook, an off record
  (`off-…`) and a plugin hook (an id whose item part starts with `plg-`, which `ConfigIds` never
  holds) answer an empty list; any other unknown id answers Plan 8's `TEXT_HOOK_CHANGED`.
- **`session_sample_with(deps, history, hook_id, session_key)`.** The session must be in that list
  (else "This session is not open for this hook"). `history(session_key)` gives its entries; only
  the newest `MAX_SAMPLE_HISTORY` are read. By event, as E6's fixtures map it:
  - `PreToolUse`, `PermissionRequest`: the newest `toolUse` block of an `assistantMessage` whose
    tool name the matcher names gives `tool_name`, `tool_input` and `tool_use_id` (its `id`; not
    for `PermissionRequest`);
  - `PostToolUse`: the newest such call with a `toolResult` without `isError` adds
    `tool_response`: for `Bash` `{ "stdout": <the result's text>, "stderr": "", "interrupted":
    false, "isImage": false, "noOutputExpected": false }`, for any other tool the text;
    `PostToolUseFailure`: the newest with `isError` adds `error` (the text) and `is_interrupt:
    false`;
  - `UserPromptSubmit`: the newest `userPrompt` gives `prompt`;
  - `Stop`: the newest `turnEnd`'s `text` gives `last_assistant_message`; `SubagentStop`: the
    newest `task` of kind `subagent` and status `completed` gives `agent_id` (`taskId`),
    `agent_type` (`subagentType`) and `last_assistant_message` (`summary`), and
    `agent_transcript_path` is `<scratch>/subagents/agent-<agent_id>.jsonl`; both with
    `stop_hook_active: false`;
  - for the tool and stop events, `model` from the newest `ready`, `effort` as `{ "level": … }`
    from the newest `models` event's `effort` when it is a string, and `context_window` as
    `{ "context_window_size": … }` from the newest `contextUsage.windowTokens` when it is a
    number (P8-S2's E6; each kept from the recorded sample when history lacks it);
  - any other event: `Err(TEXT_NO_SAMPLE)` with the event's name.
  The matcher: absent, empty or `*` matches every call; text of letters, digits, `_` and `-`, or
  such names joined by `|`, matches those names exactly; anything else matches every call and the
  answer's `note` is `TEXT_SAMPLE_PATTERN` (else `None`). No matching entry answers
  `Err(TEXT_NO_SAMPLE)`.
- **The sample.** Starts from the recorded sample for the event (Plan 8's `hook_sample`), then sets
  the fields above, `session_id` to the session's agent session id (the newest `ready` event's
  `agentSessionId`, else its key), `permission_mode` to the newest `ready` or `modeChanged` mode,
  else `LiveSession.permission_mode`, when the event has it, and keeps `cwd` as
  `<scratch>` and `transcript_path` as `<scratch>/transcript.jsonl`. Pretty-printed; past
  `MAX_SAMPLE_BYTES` it answers `Err(TEXT_SAMPLE_TOO_LARGE)`. Nothing is read from any file.
- **Not masked** (spec Decision 34). The sample carries the session's values as the history holds
  them, a token in a tool input included: the chat already showed them to the owner in the same
  webview, and the hook must get the input it would get in a session. It goes no further than the
  panel and, after the native confirmation, the hook's standard input in the scratch folder; it is
  never logged.

## Interfaces

Copied verbatim from P8-T14 and Plan 8:

```rust
pub fn sample_sessions_with(deps: &ConfigDeps<'_>, hook_id: &str)
    -> Result<Vec<SampleSession>, String>;
pub fn session_sample_with(deps: &ConfigDeps<'_>,
    history: &dyn Fn(&str) -> Result<Vec<Value>, String>, hook_id: &str, session_key: &str)
    -> Result<SessionSample, String>;
pub struct SampleSession { pub key: String, pub label: String }          // config/types.rs
pub struct SessionSample { pub sample: String, pub note: Option<String> } // config/types.rs
pub fn hook_sample(deps: &ConfigDeps<'_>, hook_id: &str) -> Result<String, String>; // Plan 8
pub fn reached(written: &Written, live: &[LiveSession]) -> Vec<String>;              // Plan 8
pub struct Written { pub level: Level, pub folder: Option<PathBuf>, pub kind: ItemKind,
    pub categories: Vec<Category> }
pub struct LiveSession { pub key: String, pub cwd: String, pub resume_id: Option<String>,
    pub agent_session_id: Option<String>, pub profile_id: Option<String>,
    pub permission_mode: Option<String>, pub state: String, pub agent_id: Option<String>,
    pub model: Option<String> }
impl AgentHost { pub fn history(&self, key: &str) -> Result<Vec<Value>, String>; }  // the command
```

The command `config_hook_session_sample` passes `|key| agent.history(key)` over the managed
`AgentState` (P8-T14 wires it in frozen `config/mod.rs`); tests pass a closure over
`fixtures/config/history/`.

## Tests

- `sessions_listed_by_reach`: a user-level hook lists every default-agent session; a project-level
  one only the session in its folder; an ACP session is never listed.
- `managed_off_and_plugin_hooks_list_none`.
- `tool_samples_take_the_newest_matching_call`: a history with `Bash`, `Read`, `Bash` calls and a
  matcher `Read` takes the `Read` call; `Bash|Read` the last `Bash`; the fields equal E6's
  recorded hook input for that turn, but for the scratch paths and the fields history lacks.
- `pattern_matchers_take_the_newest_call_and_say_so`: `Bash(.*)` takes the newest call and its
  `note` is `TEXT_SAMPLE_PATTERN`; a plain matcher's is `None`.
- `prompt_samples_take_the_newest_prompt`, `stop_samples_take_the_newest_answer`.
- `fixture_turns_give_the_agents_inputs`: for each `fixtures/config/history/<case>.json`, the
  sample built from its `history` for each event of its `inputs` equals that input in every field
  but `cwd`, `transcript_path`, `agent_transcript_path` and the four the history lacks
  (`prompt_id`, `duration_ms`, `is_interrupt`, `permission_suggestions`), and an `Agent` call's
  `tool_response`, which is the result's text.
- `other_events_keep_the_recorded_sample`: `PreCompact` answers `TEXT_NO_SAMPLE`.
- `samples_keep_scratch_paths`: `cwd` and `transcript_path` name `<scratch>` whatever the session's
  folder.
- `session_samples_are_capped`: a tool input making the sample `MAX_SAMPLE_BYTES` passes, one byte
  more answers `TEXT_SAMPLE_TOO_LARGE`.
- `history_read_is_capped`: a match older than the newest `MAX_SAMPLE_HISTORY` entries is not
  found; one at the edge is.
- `no_matching_entry_says_so`, `unknown_session_is_refused`.
- `session_samples_keep_the_history_values`: a made-up token in a tool input reaches the sample as
  the history holds it (not `•••`), and no log line captured during the call holds it.

## Steps

- [ ] Test author (blind): the tests above, from this file, the spec and the fixtures.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commits `test(P8-T18): …` and `feat(P8-T18): …`; review; set this task `done`.
