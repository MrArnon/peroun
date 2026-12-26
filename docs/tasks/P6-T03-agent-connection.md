---
id: P6-T03
title: "Agent connection"
plan: plan-6-other-providers
status: todo
depends_on: [P6-T02]
test_commit: null
feat_commit: null
---

# P6-T03: Agent connection

Lane A, first. Plan: `docs/plans/plan-6-other-providers.md`; spec Sections 2 and 3 and the Limits
table of `docs/specs/2026-12-28-other-providers.md`. The connection to one agent process: how it
starts and stops on each system, how its output is read and bounded, how requests and answers are
paired, and what the agent may ask. Later tasks build sessions on it; nothing here knows a session.

## Files

- Modify: `sidecar/src/acp/{connection,limits,windows}.ts` (the stubs P6-T02 made),
  `docs/adr/0016-agent-programs.md` (written: the decision, the consent, the process rules and
  the limits, in the shape of ADR 0015)
- Tests: new `sidecar/tests/acp-connection.test.ts`, `sidecar/tests/acp-windows.test.ts`; the
  scenarios of `fixtures/acp/scenarios/` (read-only)
- Changelog: none (P6-T10 describes the feature)

## Behaviour

- **Starting.** `openAgent(launch, cwd, env, deps)` starts `launch.program` with `launch.args`
  through `deps.spawn` (default `node:child_process`'s), `shell: false`, `cwd`, `env` as given,
  `stdio: ["pipe", "pipe", "pipe"]`, `windowsHide: true`, and on Unix `detached: true`. On Windows
  (`deps.platform === "win32"`) a program whose extension is `.cmd` or `.bat` (any case) goes
  through `windowsCommand(program, args, systemRoot)`: the spec's rule, `file`
  `<systemRoot>\System32\cmd.exe`, `args` `["/d", "/s", "/c", "\"\"<program>\" <arg> …\""]` with an
  argument that holds a space wrapped in `"`, `verbatim: true` (passed as
  `windowsVerbatimArguments`); a refusal ends the connection at once with its reason. A spawn
  error ends it with "Could not start the agent: <the error's code>". `pid` is the child's id,
  or `null` when the spawn failed.
- **Reading.** Standard output is read as `Buffer`s. Bytes up to a `0x0A` form one message (a
  `0x0D` before it is dropped); while no newline has come, a message's kept bytes never exceed
  `MAX_MESSAGE_BYTES`: the byte that would pass it ends the connection with "The agent sent a
  message too large" and the rest is not kept. A message is decoded with a fatal UTF-8 decoder
  and `JSON.parse`; one that fails, or is not a JSON object, or is not JSON-RPC 2.0, is dropped and
  counted, and the `MAX_MALFORMED_LINES`th ends the connection with "The agent sent malformed
  messages". Empty lines are skipped.
- **Dispatch.** A message with `id` and `result` or `error` settles the pending request of that
  id; an id that is not pending is dropped and logged to the connection's log. A message with
  `method` and `id` is a request: it goes to the `onRequest` handler, whose result or `RpcError`
  becomes the answer; with no handler, or for a method the handler rejects, the answer is
  `-32601` "method not found". A message with `method` and no `id` goes to `onNotification`.
- **Requests.** `request(method, params, timeoutMs)` sends a new id (an increasing integer) and
  resolves with the result, rejects with an `RpcError` carrying the agent's code and a message cut
  to 500 characters, or rejects with "The agent did not answer <method> in time" after
  `timeoutMs` (`null`: no limit). When the connection ends, every pending request rejects with the
  end's reason.
- **Writing.** One writer serialises each message as one line with `JSON.stringify` and `\n`.
  When the child's input holds more than `MAX_PENDING_WRITE_BYTES` not yet flushed
  (`writableLength`), the connection ends with "The agent stopped reading". A write never waits on
  `drain` in a caller; an `EPIPE` ends the connection with "The agent closed its input".
- **Standard error** is kept as the last `STDERR_RING_BYTES` bytes; `stderrTail(n)` answers the
  last `n` characters of it as text with invalid bytes replaced and control characters other than
  tab and newline removed.
- **Ending.** `onExit` callbacks run once, with the first reason: one of the above, or "The agent
  exited (code N)" / "The agent was stopped (signal S)". `stop()` closes the child's input, waits
  `TIMEOUTS_MS.stopStep`, then on Unix sends `SIGTERM` to the process group (`process.kill(-pid)`)
  and on Windows runs `<systemRoot>\System32\taskkill.exe /PID <pid> /T /F` through `spawn` with
  `windowsHide`, waits `stopStep` again, then sends `SIGKILL` to the group (Unix); it resolves when
  the child has exited or after the last step, and a second call returns the same promise.
- **Helpers.** `cut(text, n)` keeps the first `n` characters (code points) without splitting a
  surrogate pair; `clean(text)` removes U+0000 to U+001F except tab and newline, and U+007F to
  U+009F.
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

The fake agent's scenarios used: `raw`, `flood`, `stderr`, `child`, `exitOn`, `noRead`,
`ignoreEof`, `ignoreTerm`, `delayMs`, `errors`, `requests`, `log`.

## Tests

`sidecar/tests/acp-connection.test.ts` runs `node fixtures/acp/fake-agent.mjs <scenario>` through
the real `spawn`; `acp-windows.test.ts` tests `windowsCommand` everywhere and runs its last two
tests only on Windows (`it.runIf(process.platform === "win32")`), which the hosted Windows runner
does in CI.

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
- `stop_closes_input_then_terms_then_kills`: a fake agent that exits at end of input stops after
  the first step; one with `ignoreEof` after `SIGTERM`; one with `ignoreEof` and `ignoreTerm` after
  `SIGKILL`; all within 3 s (Unix).
- `the_agent_leads_its_own_group` (Unix): the child's process group id equals its pid.
- `children_end_with_the_group` (Unix): with `child: true`, the logged child is gone after `stop`.
- `pid_is_reported`: `pid` is the child's id; a missing program gives `null` and the reason.
- `version_other_than_one_is_refused`: `checkVersion` of `{ protocolVersion: 2 }` answers the line,
  of `{ protocolVersion: 1 }` `null`, of `{}` the line with "unknown".
- `initialize_declares_no_capabilities`: `INITIALIZE_PARAMS("0.9.0")` equals the handshake object.
- `spawn_failure_is_reported`: a program that does not exist ends with "Could not start the agent:
  ENOENT".
- `strings_are_cut_at_character_boundaries`: `cut` of emoji and combining text at every length.
- `control_characters_are_removed`: `clean` keeps tab, newline and U+202E (shown by the UI),
  removes ANSI escapes' ESC, NUL, CR and U+0085.
- `shell_syntax_is_refused_on_windows`: `windowsCommand` refuses each of `" & | < > ^ % ! ( )`, CR,
  LF and a trailing backslash in the program or an argument; accepts a plain path and arguments
  with spaces, quoting them; `file` is under the given system root.
- `cmd_shims_run_through_cmd_exe` (Windows): a `.cmd` shim the test writes, calling `node` with
  the fake agent, answers a request through `openAgent`, with an argument holding a space intact.
- `taskkill_ends_the_tree` (Windows): after `stop`, the shim's `node` child is gone.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] ADR 0016 written; status "Accepted".
- [ ] Commit `feat(P6-T03): …`; review; set this task `done`.
