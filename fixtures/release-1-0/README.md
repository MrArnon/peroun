# Release 1.0 fixtures

Synthetic files for Plan 9's tests, made by `make-fixtures.mjs` from literals (`node
fixtures/release-1-0/make-fixtures.mjs` writes every file again). The literals are P9-S1's records
of the installed agent (`docs/spikes/s12-release-1-0-probe.md`, E1 to E3), run in temporary homes
against a fake model service, with every text, id, path, time and model name made synthetic: the
plugin `demo-tools`, the descriptions "Sample built-in command N", the session id
`00000000-0000-4000-8000-000000000000`, the output files `/tmp/sample/tasks/<id>.output`, the
models `sample-model-a` to `sample-model-c`. Nothing here comes from a real session, account or
configuration. Every lane reads these files and never edits them.

| Path | What it is |
| --- | --- |
| `commands.json` | 22 of the 46 entries the agent's `supportedCommands` answered with the plugin `demo-tools` installed, in the agent's order: built-ins bare (`compact`, `clear`, `code-review` with its alias `review`), the plugin's command `demo-tools:draft-notes` and skill `demo-tools:tidy` (alias `tidy`), descriptions starting "(demo-tools) ", and one internal name starting with `__`; the fields as the agent gave them (`name`, `description`, `argumentHint`, and on some `aliases`, `builtin`, `menuDescription`, `hostLineRunsOwn`) |
| `task-frames.json` | per case, the call that started it, the tool calls by id (`toolCalls`), whether the frames were `observed`, `documented` (the library's `sdk.d.ts` fields, not seen in the runs) or `made up`, and every frame in order: a background shell, a foreground shell (no frames), a background subagent, a subagent without the background flag (run in the background by the agent), a command monitor (`local_bash`, told apart by its `Monitor` call), a workflow (`local_workflow`, `workflow_name`, `task_progress`); documented: an ambient task, a shell with `parent_task_id`, an `mcp_task` with a status line, a subagent registered in the foreground and moved to the background; made up: an unknown type |
| `start-timings.json` | E1's table: per case the start hook and tool server, the steps, when each call was asked and answered (ms from `query()`), when the prompt went in, the hook ended, the init frame came (with its mode and model) and the turn ended, the first request's model and effort, and the frames seen before the prompt |

`biome.json` keeps the formatter off the generated JSON, whose shapes are the point.
