---
id: P6-T03
title: "Agent connection"
plan: plan-6-other-providers
status: done
depends_on: [P6-T02]
test_commit: 8f46c67eb1062019094328950020e03180927c06
feat_commit: 6d06d5b9fd8cde5689e91b866749f3d4fd99eec9
---

# P6-T03: Agent connection

Lane A, first. Plan: `docs/plans/plan-6-other-providers.md`; spec Sections 2 and 3 and the Limits
table of `docs/specs/2026-12-28-other-providers.md`. The connection to one agent process: how it
starts and stops on each system, how its output is read and bounded, how requests and answers are
paired, and what the agent may ask. Later tasks build sessions on it; nothing here knows a session.

## Files

- Modify: `sidecar/src/acp/{connection,windows}.ts` (the stubs P6-T02 made; `limits.ts`,
  `processes.ts` and `types.ts` are P6-T02's, real and frozen),
  `docs/adr/0016-agent-programs.md` (written: the decision, the consent, the process rules and
  the limits, in the shape of ADR 0015)
- Tests: new `sidecar/tests/acp-connection.test.ts`, `sidecar/tests/acp-windows.test.ts`; the
  scenarios of `fixtures/acp/scenarios/` (read-only)
- Changelog: none (P6-T10 describes the feature)

## Behaviour

- **The environment.** The `env` every agent gets (sessions, listings, checks) is the copy of
  `process.env` `main.ts` takes before any query, so a variable the default agent's library sets
  never reaches another agent; masking uses the same copy (spec amendment 15). Every agent
  connection is tracked, and quitting stops them all with the same steps as soon as the input
  ends; `stdio.ts`'s end handler calls `closeAll` first (spec amendment 10).
- **Starting.** `openAgent(launch, cwd, env, deps)` first takes a slot with `acquireSlot()`; with
  none it throws `RpcError(-32000, TEXT.tooManyAgents)` and starts nothing. It then starts
  `launch.program` with `launch.args` through `deps.spawn` (default `node:child_process`'s),
  `shell: false`, `cwd`, `agentEnv(env)` (the loader variables back, spec Section 2), `stdio:
  ["pipe", "pipe", "pipe"]`, `windowsHide: true`,
  and on Unix `detached: true`. Once the child has a pid it calls `reportProcess({ pid, startMs:
  now(), running: true })`, and when the child has exited `reportProcess({ pid, startMs, running:
  false })` and releases the slot (a spawn that fails releases it at once and reports nothing).
- **Windows.** With `deps.platform === "win32"` every program goes through
  `windowsCommand(program, args, systemRoot)`, where `systemRoot` is `deps.systemRoot` or
  `systemRootOf(env)` (`env.SystemRoot` when it matches `^[A-Za-z]:\\`, else `C:\Windows`). A
  program starting with `\\` or `//` is refused. An extension of `.exe` or `.com` (any case)
  answers `{ file: program, args, verbatim: false }`. `.cmd` or `.bat` follows the spec's rule:
  `file` `<systemRoot>\System32\cmd.exe`, `args` `["/d", "/s", "/c", "\"\"<program>\" <arg> …\""]`
  with an argument that holds a space wrapped in `"`, `verbatim: true` (passed as
  `windowsVerbatimArguments`), and a refusal when the program or an argument holds any of
  `" & | < > ^ % ! ( )`, CR, LF or a trailing backslash. Any other extension, or none, is refused.
  Every refusal is `TEXT.windowsUnsafe` and ends the connection at once (the slot freed). A spawn
  error ends it with `TEXT.couldNotStart(<the error's code>)`. `pid` is the child's id, or `null`
  when the spawn failed or was refused.
- **Reading.** Standard output is read as `Buffer`s. Bytes up to a `0x0A` form one message (a
  `0x0D` before it is dropped); while no newline has come, a message's kept bytes never exceed
  `MAX_MESSAGE_BYTES`: the byte that would pass it ends the connection with "The agent sent a
  message too large" and the rest is not kept. A message is decoded with a fatal UTF-8 decoder
  and `JSON.parse`; one that fails, or is not a JSON object, or is not JSON-RPC 2.0, is dropped and
  counted, and the `MAX_MALFORMED_LINES`th ends the connection with "The agent sent malformed
  messages". Empty lines are skipped.
- **Dispatch.** A message with `id` and `result` or `error` settles the pending request of that
  id; an id that is not pending is dropped and counted. A message with
  `method` and `id` is a request: it goes to the `onRequest` handler, whose result or `RpcError`
  becomes the answer; with no handler, or for a method the handler rejects, the answer is
  `-32601` "method not found". A message with `method` and no `id` goes to `onNotification`.
- **Requests.** `request(method, params, timeoutMs)` sends a new id (an increasing integer) and
  resolves with the result, rejects with an `RpcError` carrying the agent's code and a message
  cleaned, masked with `maskSecrets(message, env)` and cut to `MAX_RPC_ERROR_CHARS`, or rejects
  with `TEXT.notInTime(method)` after
  `timeoutMs` (`null`: no limit). When the connection ends, every pending request rejects with the
  end's reason.
- **Writing.** One writer serialises each message as one line with `JSON.stringify` and `\n`.
  When the child's input holds more than `MAX_PENDING_WRITE_BYTES` not yet flushed
  (`writableLength`), the connection ends with "The agent stopped reading". A write never waits on
  `drain` in a caller; an `EPIPE` ends the connection with "The agent closed its input".
- **Standard error** is kept as the last `STDERR_RING_BYTES` bytes; `stderrTail(n)` answers the last
  `n` characters of it as text with invalid bytes replaced, control characters other than tab and
  newline removed and `maskSecrets(…, env)` applied to the whole ring before the last `n` characters
  are taken, so no secret leaves the connection whole or cut in half. Neither standard error nor a
  malformed line is ever written to the sidecar's own standard error or output, or to a file; the
  connection keeps counts only (`malformed`, `unknownIds`, `droppedNotifications`), readable for
  tests.
- **Time limits** come from `TIMEOUTS_MS`, each replaced by `deps.timeouts`' value when given (the
  tests shorten them; no product code passes it).
- **Ending.** `onExit` callbacks run once, with the first reason: one of the above, or "The agent
  exited (code N)" / "The agent was stopped (signal S)". `stop()` closes the child's input, waits
  `TIMEOUTS_MS.stopStep`, then on Unix sends `SIGTERM` to the process group (`process.kill(-pid)`)
  and on Windows runs `<systemRoot>\System32\taskkill.exe /PID <pid> /T /F` through `spawn` with
  `windowsHide`, waits `stopStep` again, then sends `SIGKILL` to the group (Unix); it resolves when
  the child has exited or after the last step, and a second call returns the same promise.
- **The handshake.** The connection does not send `initialize` itself; the backend does (P6-T04),
  with exactly `{ protocolVersion: 1, clientCapabilities: { fs: { readTextFile: false,
  writeTextFile: false }, terminal: false }, clientInfo: { name: "peroun", title: "Peroun",
  version } }`, and a helper of this task, `checkVersion(result)`, answers the refusal "This agent
  speaks protocol version N; Peroun speaks 1" for any other `protocolVersion`.

## Interfaces

As P6-T02 states them for `acp/connection.ts`, `acp/windows.ts` and `acp/limits.ts`, plus, in
`connection.ts`:

```ts
export const INITIALIZE_PARAMS: (version: string) => object;   // the handshake above
export function checkVersion(result: unknown): string | null;   // null: version 1
```

`AgentConnection.counts` (P6-T02) carries the counts above. The fake agent's scenarios used:
`raw`, `flood`, `stderr`, `child`, `exitOn`, `noRead`, `ignoreEof`, `ignoreTerm`, `delayMs`,
`errors`, `requests`, `log`, `logEnv`. The tests stop every connection they open, so the shared slot
counter is back at zero between cases.

## Tests

`sidecar/tests/acp-connection.test.ts` runs `node fixtures/acp/fake-agent.mjs <scenario>` through
the real `spawn`; `acp-windows.test.ts` tests `windowsCommand` everywhere and runs the tests marked
(Windows) only on Windows (`it.runIf(process.platform === "win32")`), which the hosted Windows
runner does in CI.

- `reads_split_joined_and_crlf_lines`: a message split over several chunks, two in one chunk and
  one ending in `\r\n` each arrive once, whole (a fake `spawn` whose output the test writes).
- `oversized_lines_stop_the_agent_before_they_are_kept`: `MAX_MESSAGE_BYTES + 1` bytes with no
  newline end the connection with "The agent sent a message too large", and the connection never
  held more than `MAX_MESSAGE_BYTES` of them (the test reads the kept length through a fake
  `spawn` that counts); exactly `MAX_MESSAGE_BYTES` is read.
- `invalid_utf8_and_non_objects_are_counted`: invalid UTF-8, `[1]`, `"x"` and a JSON-RPC 1.0
  object are dropped; later valid messages still arrive.
- `a_hundred_malformed_lines_stop_the_agent`: the 99th leaves it running, the 100th ends it.
- `unknown_response_ids_are_dropped`: a response with an id never sent changes nothing.
- `agent_requests_get_method_not_found_by_default`: with no handler, `fs/read_text_file`,
  `terminal/create`, `elicitation/create` and `x/unknown` each get `-32601` (the fake agent's log).
- `requests_time_out`: a request the agent answers after `delayMs` 500 with a limit of 100 rejects
  with "The agent did not answer … in time"; the late answer is dropped.
- `a_full_pipe_stops_the_agent`: with `noRead`, writes past `MAX_PENDING_WRITE_BYTES` end the
  connection with "The agent stopped reading", and no `request` call blocks.
- `stderr_is_kept_to_its_ring`: `stderr` of 1,000,000 bytes keeps the last `STDERR_RING_BYTES`.
- `the_stderr_tail_is_masked`: with `ALPHA_TOKEN=secret-token-x` in `env` and standard error
  holding it twice, once across the tail's first character, `stderrTail(2_000)` holds no
  `secret-token-x` and no part of it of 8 or more characters, and holds `…`.
- `agent_errors_are_cut_and_masked`: an `errors` answer whose message is 500 characters is kept
  whole and one of 501 is cut to 500; a message holding `env`'s `secret-token-x` rejects with `…`
  in its place.
- `agents_get_loader_variables_back`: with `PEROUN_AGENT_ENV_NODE_OPTIONS=--no-warnings` in
  `env`, the fake agent's logged environment holds `NODE_OPTIONS=--no-warnings` and no
  `PEROUN_AGENT_ENV_` name.
- `stop_closes_input_then_terms_then_kills`: a fake agent that exits at end of input stops after
  the first step; one with `ignoreEof` after `SIGTERM`; one with `ignoreEof` and `ignoreTerm` after
  `SIGKILL`; all within 3 s (Unix).
- `the_agent_leads_its_own_group` (Unix): the child's process group id equals its pid.
- `children_end_with_the_group` (Unix): with `child: true`, the logged child is gone after `stop`.
- `pid_is_reported`: `pid` is the child's id, and a recording reporter (`setProcessReporter`)
  receives `{ pid, startMs, running: true }` and, after `stop`, `running: false` with the same
  `startMs`; a missing program gives `null`, the reason and no report.
- `the_seventeenth_agent_is_refused`: with 16 connections open, `openAgent` throws
  `TEXT.tooManyAgents` and spawns nothing; after one stops, the next opens.
- `agent_output_is_never_logged`: with `stderr` of 1,000 bytes and 3 malformed lines holding
  `secret-token-x`, the test's captured `process.stderr` and `process.stdout` never hold
  `secret-token-x`, and `counts.malformed` is 3.
- `version_other_than_one_is_refused`: `checkVersion` of `{ protocolVersion: 2 }` answers the line,
  of `{ protocolVersion: 1 }` `null`, of `{}` the line with "unknown".
- `initialize_declares_no_capabilities`: `INITIALIZE_PARAMS("0.9.0")` equals the handshake object.
- `spawn_failure_is_reported`: a program that does not exist ends with "Could not start the agent:
  ENOENT".
- `shell_syntax_is_refused_on_windows`: `windowsCommand` refuses each of `" & | < > ^ % ! ( )`, CR,
  LF and a trailing backslash in the program or an argument; accepts a plain path and arguments
  with spaces, quoting them; `file` is under the given system root.
- `cmd_shims_run_through_cmd_exe` (Windows): a `.cmd` shim the test writes, calling `node` with
  the fake agent, answers a request through `openAgent`, with an argument holding a space intact.
- `windows_extensions_decide_how_a_program_starts`: `.exe` and `.COM` start directly with
  `verbatim: false`; `.cmd` and `.Bat` go through `cmd.exe`; `.ps1`, `.js`, `.vbs`, `.wsf` and no
  extension are refused; a program starting with `\\?\`, `\\host\share\` or `//` is refused.
- `system_root_falls_back`: `systemRootOf` answers `D:\Win` for `SystemRoot=D:\Win`, and
  `C:\Windows` for none, a relative value and `\\host\share`.
- `taskkill_ends_the_tree` (Windows): after `stop`, the shim's `node` child is gone.
- `plain_form_shims_run` (Windows): the same shim chosen through `fs.realpathSync.native` and
  given in plain form (no `\\?\`) answers a request through `openAgent`.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] ADR 0016 written; status "Accepted".
- [ ] Commit `feat(P6-T03): …`; review; set this task `done`.
