# SDK fixtures: what each maps to

Synthetic frames and answers in the shapes the agent CLI 2.1.358 and the Agent SDK 0.3.353 gave in
the probe P3-S2 (`docs/spikes/s5-composer-probe.md`). Every id, path, text and time is invented.
`uuid`, `session_id`, `run_id`, `written_at` and `output_file` are carried as the agent sends them
and never reach a `TaskInfo`.

## tasks/

One frame per file. Applied in the order below to one empty map, each frame gives the whole merged
`TaskInfo` that follows it (fields left out are as in the previous row of the same task; a new
record starts with `subagentType`, `lastToolName`, `summary`, `tokens`, `toolUses` and
`durationMs` all `null`).

| # | File | `task` event |
| --- | --- | --- |
| 1 | `shell-background-started.json` | `taskId: "bfix00001"`, `status: "running"`, `description: "Run sleep 30"`, `kind: "shell"`, `toolUseId: "toolu_fixture_0001"`, `backgrounded: true` |
| 2 | `shell-background-killed.json` | `status: "killed"` |
| 3 | `shell-background-stopped.json` | `status: "stopped"`, `summary: "Run sleep 30"`, `durationMs: 2046` |
| 4 | `shell-foreground-started.json` | `taskId: "bfix00002"`, `status: "running"`, `description: "Run sleep 20"`, `kind: "shell"`, `toolUseId: "toolu_fixture_0002"`, `backgrounded: false` |
| 5 | `shell-moved-to-background.json` | `backgrounded: true` |
| 6 | `shell-moved-completed-update.json` | `status: "completed"` |
| 7 | `shell-moved-completed.json` | `status: "completed"`, `summary: "Background command \"Run sleep 20\" completed (exit code 0)"`, `durationMs: 20041` |
| 8 | `shell-foreground-completed.json` | unknown task: `taskId: "bfix00003"`, `status: "completed"`, `description: ""`, `kind: "other"`, `toolUseId: "toolu_fixture_0003"`, `backgrounded: false`, `summary: "Run sleep 20"`, `durationMs: 20043` |
| 9 | `subagent-foreground-started.json` | `taskId: "afix000000000001"`, `status: "running"`, `description: "Review the notes"`, `kind: "subagent"`, `subagentType: "general-purpose"`, `toolUseId: "toolu_fixture_0004"`, `backgrounded: false` |
| 10 | `subagent-progress.json` | `lastToolName: "Bash"`, `tokens: 22`, `toolUses: 1`, `durationMs: 75`; `description` stays `"Review the notes"` |
| 11 | `subagent-moved-to-background.json` | `backgrounded: true` |
| 12 | `subagent-nested-shell-started.json` | a record of its own: `taskId: "bfix00004"`, `status: "running"`, `description: "List the notes folder"`, `kind: "shell"`, `toolUseId: "toolu_fixture_0005"`, `backgrounded: false` |
| 13 | `subagent-completed-update.json` | task `afix000000000001`: `status: "completed"` |
| 14 | `subagent-completed.json` | `status: "completed"`, `summary: "The notes hold one line."`, `tokens: 15`, `toolUses: 1`, `durationMs: 12122` |
| 15 | `subagent-background-started.json` | `taskId: "afix000000000002"`, `status: "running"`, `description: "Check the readme"`, `kind: "subagent"`, `subagentType: "general-purpose"`, `toolUseId: "toolu_fixture_0006"`, `backgrounded: true` |
| 16 | `background-tasks-changed.json` | no `task` event (`applyTaskFrame` answers `null`: no `task_id`); the map emits `{ kind: "other", type: "system/background_tasks_changed" }` |

Rules these rows follow (P3-T22 as amended by P3-S2):

- `kind` comes from `task_started.task_type`: `local_bash` is `"shell"`, `local_agent` is
  `"subagent"`, any other value or none is `"other"`; a `subagent_type` alone also makes it
  `"subagent"`. Later frames carry no `task_type` and keep the kind.
- `backgrounded` comes from `task_started.is_backgrounded`, then from `task_updated`'s
  `patch.is_backgrounded`.
- `task_progress.description` is the subagent's current step ("Running …"), so it does not
  replace the task's description.
- A shell's `task_notification` has a top-level `duration_ms` and no `usage`; it fills
  `durationMs`. When `usage` is present it wins.
- `task_updated` reports `killed` for a stopped task; the `task_notification` after it says
  `stopped`, which is the final status.

## rewind/

Answers of the query's `rewindFiles`. Paths are absolute and canonical, as the agent gives them
(on macOS `/private/var/…` for a folder opened as `/var/…`). Each maps through
`toRewindResult(raw, dryRun)`:

| File | `dryRun` | `RewindResult` |
| --- | --- | --- |
| `dry-run.json` (before message 2) | true | `canRewind: true`, `error: null`, `filesChanged: ["/tmp/peroun-fixture/repo/alpha.txt", "/tmp/peroun-fixture/repo/notes/beta.md"]`, `insertions: 1`, `deletions: 2`, `skipped: 0` |
| `dry-run-first-message.json` (before message 1) | true | the same two paths, `insertions: 0`, `deletions: 2`, `skipped: 0` |
| `dry-run-nothing-to-change.json` (a message after which nothing was edited) | true | `canRewind: true`, `error: null`, `filesChanged: []`, `insertions: 0`, `deletions: 0`, `skipped: 0` |
| `real-run.json` | false | `canRewind: true`, `error: null`, `filesChanged: []`, `insertions: 0`, `deletions: 0`, `skipped: 0` |
| `refused-no-checkpoint.json` (unknown id, a fork's inherited message, or a message folded into a running turn) | true | `canRewind: false`, `error: "No file checkpoint found for this message."`, `filesChanged: []`, `insertions: 0`, `deletions: 0`, `skipped: 0` |
| `thrown-no-checkpoint.json` | false | not an answer: `rewindFiles` rejects with an `Error` of this `thrown` text, so `session/rewindFiles` answers `BACKEND_ERROR` "Could not rewind files" |

The dry run counts lines: restoring `alpha.txt` from `alpha v2` to `alpha v1` is one insertion and
one deletion, and deleting `notes/beta.md` (created after the message) one more deletion. A real
run answers no file list; the core shows the dry run's.

## messages/

`session-messages.json` is a `getSessionMessages(id, { dir })` answer for a three-turn session:
message 1 writes `alpha.txt`, message 2 edits it and writes `notes/beta.md`, message 3 edits
nothing. Entries are user and assistant only, in conversation order; tool results are `user`
entries whose content holds a `tool_result` block.

| Prompt | Its `uuid` | Index | Entry just before it | `forkPoint(messages, uuid)` |
| --- | --- | --- | --- | --- |
| message 1 | `11111111-1111-4111-8111-111111111111` | 0 | none | `{ found: true, upTo: null }` |
| message 2 | `22222222-2222-4222-8222-222222222222` | 4 | the assistant text of turn 1, `e0000000-0000-4000-8000-000000000003` | `{ found: true, upTo: "e0000000-0000-4000-8000-000000000003" }` |
| message 3 | `33333333-3333-4333-8333-333333333333` | 10 | the assistant text of turn 2, `e0000000-0000-4000-8000-000000000008` | `{ found: true, upTo: "e0000000-0000-4000-8000-000000000008" }` |

`forkPoint` answers `{ found: false }` for an assistant entry's id
(`e0000000-0000-4000-8000-000000000001`), for a tool result's id
(`e0000000-0000-4000-8000-000000000002`) and for an id not in the list. `forkSession` with
`upToMessageId` keeps entries up to and including that one, under new ids; the fork has no file
checkpoints.
