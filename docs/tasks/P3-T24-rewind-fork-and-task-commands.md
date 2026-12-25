---
id: P3-T24
title: "Rewind, fork and task commands"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T23]
test_commit: 045ac1ab1f3fdf8419d8d48baac846ef61a14c9e
feat_commit: 78f844a11e9c43b4969a54242dcb6b388b651e4b
---

# P3-T24: Rewind, fork and task commands

Lane B, second. The core rewinds files only after a native confirmation that lists its own dry
run, forks a session and starts the fork, and passes task stop and background calls on.

## Files

- Modify: `app/src-tauri/src/agent/host.rs`, `app/src-tauri/src/agent/answers.rs`,
  `app/src-tauri/src/ipc.rs`, `app/src-tauri/src/extensions/consent.rs` (one new request kind),
  `app/src-tauri/tests/fake-sidecar.mjs`
- Create: `app/src-tauri/src/agent/rewind.rs`
- Tests: `app/src-tauri/tests/agent_rewind.rs`, `app/src-tauri/tests/agent_fork.rs`,
  `app/src-tauri/tests/agent_tasks.rs`
- Changelog: none (P3-T32 and P3-T33 describe the features)

## Shapes

From P3-S2 K3 and K4 (`docs/spikes/s5-composer-probe.md`):

- A dry run lists absolute canonical paths (`/private/var/…` on macOS for a folder opened as
  `/var/…`), files created after the message included (the rewind deletes them); with nothing to
  change it answers `canRewind: true` and no files.
- Checkpoints survive a restart: after `close()` and a start with `resume_id`, the agent rewinds
  to messages sent before the restart, whose ids this live session's history does not hold.
- A fork's entries get new ids and the fork has no checkpoints.
- The agent starts a turn by itself when a background command or subagent ends: an `init` frame
  (the sidecar's `ready` event) arrives while the session is `ready`, then the turn's events and a
  `result` (the `turnEnd` event) with no message id. Every turn, prompted or not, begins with an
  `init`.

## Behaviour

### When a message can be rewound or forked

- The session exists and its state is `ready` (idle). `running` or `waiting` → `Unavailable`
  "Stop the agent first"; `closed` → "Restart the session first"; `starting` → "The session has
  not started yet".
- The id is the `uuid` of a `userPrompt` in this session's history; else `Unavailable` "This
  message cannot be rewound" (or "…forked"). A session started with `resume_id` also passes any
  message id (P3-T23's form) on to the agent, whose dry run and saved conversation decide, so the
  messages of the session before a restart can be rewound and forked.

### Rewind files

1. Dry run: `session/rewindFiles { uuid, dryRun: true }`. `canRewind: false` → `Unavailable`
   with the result's `error`, or "The agent cannot rewind these files" when it has none. No files
   → `Unavailable` "No files changed since this message", and no consent is asked.
2. Consent: `ConsentRequest::RewindFiles { files, insertions, deletions }` with the dry run's
   files, each shown relative to the session's folder (with `/`) when inside it, both made
   canonical first, cleaned with `clean_line(…, 300)`. Title "Rewind files?", button "Rewind", body:

   ```text
   Files go back to how they were before this message. 3 files will change (+12 −40):
   src/alpha.ts
   notes/beta.md
   /elsewhere/gamma.txt
   Files created after it are deleted. The conversation stays as it is.
   ```

   One file says "1 file will change"; after 15 paths a line "and N more". Declined → `Cancelled`.
3. Real run: `session/rewindFiles { uuid, dryRun: false }`; `canRewind: false` → `Unavailable`
   with its reason; else `Rewound { files_changed, insertions, deletions, skipped }`, and the core
   records and emits a `notice` "Files rewound: 3 files" (plus " 2 files were left as they are."
   when `skipped` > 0) in the session.

### Fork

- `fork(key, uuid, rewind, …)`: when `rewind`, the rewind flow runs first; `Cancelled` or
  `Unavailable` there ends the fork with the same answer and no fork call, except "No files
  changed since this message", after which the fork goes on with `rewound: null`. Then `session/fork
  { uuid }` gives the new session id or `null`.
- The fork starts like `agent_start`: the same folder and profile, `resume_id` the fork's id (none
  when `null`, so a fresh session starts), `init_git` false, and the mode by the restart rule:
  when the session was started without a mode, none; else the newest mode the agent reported in
  history (`ready.permissionMode`, `modeChanged.mode`) when it is a mode Peroun may send, else the
  started mode. `bypassPermissions` is never sent.
- The answer is `Forked { session, rewound }` with the new `LiveSession` and the rewind's answer
  when one ran.

### Turns the agent starts

- A `ready` event while the session is `ready` and already has its agent session id marks a turn
  the agent started by itself: the state becomes `running` until its `turnEnd`, so rewind, fork and
  the window's queue wait for it as for any turn.

### Tasks

- `stop_task(key, task_id)` → `session/stopTask`; `background_tasks(key, tool_use_id)` →
  `session/backgroundTasks`, answering its `moved`. A task or tool use id that is empty, longer
  than 200 characters or holds a control character is refused before the sidecar.
- In history, a `task` event replaces any earlier `task` event with the same `task.taskId`.

## Interfaces

```rust
// extensions/consent.rs: ConsentRequest gains
RewindFiles { files: Vec<String>, insertions: u64, deletions: u64 },

// agent/rewind.rs
pub const SHOWN_FILES: usize = 15;
pub fn rewind_body(files: &[String], insertions: u64, deletions: u64) -> String;
pub fn shown_path(cwd: &std::path::Path, path: &str) -> String;
pub fn fork_mode(history: &[serde_json::Value], started: Option<&str>) -> Option<String>;

// agent/host.rs
impl AgentHost {
    pub fn rewind_files(&self, key: &str, uuid: &str, consent: &dyn Consent)
        -> Result<RewindAnswer, String>;
    pub fn fork(&self, key: &str, uuid: &str, rewind: bool, consent: &dyn Consent,
        claude: &std::path::Path, settings: Option<serde_json::Value>) -> Result<ForkAnswer, String>;
    pub fn stop_task(&self, key: &str, task_id: &str) -> Result<(), String>;
    pub fn background_tasks(&self, key: &str, tool_use_id: Option<&str>) -> Result<bool, String>;
}
```

The IPC commands of P3-T19 call these with `DialogConsent` on a blocking thread (never the main
thread, as the consent dialog requires), and `agent_fork` passes the profile settings exactly as
`agent_start` builds them.

## Tests

The fake sidecar gains `session/rewindFiles` (a dry run answers two files, one inside the session's
folder and one outside, `+12 −40`; `FAKE_REWIND` set to `refuse` answers `canRewind: false` with
`error` "\u001b[31mno checkpoint"; `many` answers 40 files; `empty` answers no files),
`session/fork` (answers
`FAKE_FORK_ID` or a fixed synthetic id, `null` when it is `none`), `session/stopTask` and
`session/backgroundTasks`, each echoed as a notice `call <json>`, and turns that end with `wait`
keep the session running for 300 ms; a prompt `self-turn` ends its turn, then emits `ready` and,
300 ms later, `turnEnd`, as an agent-started turn does. A recording fake `Consent` answers as
told and keeps the requests.

`app/src-tauri/tests/agent_rewind.rs`:

- `cancel_rewinds_nothing`: consent declines → `Cancelled`; the fake saw only the dry run.
- `consent_lists_the_core_dry_run`: the request holds the fake's files, the inside one relative,
  and its counts; `rewind_body` matches the text above.
- `rewind_reports_and_records_a_notice`: consent grants → `Rewound` with the files; history and
  the emitted events hold the notice "Files rewound: 2 files".
- `skipped_files_are_said`: a real run with `skipped: 2` → the notice ends "2 files were left as
  they are."
- `rewind_needs_an_idle_open_session`: during a `wait` turn → "Stop the agent first"; after close
  → "Restart the session first"; no rewind call in either.
- `rewind_needs_a_message_of_this_session`: an id never prompted → "This message cannot be
  rewound"; no call.
- `resumed_session_rewinds_earlier_messages`: in a session started with a `resume_id`, an id not in
  its history reaches the dry run; a malformed one is refused before it.
- `paths_are_relative_to_the_canonical_folder`: the session started in a folder reached through a
  symlink, the dry run's path under the canonical folder → shown relative.
- `nothing_to_rewind_asks_nothing`: `FAKE_REWIND=empty` → `Unavailable` "No files changed since
  this message"; no consent asked.
- `dry_run_refusal_is_unavailable`: `FAKE_REWIND=refuse` → `Unavailable` with "no checkpoint"
  cleaned of ANSI; no consent asked.
- `long_file_lists_are_cut`: `FAKE_REWIND=many` → the body lists 15 paths and "and 25 more".

`app/src-tauri/tests/agent_fork.rs`:

- `fork_starts_a_resumed_session`: → `Forked`; the new session's `resume_id` is the fake's id, its
  folder and profile the original's; the fake saw `session/start` with that `resumeId`.
- `fork_of_the_first_message_starts_fresh`: `FAKE_FORK_ID=none` → a session without `resumeId`.
- `fork_never_widens_the_mode`: `fork_mode` cases: started `plan`, then `modeChanged` to
  `acceptEdits` → `acceptEdits`; started with none → `None`; a reported `bypassPermissions` or an
  unknown mode → the started mode; never `bypassPermissions`.
- `fork_and_rewind_cancel_forks_nothing`: `rewind: true`, consent declines → `Cancelled`, no
  `session/fork` and no new session.
- `fork_and_rewind_with_nothing_to_rewind_forks`: `rewind: true`, `FAKE_REWIND=empty` → `Forked`
  with `rewound: None`; no consent asked.
- `fork_needs_an_idle_session`: during a turn → `Unavailable` "Stop the agent first".

`app/src-tauri/tests/agent_tasks.rs`:

- `task_calls_pass_through`: `stop_task("t1")` and `background_tasks(Some("tu1"))` and
  `background_tasks(None)` → the fake's echoes hold those params; `background_tasks` answers the
  fake's `moved`.
- `bad_task_ids_are_refused`: empty, 201 characters, and `"a\nb"` → refused; no call.
- `agent_started_turn_is_running`: after a turn ends, the fake emits `ready` then, 300 ms later,
  `turnEnd` → the session's state is `running` in between and `ready` after; a rewind in between
  → "Stop the agent first".
- `task_events_replace_in_history`: three `task` events for `t1` and one for `t2` → history holds
  the last `t1` and the `t2`.

## Steps

- [ ] Write the tests above, and the fake sidecar's additions, in a sparse worktree without
  implementation sources.
- [ ] Run `cargo nextest run -p peroun --test agent_rewind --test agent_fork --test agent_tasks`;
  they fail. Commit `test(P3-T24): …`.
- [ ] `rewind.rs`; the consent kind and its text; the host's four methods; the history rule.
- [ ] The IPC commands with `DialogConsent` and the profile settings of `agent_start`.
- [ ] The tests pass; every existing `agent_*` and `ext_*` test still passes; `cargo xtask check`.
- [ ] `feat(P3-T24): …`.
