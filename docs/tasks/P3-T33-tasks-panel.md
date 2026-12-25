---
id: P3-T33
title: "Tasks panel"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T32]
test_commit: 777fb51e2514006a65f78781abf45f2561709c5e
feat_commit: 79e99ab212eb5ee7c72205d3816c11d2596a9561
---

# P3-T33: Tasks panel

Lane F, third. A session's background commands and subagents show in a strip above the message
box and a lazy panel, with Stop and Move to background.

## Files

- Modify: `app/ui/src/chat/reducer.ts`, `app/ui/src/chat/ChatView.tsx`,
  `app/ui/src/chat/chat-extras.css`
- Create: `app/ui/src/chat/TasksStrip.tsx`, `app/ui/src/chat/TasksSlot.tsx`,
  `app/ui/src/chat/tasks/{TasksPanel.tsx,format.ts,tasks.css}`,
  `app/ui/lazy-chunks.d/TasksPanel.json` (`{ "kb": 6 }`)
- Tests: `app/ui/tests/tasks/tasks-state.test.ts`, `app/ui/tests/tasks/tasks-panel.test.tsx`
- Changelog: `changelog.d/tasks-panel.added.md`

## Behaviour

- **State:** a `task` event puts its `task` in `state.tasks[task.taskId]`, replacing the earlier
  record. A new action `{ kind: "clearFinishedTasks" }` removes every task whose status is
  `completed`, `failed`, `stopped` or `killed`. Active means `pending`, `running` or `paused`.
- **Strip:** when the session has tasks, a disclosure button above the queue and the message box
  (`aria-expanded`, `aria-controls` the panel) with the tasks glyph: "1 task running", "3 tasks
  running" while any is active, else "1 task finished", "2 tasks finished". It starts collapsed and
  remembers its state per session for the window's life.
- **Panel** (lazy chunk `TasksPanel`, loaded when first expanded): a list "Tasks", newest first.
  Each row:
  - a status icon and word: Waiting (`pending`), Running, Paused, Finished (`completed`), Failed,
    Stopped (`stopped`, `killed`); the running icon spins only without reduced motion;
  - the description, or "Untitled task";
  - "Shell command", "Subagent: <type>", "Subagent" or "Task" for `kind` and `subagentType`;
  - when known: elapsed ("45 s", "1 min 20 s", "2 h 5 min"), tokens ("950 tokens",
    "12.3k tokens"), tool uses ("1 tool use", "4 tool uses");
  - the summary when it ended, as text, at most four lines with the rest behind "Show more";
  - "Stop" for an active task (`agentStopTask(key, taskId)`) and "Move to background" for a
    running one that is not `backgrounded` and has a `toolUseId`
    (`agentBackgroundTasks(key, toolUseId)`). Each button names its task in its description.
- "Clear finished" at the end of the list when any task has ended.
- A rejected Stop says "Could not stop the task."; a rejected or `false` Move says "Could not move
  it to the background." in the panel's polite status line.
- Text renders as text. Initial JS grows by at most 0.3 KiB; `TasksPanel` stays within 6 KiB.

## Interfaces

```ts
// app/ui/src/chat/tasks/format.ts
export function elapsed(ms: number): string;
export function tokens(n: number): string;
export function toolUses(n: number): string;
export function statusWord(s: TaskStatus): string;
export function kindLine(t: TaskInfo): string;
export const isActive: (s: TaskStatus) => boolean;
// ChatAction gains { kind: "clearFinishedTasks" }
// TasksSlot.tsx: export function TasksSlot(props: { sessionKey: string; tasks: TaskInfo[];
//   onClearFinished: () => void }): JSX.Element | null
```

## Tests

`app/ui/tests/tasks/tasks-state.test.ts`:

- `task_events_merge_by_id`: two events for `t1`, one for `t2` → two records, `t1` the later.
- `clear_finished_keeps_active`: `pending`, `running`, `paused`, `completed`, `failed`, `stopped`,
  `killed` → after `clearFinishedTasks` the first three remain.
- `format_helpers`: `elapsed(45_000)` "45 s", `(80_000)` "1 min 20 s", `(7_500_000)` "2 h 5 min";
  `tokens(950)` "950 tokens", `(12_345)` "12.3k tokens"; `toolUses(1)` "1 tool use", `(4)` "4 tool
  uses"; `kindLine` for a shell task, a subagent with and without a type, and `other`.

`app/ui/tests/tasks/tasks-panel.test.tsx`, through `ChatView` with `agentStopTask` and
`agentBackgroundTasks` mocked:

- `strip_counts_tasks`: one running and one completed → "1 task running"; after the running one
  completes → "2 tasks finished"; no tasks → no strip.
- `strip_discloses_the_panel`: the strip has `aria-expanded="false"`; pressing it loads the panel
  (found after the lazy load) and sets `true`.
- `rows_show_status_kind_and_numbers`: a subagent row shows "Running", "Subagent: reviewer",
  "1 min 20 s", "12.3k tokens", "4 tool uses".
- `stop_and_background`: "Stop" → `agentStopTask("s-1", "t1")`; "Move to background" →
  `agentBackgroundTasks("s-1", "tu1")`; a backgrounded or finished task has no Move button.
- `failures_are_said`: a rejected Stop → "Could not stop the task."; `false` from Move → "Could not
  move it to the background."
- `clear_finished`: "Clear finished" leaves only active rows.
- `long_summary_is_folded`: a ten-line summary shows four lines and "Show more".
- `task_text_is_inert`: a description `<img src=x>` shows as text, no `img`.
- `panel_is_lazy`: `ChatView.tsx` and `TasksStrip.tsx` do not import `tasks/TasksPanel`
  statically (read as text).

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace app/ui test:run -- tests/tasks`; they fail. Commit
  `test(P3-T33): …`.
- [ ] The reducer; `format.ts`; the strip, the slot and the panel; the budget file.
- [ ] The tests pass, and the other chat tests; `npm run --workspace app/ui typecheck`;
  `cargo xtask check` (record the initial size and the chunk's).
- [ ] Changelog fragment ("A tasks panel shows a session's background commands and subagents, with
  Stop and Move to background.") and `feat(P3-T33): …`.
