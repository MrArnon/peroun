---
id: P3-S2
title: "Composer and checkpoints probe"
plan: plan-3c-composer-and-sessions
status: done
depends_on: []
test_commit: null
feat_commit: f2b41b9d032ba6f5b64825d11186e8660bcca034
---

# P3-S2: Composer and checkpoints probe

Lane 0. Plan: `docs/plans/plan-3c-composer-and-sessions.md`. The Agent SDK's types say what it
accepts, not how the installed agent CLI behaves with image blocks, message ids, checkpoints across
a resume, fork points and task frames. This probe records it, so Plan 3c's tests can be written
blind. It may run while Plan 3b is in flight: it touches only its own files.

**Files:** `docs/spikes/s5-composer-probe.md`; `fixtures/sdk/**` (synthetic frames and results);
`app/src-tauri/tests/e2e/fake-model-service.mjs` (kept for P3-T38); throwaway scripts under
`spike/p3c/` (ignored by git); with the rulings, the spec's "Amendments from P3-S2", the plan and
the "Shapes" sections of P3-T20 to P3-T24 and P3-T29.

## Rules

1. Never run the agent CLI against the user's real configuration. Every run sets the agent's
   config-folder variable to a new empty temporary folder, `HOME` (`USERPROFILE` on Windows) to a
   scratch folder, and the working folder to a scratch git repository, as
   `app/src-tauri/tests/e2e_extensions.rs` does. Delete them afterwards.
2. No model is called. A local **fake model service** (`fake-model-service.mjs`, Node, no
   dependencies) listens on `127.0.0.1:<port>` and answers the model API's streaming messages
   endpoint from a script: per request it reads the last user turn and replies with server-sent
   events for text, a `tool_use` (Write, Edit, Bash with or without `run_in_background`, or a
   subagent call) or an error, and records each request body to a JSON lines file. The session
   reaches it through the agent's base-address and key variables, set in the SDK's `env` option to
   `http://127.0.0.1:<port>` and `fake-key-1234`, with the non-essential traffic flag set, and
   `HTTPS_PROXY`/`HTTP_PROXY` pointing at a local proxy that refuses and records every connection.
3. The probe runs through the Agent SDK copy in `node_modules` (the sidecar's), with
   `pathToClaudeCodeExecutable` from `peroun_paths::find_claude`, `settingSources` empty, and a
   `canUseTool` that allows everything inside the scratch repository.
4. Synthetic content only: a 1×1 PNG and a 2×2 JPEG made by the script, text files `alpha.txt`
   and `notes/beta.md`, a folder `dir with space/`. Fixtures are rewritten by hand with the
   recorded shapes and invented ids.
5. Record the CLI, SDK and Node versions. Managed settings, if any, are noted as present, never
   copied.

## Checklist

Each line is a row in the results table: check, result, evidence.

- [x] K1 **Image blocks.** A user message whose content is `[{type:"image", source:{type:"base64",
  media_type:"image/png", data}}, {type:"text", text}]`: the fake service's request holds the
  image block unchanged and before the text. The same with JPEG, GIF and WebP. A 6 MB PNG: does the
  CLI refuse it, resize it or send it (record which, and any error frame).
- [x] K2 **Message ids.** A user message with `uuid` set: the same id is the user entry's `uuid` in
  `getSessionMessages()` and in the transcript file; which frames carry `user_message_uuid`; a
  second message with the same `uuid` (what happens).
- [x] K3 **Checkpoints.** With `enableFileCheckpointing: true`: turn 1 writes `alpha.txt` (Write),
  turn 2 edits it and writes `notes/beta.md`. `rewindFiles(uuid2, { dryRun: true })`: the exact
  result shape (paths absolute or relative, counts); the real rewind restores both; an unknown id
  and an id of turn 3 that made no edits; the error text shapes. After `close()` and a new `query`
  with `resume`: does `rewindFiles(uuid1)` still work.
- [x] K4 **Fork points.** With the ids of K3: `getSessionMessages()` order and fields;
  `forkSession(id, { dir, upToMessageId })` with the entry just before user message 2 → resume the
  fork and send a message: the fake service's request ends before message 2's text. Fork while
  the source query is still open. Fork at the entry before the first user message, and with no
  `upToMessageId` before message 1 (what is allowed). Does the fork carry the checkpoints (the SDK
  says no).
- [x] K5 **Queued input.** A second user message pushed while turn 1 streams slowly (the fake
  service delays 3 s): folded into the running turn or run after it; with `priority: "later"`.
  Peroun holds its queue in the window either way; this row only informs the spec.
- [x] K6 **Mentions.** Text `see @alpha.txt` and `see @"dir with space/gamma.txt"`: does the request
  carry the file's content (expanded by the CLI) or only the text; which quoting of a path with
  spaces the CLI resolves.
- [x] K7 **Task frames.** A Bash `tool_use` with `run_in_background: true` running `sleep 30`; a
  foreground `sleep 20` then `backgroundTasks()` and `backgroundTasks(toolUseId)`; `stopTask(id)` on
  the background one; a subagent call. Record every `task_started`, `task_progress`,
  `task_updated` and `task_notification` frame, and the answers of `backgroundTasks`.
- [x] K8 **Network.** Across K1 to K7 the refusing proxy saw no connection; list anything it saw.

## Output

- `docs/spikes/s5-composer-probe.md`: the table, findings, and a ruling per open point:
  - K1: the limits Peroun keeps (decision 11 stands or changes);
  - K2: how the core forms and checks ids;
  - K3: whether rewind is offered after a restart;
  - K4: which entry `session/fork` passes as `upToMessageId`, and what forking the first message
    does;
  - K6: the mention syntax the picker inserts for paths with spaces, and whether attached files
    stay mentions;
  - K7: the `task` event mapping, including which frame gives `kind` and `backgrounded`.
- `fixtures/sdk/`: `tasks/*.json` (one frame per file, synthetic ids), `rewind/*.json` (dry run,
  real run, refusals), `messages/session-messages.json` (a `getSessionMessages` answer), each
  rewritten by hand; `fixtures/sdk/EXPECTED.md` with what each should map to.
- `app/src-tauri/tests/e2e/fake-model-service.mjs`, tidy enough for P3-T38 to reuse.
- Amendments to the spec, the plan and the task files the rulings touch, committed with the spike
  as `docs(P3-S2): …`, before P3-T19 starts.

## Outcome

Ready to mark done (2026-12-25): every row ran against agent CLI 2.1.358 and SDK 0.3.353 with the
fake model service and no connection through the refusing proxy. Results, rulings and findings:
`docs/spikes/s5-composer-probe.md`; fixtures and their mapping: `fixtures/sdk/` and
`fixtures/sdk/EXPECTED.md`; amendments: the spec's "Amendments from P3-S2", the plan, and P3-T20
to P3-T24, P3-T29, P3-T31 and P3-T38.
