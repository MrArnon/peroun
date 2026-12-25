# Spike S5: composer and checkpoints (P3-S2)

- Date: 2026-12-25
- CLI: `claude` 2.1.358 (native build, as the `init` frame reports it), found where
  `peroun_paths::find_claude` looks first (`~/.local/bin`). SDK:
  `@anthropic-ai/claude-agent-sdk` 0.3.353, the sidecar's copy in `node_modules`. Node.js 26.7.0.
- Scratch: every run started from `spike/p3c/run.mjs`, which made a new `mktemp` folder outside
  the home folder, refused to go on if it lay inside the real home or its agent config, and set up
  `home/`, `config/`, `tmp/` and a scratch git repository `repo/` (with `README.md`,
  `notes/` and `dir with space/gamma.txt`). The probe process itself ran with a clean environment:
  `HOME`, `CLAUDE_CONFIG_DIR`, `TMPDIR` and `CLAUDE_CODE_TMPDIR` in the scratch, a `PATH` of the
  system folders and Node's, and nothing else from the user's environment. So the SDK's own
  session functions (`getSessionMessages`, `forkSession`) also read only the scratch config.
  The scratch was deleted after each run.
- Sessions: `query()` with `pathToClaudeCodeExecutable`, `settingSources: []`, `cwd` the scratch
  repository, `includePartialMessages`, and a `canUseTool` that allows any tool whose path stays in
  the repository. The SDK's `env` option carried the scratch environment plus
  `ANTHROPIC_BASE_URL=http://127.0.0.1:<port>`, `ANTHROPIC_API_KEY=fake-key-1234`,
  `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1` and `DISABLE_AUTOUPDATER=1`.
- Model: no model was called. `app/src-tauri/tests/e2e/fake-model-service.mjs` answered the
  messages endpoint from directive lines in the prompt (text, Write, Edit, Read, Bash in the
  foreground or background, a subagent, a delay, an error) and logged every request body, with
  image data replaced by its length, SHA-256 and header size.
- Network: `HTTPS_PROXY` and `HTTP_PROXY` pointed at a local proxy that logs and refuses every
  connection; `NO_PROXY=127.0.0.1,localhost`.
- Content: synthetic only. Images were made by the scripts (PNG written directly, JPEG by `sips`
  from a PNG, 1×1 GIF and WebP from fixed bytes); text files hold invented lines.
- Managed settings: none present on this machine (`/Library/Application Support/ClaudeCode` and
  `/etc/claude-code` absent), so none were observed.
- Scripts (ignored by git): `spike/p3c/{run.mjs,lib.mjs,proxy.mjs,images.mjs,all.sh}` and one
  probe per row group, `k1.mjs`, `k1c.mjs`, `k2dup.mjs`, `k2resume.mjs`, `k234.mjs`, `k5.mjs`,
  `k6.mjs`, `k7.mjs`. The final run (`all.sh`) ran them all in parallel; each table row below
  is from it.

## Rulings

1. **K1, image limits: decision 11 stands.** The agent accepts far more than Peroun allows (a
   12 MB PNG was taken) and shrinks it itself, so Peroun's limits (PNG, JPEG, GIF, WebP; 5 MB and
   8000 px a side; 10 per message; 40 MB waiting) remain Peroun's own bounds on memory and IPC,
   not the agent's. The image block goes before the text, as P3-T20 builds it. Two consequences:
   the agent writes each image to its own temporary folder and keeps the data in its transcript
   (see finding 2), and an image it cannot decode is dropped with a text note while the turn
   still succeeds, so the core's sniffing stays the only refusal the user sees.
2. **K2, message ids: the webview makes a new lowercase v4 UUID for every send, and the core
   checks it.** The agent keeps the given `uuid` as the user entry's id in `getSessionMessages()`
   and in the transcript, and stamps it as `user_message_uuid` on the turn's first stream event, its
   first assistant message and its result. It checks nothing: it takes `not-a-uuid` and upper-case
   UUIDs as given. A second message with an id it has already seen is dropped without a word: no
   model request, no result, so a running indicator would wait forever. That holds after `close()`
   and `resume` too. So an id is never sent twice: a retry of a failed send, an edited queued
   message and a fork's draft each get a new one, and the core's per-session check (P3-T23) catches
   a reuse within a live session. Across a restart fresh random ids cannot meet the old ones, so
   the core needs no record of them.
3. **K3, rewind after a restart: offered.** File checkpoints survive `close()` and a new `query`
   with `resume`: `rewindFiles(uuid1)` worked there, both before and after a new turn, and
   restored the files. So "Restart the session first" on a closed session stays, and after the
   restart the actions work for the messages sent before it: a restart is a new live session whose
   history lacks their ids, so in a session started with `resume_id` the core passes any message
   id on and lets the agent's dry run and saved conversation decide (P3-T24).
4. **K3, a dry run with no files: a notice, not a dialog.** A message after which nothing was
   edited answers `canRewind: true` with an empty `filesChanged`. The core shows "No files changed
   since this message." and asks nothing; a fork with rewind then forks without rewinding.
5. **K3, rewind deletes files created after the message.** The dry run lists them among
   `filesChanged` (and counts their lines as deletions); the real run deletes them. The dialog says
   so.
6. **K3, paths are absolute and canonical.** `filesChanged` holds absolute paths after symlinks
   are resolved (`/private/var/…` for a folder opened as `/var/…`), so the core makes them
   relative to the canonical session folder, not to the folder as given.
7. **K4, fork point: the entry just before the user message.** `getSessionMessages()` gives user
   and assistant entries in conversation order (tool results are `user` entries holding a
   `tool_result` block); the entry before a prompt is the previous turn's last assistant entry.
   `forkSession(id, { dir, upToMessageId })` keeps entries up to and including that one, and the
   resumed fork's first request ended before message 2's text. Forking while the source query is
   open works. Only prompts count when the sidecar looks a message up: an entry with a `tool_result`
   block is not a message the user sent.
8. **K4, the first message: a fresh session, as the spec says.** There is no entry before it;
   `upToMessageId` set to message 1 keeps message 1 itself, and no `upToMessageId` copies the whole
   session. Neither is what "fork from here" means.
9. **K4, a fork has its own ids and no checkpoints.** Every entry of a fork gets a new uuid, and
   `rewindFiles` in a resumed fork answers "No file checkpoint found for this message." for the
   source's ids and the fork's own. So messages a fork inherited show no message actions; messages
   sent in the fork have them.
10. **K5, queued input: decision 1 stands.** A message pushed while a turn runs is folded into
    that turn at its next tool round (the agent appends "The user sent a new message while you
    were working:" and the text to the tool result), for the default priority and for `next`; it
    then gets no answer of its own and no file checkpoint, so it could not be rewound. With
    `priority: "later"`, or when the turn has no tool round left, it runs as its own turn after.
    Peroun keeps holding its queue in the window and sends only when the agent is idle.
11. **K6, mention syntax: `@path`, and `@"path"` for a path with whitespace.** The agent expands a
    mention into the file's content (a "Result of calling the Read tool" reminder) and a folder
    mention into its listing. Double quotes are the only quoting it resolves: single quotes,
    backslash escapes and a bare path with spaces stay text. Relative, `./` and absolute paths all
    resolve, and so does a mention on its own line after a blank line, so attached files stay
    mentions in the form P3-T23 writes. `@file#2-3` reads those lines. A mention of a missing file,
    or `a@b` inside a word, stays text.
12. **K7, the `task` event mapping.** `kind` comes from `task_started.task_type` (`local_bash` is
    a shell command, `local_agent` a subagent; `subagent_type` names its type); `backgrounded`
    from `task_started.is_backgrounded`, then `task_updated`'s `patch.is_backgrounded`. A stopped
    task reports `killed` in `task_updated` and `stopped` in `task_notification`. A shell
    notification has a top-level `duration_ms` and no `usage`. `task_progress` came only for a
    subagent; its `description` is the current step ("Running …"), not the task's name. A
    subagent's own commands are tasks of their own with `parent_task_id`.
13. **K7, Move to background: only with a tool use id, only after `task_started`.** A foreground
    command's `task_started` arrives about 3 s after the call starts. Before it,
    `backgroundTasks(toolUseId)` answers `false`; after it, `true`, a `task_updated` with
    `is_backgrounded: true` follows, and the turn ends about 1 s later. `backgroundTasks()` with no
    id answers `true` even when nothing runs, so its answer means nothing and the UI never calls
    it. "Move to background" shows only on a running, foreground task row, which exists only after
    `task_started`.
14. **K7, the agent starts turns by itself.** When a background command or subagent finishes, the
    agent runs a new turn on its own (an `init`, a `requesting` status, assistant text and a
    `result` with no `user_message_uuid`). Every turn starts with an `init` frame, which the
    sidecar maps to `ready`; today the core sets `running` only when it sends a prompt, so such a
    turn would look idle and the queue, rewind and fork would not wait. The core now marks a
    session `running` when `ready` arrives while it is `ready` with a known agent session id, until
    the turn's `turnEnd` (P3-T24).
15. **K7, stopping is not confirmed by the call.** `stopTask` resolves for an unknown id too; only
    the `task_updated` and `task_notification` frames say it stopped.

## Results

| # | Check | Result | Evidence |
| --- | --- | --- | --- |
| K1 | PNG 1×1 then text | sent unchanged, image before the text | blocks `[text, image/png, text, text]`: the agent's own reminder first (first turn only), then the image, the prompt, and a note `[Image: source: <agent temp>/images/1.png]`; same SHA-256 |
| K1 | JPEG 2×2, GIF 1×1, WebP 1×1 | sent unchanged | blocks `[image, text, text]`, same SHA-256, sizes 2×2, 1×1, 1×1 |
| K1 | PNG of noise, 100, 250 and 400 KB | sent unchanged | same length and type |
| K1 | PNG of noise, 600 KB to 12 MB (6.25 MB included) | re-encoded, not refused | sent as `image/jpeg` at the same pixel size, 185 KB to 680 KB of base64; turn `success`, no error frame |
| K1 | PNG 9000×4, 2000×2000 and 2400×2400 | scaled | 2000×1, 1932×1932, 1932×1932: at most 2000 px a side and about 3.7 megapixels |
| K1 | PNG 1999×1 | sent unchanged | |
| K1 | PNG bytes declared `image/jpeg` | corrected | sent as `image/png` |
| K1 | Random bytes as `image/png`; an SVG as `image/svg+xml` | image dropped | the block is replaced by the text "[Image could not be processed: Unable to resize image — image processing is unavailable and dimensions could not be read…"; turn `success` |
| K1 | Transcript and temporary files | data kept | the session's transcript held every image block with its data (2.9 MB for the eight images); each image was also written to `<CLAUDE_CODE_TMPDIR>/claude-<uid>/<folder>/<session>/images/<n>.<ext>` |
| K2 | `uuid` on the user message | kept | the same id is the user entry's `uuid` in `getSessionMessages()` and in the transcript file `projects/<folder>/<session>.jsonl` |
| K2 | Frames with `user_message_uuid` | three per turn | the turn's first `stream_event` (`message_start`), its first `assistant` message, and the `result` (also `user_message_uuids`); never `system` frames or tool results; absent on turns the agent starts itself |
| K2 | A second message with the same `uuid` | dropped silently | no model request and no result in 20 s; one entry with that id; the session went on taking other messages |
| K2 | The same `uuid` again after `close()` and `resume` | dropped silently | no model request, no result in 20 s |
| K2 | `uuid: "not-a-uuid"`; an upper-case UUID | accepted as given | turn `success`, stamped and stored unchanged |
| K3 | Turn 1 Write `alpha.txt`; turn 2 Edit it and Write `notes/beta.md`; turn 3 text only; `enableFileCheckpointing: true` | three turns `success` | files as written |
| K3 | `rewindFiles(uuid2, { dryRun: true })` | `{ canRewind: true, filesChanged: [<abs>/alpha.txt, <abs>/notes/beta.md], insertions: 1, deletions: 2 }` | absolute canonical paths; line counts; the new file is listed |
| K3 | `rewindFiles(uuid1, { dryRun: true })` | `{ canRewind: true, filesChanged: [both], insertions: 0, deletions: 2 }` | |
| K3 | Dry run for turn 3 (no edits after it) | `{ canRewind: true, filesChanged: [], insertions: 0, deletions: 0 }` | the real run answers `{ canRewind: true, skippedLinks: 0 }` and changes nothing |
| K3 | Dry run for an unknown id, and for `not-a-uuid` | `{ canRewind: false, error: "No file checkpoint found for this message." }` | |
| K3 | Real run for an unknown id | rejects | `Error: No file checkpoint found for this message.` |
| K3 | Real `rewindFiles(uuid2)` | `{ canRewind: true, skippedLinks: 0 }` | `alpha.txt` back to `alpha v1`, `notes/beta.md` deleted; a dry run for `uuid2` then lists nothing |
| K3 | `close()`, new `query` with `resume`, `rewindFiles(uuid1)` | works | dry run before any turn and after one: `[<abs>/alpha.txt]`, `deletions: 1`; real run deleted `alpha.txt`; same session id |
| K4 | `getSessionMessages(id, { dir })` | 12 entries, user and assistant only | prompts at 0, 4 and 10; keys `type, uuid, session_id, message, parent_tool_use_id, parent_agent_id, timestamp`, plus `tool_result_meta` on some tool results |
| K4 | `forkSession` at the entry before message 2, source open | forked | 4 entries (`user, assistant, user, assistant`), none sharing an id with the source |
| K4 | Resume that fork and send a message | ends before message 2 | the request's user turns: message 1, its tool result, the new message |
| K4 | `upToMessageId` = message 1; no `upToMessageId` | forked | 1 entry (message 1 itself, new id); 12 entries (whole copy, new ids) |
| K4 | `upToMessageId` unknown; unknown session id | rejects | `Message <id> not found in session <id>`; `Session <id> not found in project directory for <folder>` |
| K4 | Checkpoints in a fork | none | resumed fork with checkpointing on: dry run for the source's message 1 and for the fork's own first message both `canRewind: false`, "No file checkpoint found for this message." |
| K5 | Second message 1 s into a 3 s turn with a tool round, default priority | folded | one `result` with `user_message_uuids: [one, two]`; message two appears in the tool result's user turn after "The user sent a new message while you were working:"; stored as a user entry with its id but no checkpoint |
| K5 | The same with `priority: "next"` | folded | as above |
| K5 | The same with `priority: "later"` | run after | two results, one per message; message two has a checkpoint |
| K5 | Second message during a slow text-only turn, default priority | run after | two results |
| K6 | `see @c1.txt`, `@notes/c2.md`, `@./c17.txt`, absolute path | expanded | a "Result of calling the Read tool" reminder with the numbered lines |
| K6 | `@"dir with space/c3.txt"`, absolute path in double quotes | expanded | |
| K6 | `@'dir with space/c4.txt'`, `@dir\ with\ space/c5.txt`, `@dir with space/c6.txt` | text only | no reminder |
| K6 | `@f9/`, `@"dir with space/f10/"` | expanded as a listing | "Result of calling the Bash tool: inner9.txt" |
| K6 | Two mentions on their own lines; text, blank line, then `@c14.txt` and `@"dir with space/c15.txt"` | each expanded | one reminder per file |
| K6 | `@c16.txt#2-3` | lines 2 to 3 | |
| K6 | `@nope.txt`; `a@c11.txt` | text only | |
| K6 | A file outside the folder by absolute path | expanded | the agent reads it |
| K7 | Bash `sleep 30` with `run_in_background: true` | `task_started` at once | `task_type: "local_bash"`, `is_backgrounded: true`, `tool_use_id`, `description`, `run_id`; a `background_tasks_changed` beside it |
| K7 | `stopTask` on it | stopped | `task_updated` `patch: { status: "killed", end_time }`, then `task_notification` `status: "stopped"`, `summary` (the description), `duration_ms`, `output_file` |
| K7 | Foreground `sleep 20` | `task_started` after about 3 s | `is_backgrounded: false` |
| K7 | `backgroundTasks(toolUseId)` after that `task_started` | `true` | `task_updated` `patch: { is_backgrounded: true }`; the tool result says it was moved; the turn's result 1 s later; at the end `task_updated` `completed` and `task_notification` `completed`, summary `Background command "Run sleep 20" completed (exit code 0)` |
| K7 | `backgroundTasks(toolUseId)` before `task_started`; again for a moved id; for an unknown id | `false` | nothing moved |
| K7 | `backgroundTasks()` with no id while a command runs; while idle | `true`; `true` | moved the running one; nothing to move when idle |
| K7 | A foreground command left to finish | completed | `task_notification` only (no `task_updated`), `output_file: ""`, `summary` the description |
| K7 | Subagent call (default) | runs in the background | `task_started` `task_type: "local_agent"`, `subagent_type`, `is_backgrounded: true`, `spawn_depth: 1`, `prompt`; `task_updated` `completed`; `task_notification` with `summary` (the report), `summary_is_report: true`, `report_message_uuids`, `usage { total_tokens, tool_uses, duration_ms }` |
| K7 | Subagent with `run_in_background: false` running a 12 s command | progress, then moved | `task_progress` `description: "Running Run sleep 12"`, `last_tool_name`, `usage`; `backgroundTasks(toolUseId)` moved it (`patch.is_backgrounded`); its command was a task of its own (`owned_by_subagent: true`, `parent_task_id`) |
| K7 | `stopTask` with an unknown id | resolves | no error |
| K7 | After a background task ends | new turn | the agent ran a turn by itself: `init`, `status`, assistant text, `result` with no `user_message_uuid` |
| K8 | Refusing proxy, every run | 0 connections | `proxy.jsonl` empty for all ten runs; the fake service saw only `POST /v1/messages` |

## Findings

1. **The agent changes images on the way.** Up to about 400 KB (between 400 and 600 KB of PNG) and
   2000 px a side, an image goes out byte for byte; above that it is re-encoded as JPEG, and scaled
   to at most 2000 px a side and about 3.7 megapixels. It sniffs the type from the bytes: PNG data
   declared as JPEG went out as PNG. End-to-end checks that compare a hash (P3-T38) must use a
   small image.
2. **The agent keeps image data.** Its transcript holds every image block with its data, and it
   writes a copy of each image under `CLAUDE_CODE_TMPDIR` (default `/tmp`) in
   `claude-<uid>/<folder>/<session>/images/`, naming that path in a text block it adds after the
   prompt. Peroun's own anti-goal (no image data in files Peroun writes) is unaffected, but
   Peroun's history reader meets image blocks in the agent's transcript and must not render or
   copy their data. Every probe and end-to-end run must set `CLAUDE_CODE_TMPDIR` inside its
   scratch: without it the agent wrote outside the scratch, and the existing end-to-end tests
   leave `peroun-e2e-*` folders in `/tmp/claude-<uid>/`.
3. **The agent adds text blocks of its own** to a prompt: a reminder before the first prompt of a
   session, the image path note, and one reminder per expanded mention. The prompt's own blocks
   keep their order. A test that reads the model request finds the prompt's text by content, not
   by position.
4. **Message ids are not checked by the agent** (any string is kept), and **a reused id makes the
   message vanish** (ruling 2). The SDK's `uuid` field on a user message is the only id it takes.
5. **A dry run is cheap and exact**: it reads the checkpoints only and changes nothing (a dry run
   after the real one listed nothing). `skippedForFailedBackup` and `skippedLinks` above 0 were not
   produced.
6. **`getSessionMessages` reads the scratch config the SDK process sees**, not the session's: the
   SDK's top-level functions use the calling process's `CLAUDE_CONFIG_DIR` and `HOME`. The sidecar
   runs with the user's environment, which matches the agent's, so this is right in Peroun; a test
   must run the SDK process itself in the scratch.
7. **Fork errors name ids and folders** ("Session … not found in project directory for <folder>"),
   which P3-T21 already hides behind "Could not fork the session".
8. **`background_tasks_changed`** frames come with every change in the set of background tasks.
   P3-T22 keeps them as `other` events; the four task frames carry everything the panel needs.

## Amendments made

On 2026-12-25 the rulings above changed these files (each change names the ruling):

- The spec's [Amendments from P3-S2](../specs/2026-12-25-composer-and-sessions.md#amendments-from-p3-s2)
  and the passages they touch: mention quoting (11), the dialog's wording and the empty dry run
  (4, 5), the fork's inherited messages (9), fresh ids (2), agent-started turns (14), Move to
  background (13), the agent's image handling (1), rewind after a restart (3).
- Plan 3c: the owner-decisions note, the P3-S2 and P3-T24 summaries (five new P3-T24 tests), and
  three cross-lane facts.
- Task files: a "Shapes" section in P3-T20, P3-T23, P3-T24, P3-T29 and P3-T31, and the rewritten
  ones of P3-T21 and P3-T22; in P3-T21 the fork lookup skips tool results (`SessionEntry` gains
  `message`); in P3-T22 the kind, progress and duration rules; in P3-T24 the resumed-session id
  rule, canonical paths, the empty dry run, the deletion line, agent-started turns and their
  tests; in P3-T38 the scratch `CLAUDE_CODE_TMPDIR`, a small image and the mention row.

## Not covered

- Managed settings that turn file checkpoints off: none on this machine, so the "File
  checkpoints are off for this session" path was not observed.
- `skippedLinks` and `skippedForFailedBackup` above 0 (links and failed backups) were not made.
- A turn interrupted by `interrupt()` while a queued message waits, and folding into a turn that
  ends in an error.
- A real model's behaviour: the fake service always answered at once except where a delay was
  scripted, so token counts and timings are the fake's.
- Windows and Linux: the probe ran on macOS only; the temporary image folder and path forms on the
  other systems were not seen.
