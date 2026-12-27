---
id: P6-S1
title: "Other providers probe"
plan: plan-6-other-providers
status: done
depends_on: [P5-T19]
test_commit: null
feat_commit: d5eee7da797a5b902cfbe5246ac171560224d735
---

# P6-S1: Other providers probe

Lane 0, first. Plan: `docs/plans/plan-6-other-providers.md`. The protocol client leans on facts
that decide the interfaces the blind tests use and are not documented well enough to write them
from: the room in the first chunk, whether the protocol library bounds its input, what each table
program answers with no client capabilities, how `node` starts `.cmd` shims on Windows, what the
tool card draws from mapped inputs, the cost of a long replay, and which processes outlive a stop.
This probe measures first, then records each check, makes the synthetic fixtures and the fake
agent the lanes share, and applies its rulings.

**Files:** `docs/spikes/s8-acp-probe.md`; `fixtures/acp/**` with `fixtures/acp/README.md` (what
each file is and the script that made it); `fixtures/acp/fake-agent.mjs` (a scripted agent,
below) and one scenario file per behaviour under `fixtures/acp/scenarios/`; throwaway pages,
builds and scripts under `spike/p6/` (ignored by git) or `/tmp`; with the rulings, the spec's
"Amendments from P6-S1", the plan and the task files they touch; the rows that need a real app
window in `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`.

## Rules

1. Synthetic content only. Every fixture is made by a script whose source goes into the fixtures
   README; session ids, titles, folders and texts are invented (`alpha`, `beta-agent`,
   `/tmp/alpha`); each committed file under 200 KB.
2. **Measurements first** (M1–M3), before any check, so a ruling on budgets or dependencies reaches
   P6-T02 before anything is built on it.
3. No prompt is sent to a real agent program and no model is reached. Real programs are installed
   into `/tmp` only and asked `initialize` and `session/new` only; a program that wants a sign-in
   is recorded as asking, never signed in. Each runs isolated from the owner's accounts: `HOME`,
   `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME`, `APPDATA`,
   `LOCALAPPDATA` and `USERPROFILE` point under `/tmp/peroun-p6/<row>`, with every telemetry
   opt-out the program documents set, so it reads no credential of the owner's and writes no
   history into the owner's folders; the folder is deleted after the row.
4. The engines: the browser demo build served locally to the test browser driver, headless, and
   the test DOM of the UI tests. No app window opens and no browser window shows: the owner's
   rule is that the active window never changes. Every check that needs the real app becomes a
   P2-T16 row.
5. Record the versions: system, `node`, the bundler, the test DOM, git, each agent program.

## The fake agent

`fixtures/acp/fake-agent.mjs`, run as `node fake-agent.mjs <scenario.json>`, with no
dependencies. It speaks the protocol on standard input and output, one JSON message a line, and
does what its scenario says, so the sidecar's tests need no real agent. Every key is optional:

| Key | Effect |
| --- | --- |
| `initialize` | the result it answers (default: `protocolVersion: 1`, `loadSession: true`, prompt images, `sessionCapabilities` `list`, `resume` and `close`, no sign-in methods, `agentInfo` `fake-agent` 0.0.1) |
| `session` | the result of `session/new`, `load` and `resume` (default: a session id `s-1`, no modes or options); may hold `modes`, `configOptions` and the unstable `models` |
| `authRequired` | `true`: `session/new` fails with the protocol's sign-in error until `authenticate` with a listed method succeeds |
| `history` | the updates it replays on `session/load` before answering |
| `sessions` | the pages it answers to `session/list`, each a list, with a `nextCursor` between them |
| `turn` | the steps it runs on `session/prompt`, in order: `{ "update": … }` (a `session/update`), `{ "request": … }` (a request to the client, such as `session/request_permission` or `fs/read_text_file`, whose answer it logs), `{ "delayMs": n }`, `{ "raw": "…" }` (bytes as they are) |
| `stopReason` | the prompt's answer (default `end_turn`) |
| `ignoreCancel` | `true`: never answers a prompt after `session/cancel` |
| `requests` | requests it sends to the client after `initialize` (such as `fs/read_text_file` or an unknown method); their answers are logged |
| `raw` | byte strings it writes after `initialize`: an oversized line, invalid UTF-8, a non-object, a response with an unknown id |
| `flood` | `{ "count": n, "update": …, "when": "start" \| "prompt" }`: repeats an update n times as fast as it can, right after `initialize` (`start`) or inside the next `session/prompt` before its answer (`prompt`, the default) |
| `stderr` | a number of bytes of error output it writes at start |
| `child` | `true`: starts a child that sleeps and logs its id; `"newGroup"`: the child leads a group of its own (Unix) |
| `exitOn` | a method after which it exits with code 3 |
| `noRead` | `true`: after `initialize` it stops reading its input |
| `ignoreEof` | `true`: it keeps running after its input closes |
| `ignoreTerm` | `true`: it ignores `SIGTERM` |
| `delayMs` | an object from a method name to a delay before answering |
| `errors` | an object from a method name to the JSON-RPC error it answers |
| `log` | a path where it appends every message it receives, one JSON line each, and the answers to its own requests |
| `logEnv` | `true`: its first `log` line is `{ "env": … }`, the environment it was started with |

## Checklist

Each line is a row in the results table: check, result per engine or system, evidence.

### Measurements (first)

- [x] M1 **Chunks and room.** The 0.8.0 release build's initial JS and CSS (gzip -9, as Plan 5
  measured). Then a scratch build of P6-T02's planned graph on a scratch branch: the five slots
  (`AgentSettingsSlot` in `SettingsView`, `AgentPlanSlot` and `SignInSlot` in `MessageList`,
  `AgentOptionsSlot` in the composer, `ListedSessionSlot` in the workspace) each loading its
  placeholder view through `lazy`, `agents/agentsApi.ts` imported by the placeholders only, the
  new event kinds' types and the five initial wrappers in `api.ts` (`agentSetAgentMode`,
  `agentsList`, `agentsRefreshHistory`, `agentSetConfig`, `agentAuthenticate`). List every
  emitted JavaScript
  file with its gzip -9 size and whether it is initial; the initial growth (guidance 0.5 KiB);
  every non-initial file matched to a budget the spec names. If 0.8.0 leaves less than 1,536 B
  under the gate, name the part to move into a lazy chunk and measure what it frees.
- [x] M2 **The protocol library.** `@agentclientprotocol/sdk` 2.15.0 with `zod` installed into
  `/tmp`: unpacked size, the size its client side adds to a scratch `node` bundle, and whether its
  stdio stream bounds a line before buffering it (feed it 64 MiB with no newline and read the
  peak resident memory). Ruling: Decision 2 confirmed, or a proposal to adopt it behind
  `acp/connection.ts`.
- [x] M3 **Binary growth.** A release build of the app with the `peroun-agents` skeleton as P6-T02
  adds it, against 0.8.0 on macOS arm64; `cargo deny check` passes; no crate enters the lock.

### Checks

- [x] E1 **Agent rows.** For each command of the spec's Research table, on macOS and in the Linux
  container where it installs: install the 14-day release into `/tmp` with the row's tool and the
  package its makers document (`npm --prefix`, `uv tool install` with its folders under `/tmp`, or
  the program's installer with a `/tmp` prefix); read its licence file and the terms its makers link
  for the program; start it with the row's arguments from a scripted client
  (`spike/p6/probe-client.mjs`) that declares no client capabilities, and record the `initialize`
  answer (`protocolVersion`, `agentInfo`, `agentCapabilities`, `authMethods`), the `session/new`
  answer or its error, the modes, configuration options, the unstable `models` field and the first
  `available_commands_update`, the time to `initialize`, the resident memory, whether it exits at
  the end of its input, and whether anything but protocol messages reaches its standard output. No
  prompt is sent. A ruling per row by the spec's Section 10: kept with its pinned hint and
  arguments, or moved to Plan 6b with the reason. The flags that changed (`qwen`'s, for example) go
  into the rows. Record the exact install command with its package name in the spike document only
  (Decision 53), and whether the program reached the network at start (the container's network log,
  or `lsof -i` on macOS), with its telemetry opt-outs set.
- [x] E2 **Windows shims.** On the hosted Windows runner (a CI run of a branch with a throwaway
  test, which the orchestrator starts): `node`'s `spawn` of a `.cmd` file without a shell (the
  expected `EINVAL`); the fake agent behind a `.cmd` shim made by the test, started through the
  spec's `cmd.exe /d /s /c` rule with an argument holding a space, answering `initialize`;
  `taskkill /PID <pid> /T /F` ending the shim's `node` child. If no runner is available before
  P6-T02, the rule stands as written and P6-T03's Windows tests settle it. Also: the shim chosen
  through a canonicalised path (`\\?\C:\…`) and its plain form, which one `cmd.exe` accepts;
  a `.ps1` next to the `.cmd`, which `find_program` with `.COM;.EXE;.BAT;.CMD` never finds.
- [x] E3 **Tool cards from mapped inputs.** In the test DOM: the chat's tool card with the inputs
  of the spec's Section 4 (`Read` with `file_path`, `Edit` with `old_string` and `new_string`,
  `Write` with `content`, `MultiEdit` with `edits`, `Run` with `command`, `Tool` with only
  `title`): which draw a diff, a file link and a summary; the one-line title fallback P6-T11 adds.
- [x] E4 **A long replay.** The fake agent replays 10,000 updates on `session/load` (agent chunks,
  user chunks and 500 tool calls with results), then a replay of 200 tool calls each with a
  3 MiB diff, then a turn of 2,000 tool calls that never complete, each with 1 MiB diffs: time to
  `ready` (which must come), the sidecar's peak resident memory beside `MAX_SESSION_KEPT_BYTES`
  (a ruling lowers `MAX_PERIOD_TOOL_STATE_BYTES` when the peak passes twice it), the number and
  the bytes of the
  events the host keeps for the session and of what a reloaded webview gets, and the largest
  single event line; a ruling on how replayed chunks are coalesced and whether
  `MAX_PERIOD_EVENT_BYTES` and `MAX_ACP_HISTORY_BYTES` (64 MiB each) stand.
- [x] E5 **Process trees (Unix).** The fake agent with `child: true` and with `child: "newGroup"`,
  and the E1 programs: after each stop step (`session/close`, end of input, `SIGTERM` to the group,
  `SIGKILL`), which processes remain, on macOS and in the Linux container.
- [x] E6 **A sidecar crash.** Two fake agents running, one with `ignoreEof`: the sidecar killed
  with `SIGKILL`; whether each agent exits by itself, and the time until the host's pid list has
  ended both.
- [x] E7 **Listed rows at scale.** 5,000 listed rows of one agent beside 2,000 synthetic rows of
  the default agent: the time of one `replace_listed`, the sidebar's list query by folder, and a
  title search.
- [x] E8 **Real-app rows.** To P2-T16: the consent dialog's wording, focus and keyboard on the
  three systems; the program file dialog; a real turn by the owner with each installed table
  program, on the owner's accounts; a `.cmd` agent on Windows; Peroun started from a file manager or
  a desktop launcher runs an agent that needs a variable exported only in the shell profile.
- [x] E9 **The login environment.** In the Linux container, a synthetic profile that exports
  `PEROUN_PROBE_VAR` and a value holding a newline: a scratch build of the capture P6-T08
  specifies finds both, drops Peroun's session variables, and keeps the limits (2,000 variables,
  1 MiB); the fake agent started by the sidecar with that environment sees the variable; the time
  the capture adds to the start against reading `PATH` alone.

## Output

`docs/spikes/s8-acp-probe.md` in the shape of `s7-editor-probe.md`: versions, the measurement
table first, then the results table, then the agent rows table (command, version, licence, terms,
install command, protocol version, capabilities, sign-in, modes and options, exit at end of
input, ruling), and one ruling per row that changes the spec, the plan or a task ("E1: `qwen`
takes `--acp`; the row's arguments change" or "E5: a child in its own group outlives the stop; a
known limit"). Apply each ruling to the documents it names in the same commit, and list them
under the spec's "Amendments from P6-S1".

## Steps

- [x] M1–M3; record them.
- [x] Fixture scripts and fixtures; the fake agent and a scenario per key, each run once against
  a small client script to show it works.
- [x] E1–E7 and E9 headlessly, in the container and on the Windows runner; E8 to P2-T16.
- [x] Write the spike document and the rulings; amend the spec, the plan and the tasks.
- [x] `cargo xtask tasks`; `cargo xtask check --fast`.
- [x] Commit `docs(P6-S1): …` with the fixtures; set this task `done` with the commit.

E2's facts wait for the Windows runner: `sidecar/tests/windows-shims-probe.test.ts` and
`crates/peroun-lsp/tests/windows_lookup_probe.rs` (`4302f45`) run there in the normal gate; until a
run reports them, Section 2's Windows rule stands as written (`docs/spikes/s8-acp-probe.md`,
ruling 15).
