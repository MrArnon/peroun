---
id: P3-T22
title: "Task events, stop and background"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T21]
test_commit: 4662f3c574352722d1163d5e1b0e3f15ba0b858d
feat_commit: 29a9f505f62e262e093f4f438cc506dc12ee8412
---

# P3-T22: Task events, stop and background

Lane A, third. The agent's task frames become one `task` event each; the sidecar can stop a task
and move foreground work to the background.

## Files

- Modify: `sidecar/src/claude/map.ts`, `sidecar/src/claude/backend.ts`, `sidecar/src/server.ts`
- Create: `sidecar/src/claude/tasks.ts`
- Tests: `sidecar/tests/tasks.test.ts`; fixtures read from `fixtures/sdk/tasks/` (P3-S2)
- Changelog: none (P3-T33 describes the feature)

## Shapes

From P3-S2 K7 (`docs/spikes/s5-composer-probe.md`; one frame per file in `fixtures/sdk/tasks/`,
mapped in `fixtures/sdk/EXPECTED.md`):

- `task_started` carries `task_type` (`local_bash` for a shell command, `local_agent` for a
  subagent, with `subagent_type`), `is_backgrounded`, `tool_use_id`, `description`; a subagent's
  own commands are tasks with `parent_task_id`. A foreground command's frame comes about 3 s after
  it starts; a background one's at once.
- `task_progress` came only for a subagent; its `description` is the current step ("Running …").
- `task_updated` carries `patch` with `status` (`killed` when stopped, `completed`) or
  `is_backgrounded: true` after a move.
- `task_notification` carries `status` (`stopped` after a stop), `summary`, and either `usage`
  (subagents) or a top-level `duration_ms` (shell commands).
- `background_tasks_changed` frames carry the set of background tasks; they stay `other`.
- `stopTask` resolves for an unknown id; `backgroundTasks()` with no id answers `true` even when
  nothing runs.

## Behaviour

- The map keeps the latest `TaskInfo` per `task_id` in `MapState.tasks` and emits
  `{ kind: "task", task }` with the whole merged record after each of the four frames. Before this
  task they mapped to `other`; they no longer do.
  - `task_started`: `status: "running"`; `description`; `kind` "subagent" when `task_type` is
    `local_agent` or `subagent_type` is set, "shell" when `task_type` is `local_bash`, else "other";
    `subagentType`; `toolUseId`; `backgrounded` from `is_backgrounded` (default false).
  - `task_progress`: `lastToolName`, `summary`, and `usage` → `tokens` (`total_tokens`),
    `toolUses` (`tool_uses`), `durationMs` (`duration_ms`); its `description` (the current step)
    does not replace the task's.
  - `task_updated`: the `patch` fields `status`, `description`, `is_backgrounded`, `error` (as
    `summary` when there is no summary).
  - `task_notification`: `status` (`completed`, `failed`, `stopped`), `summary`, `usage`, and a
    top-level `duration_ms` → `durationMs` when there is no `usage`.
  - A frame for an unknown `task_id` other than `task_started` starts a record with
    `description: ""` and `status` from the frame (`running` for progress).
  - Strings are cleaned with `cleanLine`: `description` 200 bytes, `summary` 2,000,
    `subagentType` and `lastToolName` 100; an unknown status keeps the previous one.
  - At most 200 tasks are kept per session; the oldest finished one is dropped first.
- `session/stopTask { sessionKey, taskId }` (`taskId` non-empty, at most 200 characters, no
  control characters) calls the query's `stopTask`; answers `{}`.
- `session/backgroundTasks { sessionKey, toolUseId? }` calls `backgroundTasks(toolUseId)`; answers
  `{ moved: <its boolean> }`.
- Missing SDK methods → `METHOD_NOT_FOUND`; SDK errors → `BACKEND_ERROR` "Could not stop the
  task" or "Could not move the work to the background", never SDK text.

## Interfaces

```ts
// sidecar/src/claude/tasks.ts
export const MAX_TASKS = 200;
export function applyTaskFrame(tasks: Map<string, TaskInfo>, frame: Record<string, unknown>):
  TaskInfo | null;     // null when the frame has no task_id
export function isTaskId(v: unknown): v is string;
// map.ts: MapState gains tasks: Map<string, TaskInfo>
```

## Tests

`sidecar/tests/tasks.test.ts`:

- `started_frame_becomes_a_running_task`: the fixture `task_started` of a shell command → one
  `task` event as `EXPECTED.md` says; no `other` event.
- `subagent_is_told_apart`: the subagent fixture → `kind: "subagent"`, `subagentType` set.
- `progress_and_notification_merge`: the subagent's started, progress and completed fixtures →
  three events; the last holds the summary, tokens, tool uses and `status: "completed"`, and the
  description stays the started frame's; the shell's stopped fixture after its started one →
  `durationMs` from `duration_ms`.
- `updated_patch_applies`: `task_updated` with `{ status: "killed", is_backgrounded: true }` →
  both applied; an unknown status keeps the previous one.
- `unknown_task_starts_a_record`: a progress frame first → a record with an empty description.
- `task_text_is_cleaned_and_bounded`: description with ANSI and U+202E and 5,000 characters,
  summary of 10,000 → within 200 and 2,000 bytes, cleaned.
- `oldest_finished_task_goes_first`: 201 tasks of which the first is completed → the first is
  dropped, all running ones kept.
- `stop_and_background_are_passed_on`: `stopTask("t1")` called; `backgroundTasks` with and without
  `toolUseId` → `{ moved }` from the fake.
- `task_params_are_checked`: empty, 201-character and newline task ids → `-32602`.
- `task_errors_hide_sdk_text`: the SDK methods throw → the fixed messages; absent → `-32601`.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace sidecar test:run -- tasks`; they fail. Commit `test(P3-T22): …`.
- [ ] `tasks.ts`; the map's system cases; the backend's two methods; the server's two methods.
- [ ] The tests pass, and every existing sidecar test still passes (the four frames were `other`
  before); `npm run --workspace sidecar typecheck`; `cargo xtask check --fast`.
- [ ] `feat(P3-T22): …`.
