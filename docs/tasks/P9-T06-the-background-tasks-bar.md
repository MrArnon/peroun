---
id: P9-T06
title: "The background tasks bar"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T05]
test_commit: 6777617ca8d2cac3fc007a9552fb78c1009bb23e
feat_commit: 095c64862e74f1fb1e07726dd7fdc4f4e3c5c8ab
---

# P9-T06: The background tasks bar

Lane B, after P9-T05. Spec: Goal 8, Research R8, Design 15, Decisions 18 and 19. The owner asked for
a bar of a session's background tasks and running agents. Peroun has a strip and a panel (Plan 3c);
this task grows the strip into that bar, knows the agent's workflow and monitor tasks, and stops
counting housekeeping tasks.

## Files

- Modify: `sidecar/src/claude/{tasks,map}.ts` (`map.ts` keeps the names of the tool calls it maps
  by id and hands them to `applyTaskFrame`), `app/ui/src/chat/{TasksSlot,TasksStrip}.tsx`,
  `app/ui/src/chat/tasks/**`
- Create: `app/ui/src/chat/tasks/TasksBar.tsx`
- Create tests: `sidecar/tests/task-kinds.test.ts`, `app/ui/tests/p9-tasks/**`
- Changelog: `changelog.d/tasks-bar.added.md`

## Behaviour

### Sidecar

- `task_type` `local_agent` → `subagent`; `local_bash` → `monitor` when the frame's `tool_use_id`
  names a `Monitor` tool call the session's messages carried, else `shell` (as today);
  `local_workflow` → `workflow` with `workflowName` from `workflow_name` (cleaned, at most
  `MAX_NAME` characters); `mcp_task` → `monitor`; every other type → `other` with `typeWord` the
  raw type (cleaned, at most `MAX_NAME`). P9-S1 E3: a command monitor's frames say `local_bash`,
  and only its tool call tells it from a shell; `map.ts` keeps at most `MAX_TASKS` tool names by
  id. A monitor whose call the sidecar never saw (a resumed session) shows as a shell.
- Subagents (spec Decision 50, as P9-S1 E3 ruled): the agent sends `local_agent` frames for every
  subagent call, with or without its background flag, so each shows in the bar; a subagent
  registered in the foreground (`is_backgrounded: false`, documented) shows too. A foreground
  shell command sends no frames and stays a tool row.
- `ambient` from the frame's `ambient` (and `true` for `skip_transcript` tasks), `parentTaskId` from
  `parent_task_id` when it passes `isTaskId`.

### The bar

- `TasksSlot` renders today's strip until the tasks chunk has loaded, and loads it as soon as a
  task that is not ambient exists (not on the first expand only).
- In the chunk, `TasksBar` replaces the strip: a row above the queue and the message box with a
  spinner while anything runs, up to `TASK_CHIPS_MAX` (3) chips for running tasks, newest first,
  "+N more" when there are more, then "N finished" when any finished, and a chevron button that
  opens and closes the panel (`aria-expanded`, `aria-controls`, as the strip's button).
- A chip reads `<kind>: <name> · <time>`: "Subagent: <type>", "Shell: <description>",
  "Workflow: <name>", "Monitor: <description>", "Task: <type word>"; the name is cut with an
  ellipsis, the whole in its tooltip and accessible name. A chip is a button that opens the panel
  and scrolls to and focuses that task's row.
- Times tick once a second while the bar is visible: the task's reported `durationMs` plus the
  time since that report, or the time since Peroun first saw the task.
- Ambient tasks count nowhere in the bar and show in the panel under "Housekeeping", after the
  others.
- The bar uses the app's tokens in both themes, wraps never (chips shrink), and is reachable by
  keyboard in its order.

### The panel

Rows gain the workflow and monitor kinds and their names (`kindLine`); everything else as today.

## Interfaces

```ts
// agent-types.ts (P9-T02)
type TaskKind = "shell" | "subagent" | "workflow" | "monitor" | "other";
type TaskInfo = { taskId: string; status: TaskStatus; description: string; kind: TaskKind;
  subagentType: string | null; toolUseId: string | null; backgrounded: boolean;
  lastToolName: string | null; summary: string | null; tokens: number | null;
  toolUses: number | null; durationMs: number | null; typeWord: string | null;
  workflowName: string | null; ambient: boolean; parentTaskId: string | null };
// app/ui/src/releaseLimits.ts
export const TASK_CHIPS_MAX = 3;
// app/ui/src/chat/tasks/TasksBar.tsx
export function TasksBar(props: { sessionKey: string; tasks: TaskInfo[]; expanded: boolean;
  onToggle: () => void; onOpenAt: (taskId: string) => void; now?: () => number }): JSX.Element;
```

Fixture: `fixtures/release-1-0/task-frames.json` (P9-S1 E3): per case the frames, the tool calls by
id (`toolCalls`, which the sidecar test feeds as the assistant messages before the frames) and
whether they were observed or documented; the `subagent_type` of a subagent comes only in
`background_tasks_changed`, and no observed frame carries `ambient` or `parent_task_id`.

## Tests

- `workflow_and_monitor_tasks_have_their_kind`: the fixture's workflow frame maps to `workflow` with
  its name, the monitor frame to `monitor`.
- `ambient_tasks_do_not_count`: an ambient task is not in the bar's count or chips and shows in the
  panel under "Housekeeping".
- `unknown_types_keep_their_word`: a frame with `task_type: "future_kind"` maps to `other` with that
  word, and the chip reads "Task: future_kind".
- `bar_shows_running_chips_newest_first`: three running tasks show in reverse start order.
- `chips_are_capped`: three chips for three tasks; three and "+1 more" for four.
- `a_chip_opens_the_panel_at_its_task`: clicking the second chip expands the panel and focuses its
  row.
- `times_tick_from_the_reported_duration`: with an injected clock, a task reported at 30 s shows
  "31 s" one second later; a task without a duration counts from when it was first seen.
- `finished_count_and_clear`: two finished show "2 finished"; "Clear finished" in the panel removes
  them and the bar's count.
- `the_strip_shows_until_the_chunk_loads`: with the chunk's import held, the strip's text shows;
  after it resolves the bar does.

## Steps

- [x] Test author: the tests above; commit `test(P9-T06)`.
- [x] Implementer until green; `cargo xtask check`; `feat(P9-T06)`.
- [x] Reviewer: spec compliance, the test diff empty, the gate, the `TasksPanel` budget.
