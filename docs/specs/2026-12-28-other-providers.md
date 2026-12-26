# Other providers (Plan 6)

Status: decided on 2026-12-26 by the coordinator under the owner's delegation ("choose the
recommended option every time"). Every call is listed as decision — why — cost if wrong in
[Decisions](#decisions); the owner reviews them later. The probe P6-S1 may amend passages; its
rulings go under [Amendments from P6-S1](#amendments-from-p6-s1).

## Intent

Peroun's chat runs one agent, through its own SDK, since 0.5.0. Plan 6 lets the owner run any
agent program that speaks the Agent Client Protocol (ACP) in the same chat: start a session with
it in a folder, send prompts with images and file references, watch its replies, tool calls and
plans stream in, answer its permission requests, interrupt it, switch the modes and models it
offers, and find its earlier sessions in the sidebar and resume them. The programs are the
owner's, found on the `PATH` from a small agent table or chosen by hand, never bundled, and each
runs only after the owner has said yes to it once.

The protocol is the generic part. Peroun speaks it as a client to a program it starts on standard
input and output; nothing in Plan 6 talks to a service, and no agent-specific code is needed for
an agent the table does not name.

## Goals

1. **Any ACP agent in the chat.** Sessions start, load or resume; prompt turns stream text,
   thoughts, tool calls with their diffs and results, plans, usage and the agent's commands;
   permission requests become Peroun's permission card; interrupt cancels the turn; the agent's
   modes, models and other options are offered where it offers them.
2. **An agent table.** Settings → Agents lists, per row of the table, the program found on the
   login-shell `PATH` and its path, or "Not found" with the row's install command in code style,
   and "Choose program…" (the core's own file dialog). The owner can add a custom agent: a program
   picked in the core's dialog with arguments the owner types, confirmed in a native dialog.
3. **Consent before the first start.** No agent program runs until the owner has said yes to it,
   once per program path, in a native dialog the webview cannot answer.
4. **A session picks its agent.** The new session dialog gains an agent choice; the default agent
   keeps its connection profiles, every other agent uses its own configuration. The tab, the
   status strip and the sidebar show which agent a session runs.
5. **History where readable.** An agent that lists its sessions through the protocol has them in
   the sidebar and in search by title, grouped by folder like the rest, and opening one resumes
   it through the protocol, which replays its history into the chat.
6. **Bounded.** Everything an agent program sends is hostile input: every message, string and
   list has an exact limit, checked before it grows; a program that floods, stalls or stops
   reading is stopped, never waited on.
7. **Light.** Initial JavaScript stays within 170 KiB gzip -9 (174,080 B), and the new views are
   lazy chunks with budgets. The sidecar gains no dependency.

## Non-goals

- Bundling, downloading or updating any agent program; a catalogue of agents fetched from the
  network (the protocol's registry).
- Offering the agent Peroun's file system or terminal (the protocol's `fs/*` and `terminal/*`
  client methods), questions through elicitation, terminal-based sign-in, or passing Peroun's MCP
  server list to an agent (Plan 6b).
- Reading an agent's history files from disk, full-text search inside an agent's sessions, and a
  transcript view of a listed session that does not start the agent (Plan 6b).
- Rewind, fork, background tasks, plugin reload and live MCP status for ACP sessions: the protocol
  has no such methods, so those actions are hidden for them.
- Several sessions in one agent process, agents reached over a network transport, deleting or
  renaming an agent's sessions.
- A chat with a model through no agent program (see Decision 7).

## Anti-goals

- Peroun opening a network connection. An agent program talks to its own service as the owner set
  it up; Peroun only starts it and reads its standard output.
- An agent program starting before the owner said yes to that program, or a program the webview
  named: programs come from the table on the `PATH`, the core's file dialog, or a custom agent the
  owner confirmed in a native dialog.
- A permission auto-approved that the agent asked about, or a mode switched without the owner:
  Peroun answers a permission request only with the option the owner picked, and starts every
  session in the agent's own default mode.
- Text from an agent rendered as markup outside a sandbox: replies render through the chat's
  Markdown renderer as today, tool titles, plan entries, command names and option names as text
  nodes, with hidden bidirectional characters shown.
- An agent's output reaching the webview unchecked: the sidecar decodes every message into capped
  types and sends only Peroun's own events.
- A heavier first paint, or a slower start of the default agent.

## Approaches considered

### Where the client runs: the sidecar (chosen), the Rust core, or the webview

The sidecar already holds the `AgentBackend` interface (ACP-shaped since Plan 2), the session
table, the event vocabulary the chat reads, the prompt queue's plumbing and the host that keeps
history and restarts it. A second backend there reuses all of it: the core and the UI see an ACP
session as a session with a few events more. A client in the core would duplicate the host's
1,400 lines of session handling; a client in the webview would let every message reach the page
and let the page name programs. The cost of the sidecar is process supervision in `node`: on
Windows it cannot start a `.cmd` shim without a shell and has no job objects, so Section 2 states
the exact rule it follows, and the core also learns every agent's process id so it can end them
if the sidecar dies.

### The protocol library (`@agentclientprotocol/sdk`, Apache-2.0) or an own bounded client (chosen)

The official TypeScript library is 5.3 MiB unpacked in 181 files at 2.15.0 (the newest release at
least 14 days old on 2026-12-26; 2.16.1 is current), needs `zod` as a peer, and released 14
versions between 2026-11-18 and 2026-12-24. It validates shapes but is written for trusted peers;
P6-S1's M2 measures whether its stream reader bounds a line before buffering it. An own client is
a newline reader with a byte limit, a JSON-RPC table of pending requests and capped decoders for
the dozen shapes Peroun uses, about the size of the language client's framing in Plan 5, and it
adds no dependency or licence row. Chosen; the library stays the reference for shapes, and no
code is copied from it.

### History: the protocol's list and load (chosen), or each agent's files

Agents keep history in their own formats under their own folders; none of the table's programs
documents its format as stable, and a reader per agent would be one parser per release train,
reading files that may hold PHI. The protocol offers `session/list` (id, folder, title, last
activity) and `session/load`, which replays a session as updates. Peroun lists through the
protocol into its index and resumes through it. The cost: only titles are searchable, opening an
old session starts the agent, and agents that do not list their sessions have no history in the
sidebar. File readers per agent wait for Plan 6b, behind the `SessionSource` interface this plan
adds.

### One agent process per session (chosen), or one per agent

The protocol lets one process hold many sessions. One process per Peroun session keeps a crash,
a flood or a stuck turn inside one tab, makes interrupt-then-stop a plain process stop, and needs
no routing by session id inside the sidecar. It costs memory per session; at most 16 ACP sessions
run at once (Decision 4).

### A chat with a model and no agent program: nowhere (chosen), here, or a Plan 6b

A direct chat means Peroun itself calling a model's service, which breaks "the app makes no
network calls" and brings keys, rate limits and terms into the app. An owner who wants a plain
chat with a model, a local one included, installs an ACP agent program that does it (several in
the table can talk to any model the owner configures). Recommended: nowhere, not even a stub.

## Research

Read on 2026-12-26 from the protocol's site (`agentclientprotocol.com`, `protocol/v1` pages and
its schema), the `npm` and Python package registries and each program's own documentation.
P6-S1 confirms every row against the installed programs before anything is built on it.

### The protocol

| Fact | As read |
| --- | --- |
| Version | `protocolVersion: 1`, one integer; the client sends the newest it supports, the agent answers the same or its own newest, and a client that does not support the answer closes the connection and says so |
| Transport | the client starts the agent as a child process; JSON-RPC 2.0, UTF-8, one message per line ended by `\n`, no newline inside a message; the agent may log to standard error; nothing else on standard output |
| Agent methods | `initialize`, `authenticate`, `session/new`, `session/prompt`; optional `session/load` (`loadSession`), `session/list`, `session/resume`, `session/close`, `session/delete` (`sessionCapabilities.*`), `session/set_mode`, `session/set_config_option`, `logout`; notification `session/cancel` |
| Client methods | `session/request_permission`; optional `fs/read_text_file`, `fs/write_text_file`, `terminal/*`, `elicitation/create`, each only if the client declares it; notification `session/update` |
| Updates (`sessionUpdate`) | `user_message_chunk`, `agent_message_chunk`, `agent_thought_chunk`, `tool_call`, `tool_call_update`, `plan` (and the newer `plan_update`, `plan_removed`), `available_commands_update`, `current_mode_update`, `config_option_update`, `session_info_update`, `usage_update` (`used`, `size`, `cost`), `notice`, `compaction_update`, `compaction_summary_chunk`, `subagent_update`, `session_message`, `session_message_chunk` |
| Stop reasons | `end_turn`, `max_tokens`, `max_turn_requests`, `refusal`, `cancelled` |
| Permissions | options of kind `allow_once`, `allow_always`, `reject_once`, `reject_always`; the answer is `{ outcome: "selected", optionId }` or `{ outcome: "cancelled" }`, and a cancelled turn must answer its open requests `cancelled` |
| Modes and options | `SessionModeState` (`currentModeId`, `availableModes` of `id`, `name`, `description`); `SessionConfigOption` of type `select` (`currentValue`, flat or grouped `options` of `value`, `name`, `description`) or `boolean`, with a `category` of `mode`, `model`, `model_config`, `speed`, `thought_level` or `other`; models also through the unstable `session/set_model` that some agents still use |
| `session/load` | replays the session as `session/update`s (`user_message_chunk`, `agent_message_chunk`, …) and answers after the last; `session/resume` replays nothing |
| `session/list` | optional `cwd` and `cursor`; answers `sessions` of `sessionId`, `cwd`, `title?`, `updatedAt?` (ISO 8601) and `nextCursor?` |
| Registry | a catalogue clients fetch over the network; Peroun does not use it (Non-goals) |

### The library

| Package | Licence | Size and shape |
| --- | --- | --- |
| `@agentclientprotocol/sdk` 2.15.0 (2026-12-11; 2.16.1 current) | Apache-2.0 | 5.3 MiB unpacked, 181 files; peers `zod` 3.25 or 4 and, optionally, an MCP server library; not used (see Approaches) |

### Agent programs

The table's candidates, in the order the original design named the providers, then the open
programs that can drive a model of the owner's choice. "14-day" is the newest release at least 14
days old on 2026-12-26, which `cargo xtask` and the hints pin; none is bundled, so none enters
Peroun's licence lists, and each licence is recorded for the owner.

| Command | Kind | Licence of the program | Installed with | 14-day release | Notes |
| --- | --- | --- | --- | --- | --- |
| `codex-acp` | adapter | Apache-2.0 | `npm` (`@agentclientprotocol/codex-acp`) | 2.14.0 (2026-12-11) | the older `@zed-industries/codex-acp` is deprecated; signs in through its own agent's login |
| `gemini --acp` | native | Apache-2.0 | `npm` (`@google/gemini-cli`) | 0.73.0 (2026-12-08) | loads sessions; models through the unstable `session/set_model`; offers to read files through the client, which Peroun declines |
| `copilot --acp --stdio` | native | proprietary (`SEE LICENSE IN LICENSE.md`) | `npm` (`@github/copilot`) | 1.0.125 (2026-12-11) | the protocol mode is a documented public preview; needs the service's login or the owner's own provider keys |
| `opencode acp` | native | MIT | `npm` (`opencode-ai`) | 1.19.6 (2026-11-17) | |
| `goose acp` | native | Apache-2.0 (P6-S1 confirms) | its own installer or a system package manager | P6-S1 records | |
| `qwen --acp` | native | Apache-2.0 (the repository; the `npm` entry has no licence field) | `npm` (`@qwen-code/qwen-code`) | 0.29.9 (2026-12-10) | the flag was `--experimental-acp` in older releases |
| `vibe-acp` | native | Apache-2.0 | `uv tool install` (`mistral-vibe`) | 3.2.9 (current; P6-S1 records the 14-day release) | |
| `kimi acp` | native | P6-S1 reads it (the package entry has none) | `uv tool install` (`kimi-cli`) | 1.52.0 (current; P6-S1 records the 14-day release) | |

The protocol's site lists about 60 programs. Any of them, and the protocol adapter for the
default agent, runs as a custom agent (Section 1); the default agent itself keeps its native
backend, which gives hooks, rewind, fork, plugins and MCP status that the protocol does not carry.

## Design

### Architecture

```text
Webview                               Rust core                          Sidecar (node)
New session: agent choice  ──► agent_start {agentId} ─► peroun-agents:   session/start {agent}
Chat: plan, sign-in,           resolve row/custom, consent dialog,      acp/backend.ts
  agent modes and options      launch {program, args, name}       ──►     acp/connection.ts
  (lazy cards)             ◄── agent://event (as today, new kinds) ◄──    spawn, frames, caps
Settings → Agents (lazy)   ──► agents_* commands, agents.json            acp/decode.ts, map.ts
Sidebar: agent badge,      ──► list_sessions {agent}                  ─► agent/listSessions
  listed rows → Resume         agents_refresh_history → peroun-index      acp/list.ts
                               Store::replace_listed (SessionSource)      (short-lived process)
                               host: agent pids, ended with the sidecar
```

An ACP session is an ordinary Peroun session: the core's `AgentHost` gives it a key, keeps its
event history, replays it to a reloaded webview and closes it; the chat's reducer folds its
events. What differs lives in the sidecar's `acp/` folder, which turns one agent process into the
`AgentSession` interface, and in `peroun-agents`, which decides which program may run.

### 1. The agent table and custom agents

- **Rows.** `peroun-agents` holds one row per program of the Research table, in that order: an
  id (the command's first word, such as `gemini`), the programs looked for in order, the fixed
  arguments (`--acp`, `acp`, `--acp --stdio`, none for `codex-acp` and `vibe-acp`), the install
  command shown as the hint with the 14-day version pinned, and the licence as recorded. A row
  lands only while the rule in Section 10 holds; P6-S1's E1 checks each.
- **Finding.** Each row's programs are looked for on the login-shell `PATH` (P2-T02), skipping
  relative entries, with `PATHEXT` on Windows, by the same function as the language table's:
  P6-T02 moves it from `peroun-lsp` to `peroun_paths::find_program(names, path, pathext)`, and the
  language table calls it there.
- **Settings → Agents.** Per row: the command in code style, the program found and its path, or
  "Not found" with the hint as a command in code style; "Choose program…" opens the core's own
  file dialog and keeps the choice per row until "Use the default"; "Check" runs the program's
  `initialize` (Section 8) and shows its name, version and what it offers; "Forget" drops the
  consent. The default agent is listed first, without these controls.
- **Custom agents.** "Add agent…" asks for a name (1 to 100 characters, no control characters)
  and arguments (a list of at most 32, each at most 1,024 characters, no NUL, carriage return or
  newline), then opens the core's file dialog for the program, then a native dialog showing the
  full command line, "Add" or "Cancel". Editing a custom agent shows the dialog again; removing
  one asks nothing. At most 32 custom agents. The webview never sends a program path: the core
  keeps it from its own dialog.
- **The settings file.** `agents.json` in the app's config folder holds the chosen programs, the
  custom agents and the consented programs (at most 256 canonical paths); read only up to
  1,048,576 B, written atomically through a temporary file in the same folder; a file that does
  not parse is kept as `agents.json.bad` and Peroun starts with none, saying so once.

### 2. Consent and launching

- **Consent.** The first start of a program, by a session, a "Check" or a history refresh, shows
  a native dialog: "Start `gemini --acp` as an agent? It runs as you, with your environment, can
  read and change files in the folders it works in, and talks to its own service." with "Start"
  and "Cancel", and the program's absolute path below. "Start" adds the canonical path to the
  consented list; a different path (another install, a chosen program) asks again. The webview
  cannot answer it, as with Plan 3's consent for MCP secrets (ADR 0012).
- **Which program runs.** The core resolves `agentId` to a launch: the row's chosen program, else
  the found one, with the row's arguments; or a custom agent's program and arguments. Nothing from
  the webview, a file or an agent becomes a program or an argument. `agentId` absent means the
  default agent, exactly as today.
- **How it starts.** The sidecar starts the program as an argument list with `shell: false`, the
  session's folder as its working folder, the login-shell environment the core gives the sidecar
  without Peroun's own session variables, no connection profile and no secrets, standard input and
  output as pipes and standard error read into a 262,144 B ring. On Unix it starts `detached`, so
  it leads its own process group, and every stop ends the group.
- **Windows.** `node` refuses to start a `.cmd` or `.bat` file without a shell, and most programs
  installed with `npm` are such shims. For those only, the sidecar runs
  `%SystemRoot%\System32\cmd.exe /d /s /c ""<program>" <arg> <arg>"` with
  `windowsVerbatimArguments`, and only when the program path and every argument hold none of
  `" & | < > ^ % ! ( )`, no carriage return or newline and no trailing backslash; an argument with
  a space is quoted. Anything else is refused with "This agent's command cannot be run safely on
  Windows; choose its `.exe` instead". Every program starts with `windowsHide`. A session's stop
  ends the process tree with `%SystemRoot%\System32\taskkill.exe /PID <pid> /T /F`.
- **The core knows every agent process.** The sidecar sends each agent's process id to the core
  (the `agentProcess` event, which the host keeps and never forwards to the webview). When the
  sidecar ends, crashes or is killed, and at quit, the core ends each recorded process tree
  (`killpg` on Unix, `taskkill /T` on Windows), so no agent outlives the app.
- **At most 16** ACP sessions run at once; the 17th start answers "Sixteen agent sessions are
  running; close one first". A listing or "Check" process counts until it ends.
- **Stopping.** Closing the session sends `session/close` when the agent offers it (5 s), then
  closes the agent's input, then 1 s later `SIGTERM` to the group (`taskkill /T /F` on Windows),
  then 1 s later `SIGKILL`. At quit every agent skips `session/close` and gets the other steps at
  the same time, so all stop within 3 s after the core asks the sidecar to close.

### 3. The connection

- **Reading.** The sidecar reads the agent's standard output as bytes and splits on `\n` (a `\r`
  before it is dropped). A message longer than 8,388,608 B before its newline stops the agent with
  "The agent sent a message too large", counted before the bytes are kept; a line that is not
  valid UTF-8 or not a JSON object is dropped and counted in the agent's log; 100 such lines in a
  session stop the agent with "The agent sent malformed messages". Only one partial line is kept.
- **Messages.** A response with an id Peroun did not send is dropped; a request from the agent is
  answered by Section 5; a notification other than `session/update` is dropped and logged. Every
  message is decoded into Peroun's own capped types (the limits below): lists keep their first N
  entries, strings their first N characters (cut at a character boundary), control characters
  other than tab and newline are removed, unknown fields are ignored, and a value of the wrong
  type makes that one entry absent, never the whole message.
- **Writing.** Peroun's messages go through one writer; when more than 16,777,216 B wait in the
  pipe (an agent that stopped reading), the agent is stopped with "The agent stopped reading". No
  caller waits on the pipe.
- **Time limits.** `initialize` 30 s, `session/new` 60 s, `session/load` 120 s, `session/resume`
  60 s, `session/set_mode`, `session/set_config_option` and `session/set_model` 10 s,
  `authenticate` 300 s (the owner signs in on the agent's own page), `session/list` 30 s for all
  its pages, `session/close` 5 s. A `session/prompt` has no limit of its own; after
  `session/cancel` the agent has 10 s to answer it, else Peroun ends the turn as cancelled, notes
  "The agent did not stop; it was ended" and stops the agent.
- **Versions.** Peroun sends `protocolVersion: 1`; an answer other than 1 stops the agent with
  "This agent speaks protocol version N; Peroun speaks 1".
- **What Peroun declares.** `clientCapabilities: { fs: { readTextFile: false, writeTextFile: false
  }, terminal: false }` and `clientInfo: { name: "peroun", title: "Peroun", version }`; nothing
  else, so the agent uses its own tools.

### Limits

| What | Limit |
| --- | --- |
| A message from the agent | 8,388,608 B before its newline |
| Bytes waiting to be written to the agent | 16,777,216 B |
| Standard error kept | the last 262,144 B, shown by "Show output" |
| Malformed lines before the agent is stopped | 100 a session |
| Text of one message chunk | 1,048,576 characters (the rest dropped) |
| Reply text and thoughts kept per turn | 4,194,304 characters, then one notice "The reply is too long to show in full" |
| Tool calls per turn | 2,000, then one notice and later calls dropped |
| A tool call's title | 500 characters |
| Content items of one tool call | 64 |
| A diff's old or new text | 2,097,152 characters each; a larger diff shows its path and "too large to show" |
| A tool call's locations | 50, each path 4,096 characters |
| A tool call's raw input as JSON | 65,536 characters, else left out |
| A tool result's text | 65,536 characters |
| Plan entries | 200, each 1,000 characters |
| Commands | 500; name 100, description 500, input hint 200 characters |
| Modes | 50; id 64, name 100, description 500 characters |
| Configuration options | 50; values per option 200 (groups flattened); id and value 200, name 200, description 500 characters |
| Sign-in methods | 10; id 64, name 100, description 500 characters |
| Permission options | 10; name 100 characters |
| Open permission requests per session | 32; more are answered `cancelled` |
| A notice | 2,000 characters |
| Agent name and version | 100 characters each |
| Listed sessions | 5,000 per agent over at most 20 pages; title 500, folder 4,096 characters |
| Session ids | `^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$`; others are dropped and counted |
| Unknown update kinds | one `other` event per kind per turn, the rest counted in the turn's end |

### 4. Sessions and turns

- **Starting.** `session/start` with an `agent` launch starts the process, sends `initialize`
  and answers once the agent has answered it, so the host's own request time-out still holds;
  the session itself then opens in the background: `session/new` with the session's folder and an
  empty `mcpServers` list (the agent keeps its own servers), or with `resumeId`, `session/load`
  when the agent offers `loadSession`, else `session/resume` when it offers that, else a new
  session with the notice "This agent cannot reopen sessions; this is a new one". It then sends
  `ready`. A failure sends `error` and `closed`.
- **Resume ids.** For an ACP session the host checks a resume id against the protocol's pattern
  in the Limits table, not the default agent's.
- **Prompts.** Text becomes a `text` block; images become `image` blocks when the agent declared
  `promptCapabilities.image`, else the prompt is refused with `promptBlocked` "This agent does not
  take images"; files and folders the owner attached arrive as the mentions the core already
  writes into the text (Plan 3c) and stay text. Peroun's queue (Plan 3c) holds prompts while a
  turn runs, as today. Slash commands are sent as the prompt's text, as the protocol says.
- **Interrupt.** `session/cancel`, every open permission request answered `cancelled` (and
  `requestCancelled` sent), then the 10 s rule of Section 3.
- **Closing.** Section 2's steps; the session's last event is `closed` with the reason.

How each update becomes Peroun's events (`protocol.ts`; the new kinds are in Interfaces):

| From the agent | To the chat |
| --- | --- |
| `initialize` and the session's answer | `ready` with `agentSessionId` (the protocol's `sessionId`), `model` (the current model option's name, or ""), `permissionMode` (the current mode id, or ""), `cwd`, `mcpServers: []`, `slashCommands: []`, `agent` (name and version) and `features`; then `agentModes`, `configOptions` and `models` when the agent offers them |
| `user_message_chunk` (a replay) | one `userMessage` per run of consecutive chunks |
| `agent_message_chunk`, `agent_thought_chunk` | `textDelta` (with `thinking: true` for thoughts), coalesced by the sidecar's delta buffer; when the run ends (a tool call, a user chunk, the turn's end) an `assistantMessage` with the run's `text` and `thinking` blocks |
| `tool_call` | an `assistantMessage` of one `toolUse` block: `id` the tool call id, `name` and `input` as below |
| `tool_call_update` | `toolUpdate` with the new `name` and `input` when its title, kind, content or locations change; `toolResult` once, when its status becomes `completed` or `failed`, with the text of its content and `isError` for `failed` |
| `plan`, `plan_removed` | `plan` with all entries (a plan replaces the last one), or none |
| `available_commands_update` | `commands` |
| `current_mode_update` | `modeChanged` and `agentModes` |
| `config_option_update`, and the answer to `set_config_option` | `configOptions`, and `models` when an option has the category `model` |
| `usage_update` | `contextUsage` (`used`, `size`); a cost in `USD` is kept for the turn's end |
| `notice` | `notice` |
| `session/prompt`'s answer | `turnEnd`: `isError` for `refusal`, `max_tokens` and `max_turn_requests`, with "The agent refused", "The agent reached its token limit" or "The agent reached its turn limit"; `costUsd` when known; a count of unknown updates when there were any |
| any other update kind, `plan_update` included | `other` with the kind (Limits) |
| the process ending | `error` with the reason and the last 2,000 characters of standard error kept for "Show output", then `closed` |

**Tool calls as tool cards.** The chat's tool card reads a tool's `name` and `input`, so the
sidecar maps each call onto the names the card already draws: kind `read` → `Read`, `edit` →
`Edit`, `delete` → `Delete`, `move` → `Move`, `search` → `Search`, `execute` → `Run`, `think` →
`Think`, `fetch` → `Fetch`, `switch_mode` → `Mode`, anything else → `Tool`. The input holds
`title`, `file_path` (the first location's or diff's path), `command` (the title, for `execute`),
and the call's diffs: one diff with old text is `Edit` with `old_string` and `new_string`, one
without old text is `Write` with `content`, several are `MultiEdit` with `edits`; diffs of other
paths are named in the title. The card's summary falls back to `title` (P6-T11's one-line change).
P6-S1's E3 checks every shape in the test DOM.

**Features.** `ready.features` lists what the session can do: `images` (from the prompt
capabilities), `agentModes`, `options`, and for the default agent also `rewind`, `fork`, `mcp`,
`plugins`, `tasks` and `effort`. A `ready` without `features` (the default agent before Plan 6)
means all of them. The chat hides an action its session's features leave out.

### 5. What the agent may ask

- **`session/request_permission`** becomes `permissionRequest`: `requestId` Peroun's own,
  `toolName` and `input` from the request's tool call mapped as in Section 4, `canAllowAlways`
  when an option of kind `allow_always` is offered. The owner's answer picks the option:
  "Allow once" → the first `allow_once` option, "Allow always" → the first `allow_always`,
  "Deny" → the first `reject_once`, else the first `reject_always`; when the wanted kind is not
  offered the card offers only what is. A request for a session that is not Peroun's, or with no
  options, is answered `cancelled`. A permission's optional message is not sent (the protocol has
  no field for it).
- **Everything else** (`fs/*`, `terminal/*`, `elicitation/create`, and any method the protocol
  adds) is answered "method not found" (`-32601`) and logged. Peroun never runs a command an agent
  names.

### 6. Modes, models and options

- **Modes.** A session's `modes` (from its answer or `current_mode_update`) become `agentModes`;
  the composer's mode menu then lists the agent's modes by name, with their descriptions as
  tooltips, in the neutral colour, and picking one sends `session/set_mode`. Peroun never sends a
  mode the agent did not list, and never picks one by itself: a session starts in the agent's own
  default.
- **Models.** A configuration option of category `model` becomes `models` (each value a
  `ModelOption` with no effort levels) and the composer's model picker sends
  `session/set_config_option` for it. An agent with no such option but the unstable `models`
  field (`availableModels`, `currentModelId`) gets the same picker through `session/set_model`.
- **Other options.** Every other option (`select` or `boolean`, any category) appears in an
  "Options" menu beside the model picker (a lazy chunk); a change sends
  `session/set_config_option`, and the agent's answer, the full list, replaces the menu.

### 7. Signing in

When `session/new` (or load, or resume) fails with the protocol's "authentication required"
error, the sidecar sends `authRequired` with the agent's `authMethods`. The chat shows a sign-in
card: each method's name and description and a "Sign in" button, and the line "Or sign in with
the agent's own command in a terminal, then try again", with "Try again". "Sign in" sends
`authenticate` with that method's id (300 s; the agent may open its own page in the browser),
then opens the session again; "Try again" only opens it again (the same command with an empty
method id). Prompts wait in the queue
meanwhile. Peroun stores nothing of the sign-in.

### 8. Describing an agent

`agent/describe` starts the program (after consent), sends `initialize`, stops it and answers
the agent's name and version, the protocol version, whether it loads, lists, resumes and closes
sessions, whether it takes images, and its sign-in methods. Settings → Agents shows it after
"Check"; nothing describes an agent by itself.

### 9. History

- **`SessionSource`.** `peroun-index` gains the trait `SessionSource`: an agent id and a `sync`
  into the store. The existing file indexer is the default agent's source; `Listed` is the
  protocol's, holding the rows one listing returned. Plan 6b adds file readers behind the same
  trait.
- **Listing.** `agents_refresh_history(agentId)` resolves the agent (consent first), asks the
  sidecar's `agent/listSessions`, which starts the program, sends `initialize` and, when the agent
  offers `sessionCapabilities.list`, pages `session/list` with no `cwd` (Limits), then stops it.
  The store replaces that agent's listed rows in one transaction: id `acp:<agent>:<sessionId>`,
  the folder as `cwd` and `project_cwd`, the title or "(untitled)", the last activity parsed from
  ISO 8601, and the title in the search index. An agent that does not list answers "This agent
  does not list its sessions", and its rows stay as they were.
- **When.** Only on the owner's action ("Read sessions" in Settings → Agents, "Refresh agent
  sessions" in the sidebar's menu) and after an ACP session of that agent closes. Never at start,
  on a timer, or for an agent without consent.
- **In the sidebar.** Listed rows sit with the folder's other sessions, newest first, each with
  the agent's command as a small badge in code style; search finds them by title. Opening one
  shows a panel (a lazy chunk), "This agent's history opens by resuming the session", with
  "Resume", which starts a session of that agent with the protocol's session id as `resumeId`;
  the agent replays it into the chat. Sessions Peroun ran show the badge too, from the live list.
- **Rows.** `SessionRow` gains `agent` (the default agent's rows keep theirs), `agentSessionId`
  (the id the agent knows) and `listed`; `ListQuery` gains `agent` as a filter.

### 10. When an agent row lands

A row joins the table only while all of these hold, checked by P6-S1's E1 on macOS and in the
Linux container: its licence and terms are read and recorded, and its terms do not forbid running
it from another program (its protocol mode is documented by its makers); it installs with one
command of a tool the system already has (`npm`, `uv`, a system package manager or its own
installer); started from the row's command it answers `initialize` with `protocolVersion: 1`;
and its `session/new` either answers or asks to sign in while Peroun declares no client
capabilities. No probe or test sends a prompt or reaches a model. A program that fails one moves
to Plan 6b with the reason, and the owner can still run it as a custom agent.

### 11. The UI

- **New session.** The dialog gains "Agent" above "Connection": "Default agent", then each row
  whose program is found (its command, such as `gemini --acp`), each custom agent by its name, and
  rows not found, disabled, with "(not found)". The last choice is remembered in the window's
  storage. With an agent other than the default, "Connection" is disabled with the line "Only the
  default agent uses connection profiles; this agent uses its own configuration".
- **Which agent.** A session's tab tooltip, the status strip and the session menu name its agent's
  command; the default agent shows nothing new.
- **Chat.** The reducer folds `toolUpdate` into the tool's item; `plan` shows as a plan list (a
  lazy chunk) under the turn, each entry with its status as text and a mark, not colour alone;
  `authRequired` shows the sign-in card (lazy); `agentModes` and `configOptions` drive the
  composer's menus (the options menu lazy); actions outside `features` are hidden.
- **Settings → Agents** is a lazy chunk at the end of Settings, after Language servers.
- In-app text names no product or brand; an agent appears as its command in code style, or as the
  name the owner gave a custom agent.

## Interfaces

The exact signatures live in the task files; P6-T02 adds every one of them as types, stubs and
slots before the lanes start. Names here are binding.

### Sidecar protocol (`sidecar/src/protocol.ts`)

| Method | Params | Result | Task |
| --- | --- | --- | --- |
| `initialize` | — | `{ protocolVersion: 1, backends: ["claude", "acp"] }` | P6-T02 |
| `session/start` | as today; `claudePath` only without `agent`; `agent?: AgentLaunch` | `{ sessionKey }` | P6-T04 |
| `session/setAgentMode` | `sessionKey`, `modeId` | `{}` | P6-T05 |
| `session/setConfig` | `sessionKey`, `configId`, `value: string \| boolean` | `{}` | P6-T05 |
| `session/authenticate` | `sessionKey`, `methodId` | `{}` | P6-T05 |
| `agent/listSessions` | `agent: AgentLaunch`, `cwd: string` | `Listing` | P6-T06 |
| `agent/describe` | `agent: AgentLaunch`, `cwd: string` | `AgentDescription` | P6-T06 |

`session/setModel` on an ACP session sends `set_config_option` or `set_model` (Section 6);
`session/setMode`, `setEffort`, `mcp*`, `reloadPlugins`, `rewindFiles`, `fork`, `stopTask` and
`backgroundTasks` answer "method not found" for it, as for any backend without them. `cwd` for the
two `agent/` methods is the folder the short-lived process runs in (the app's data folder).

```ts
type AgentLaunch = { program: string; args: string[]; name: string };   // program absolute
type Feature = "images" | "agentModes" | "options" | "rewind" | "fork" | "mcp" | "plugins"
  | "tasks" | "effort";
type AgentMode = { id: string; name: string; description: string | null };
type ConfigValue = { value: string; name: string; description: string | null };
type ConfigOption =
  | { type: "select"; id: string; name: string; description: string | null;
      category: string | null; current: string; values: ConfigValue[] }
  | { type: "boolean"; id: string; name: string; description: string | null;
      category: string | null; current: boolean };
type AuthMethod = { id: string; name: string; description: string | null };
type PlanEntry = { content: string; priority: "high" | "medium" | "low";
  status: "pending" | "inProgress" | "completed" };
type ListedSession = { sessionId: string; cwd: string; title: string | null;
  updatedMs: number | null };
type Listing = { supported: boolean; sessions: ListedSession[]; truncated: boolean;
  dropped: number };
type AgentDescription = { protocolVersion: number; name: string | null; version: string | null;
  loadSession: boolean; listSessions: boolean; resumeSession: boolean; closeSession: boolean;
  images: boolean; authMethods: AuthMethod[] };
```

`AgentEvent` gains these kinds, and `ready` gains `agent?: { name: string; version: string }`
and `features?: Feature[]`:

```ts
  | { kind: "toolUpdate"; toolUseId: string; name: string; input: unknown }
  | { kind: "plan"; entries: PlanEntry[] }
  | { kind: "agentModes"; current: string | null; modes: AgentMode[] }
  | { kind: "configOptions"; options: ConfigOption[] }
  | { kind: "authRequired"; methods: AuthMethod[] }
  | { kind: "agentProcess"; pid: number }                 // the core keeps it; never forwarded
```

`AgentSession` gains `setAgentMode?(modeId)`, `setConfig?(configId, value)` and
`authenticate?(methodId)`; `StartParams` gains `agent?: AgentLaunch` and its `claudePath` becomes
optional (required without `agent`).

### IPC commands (Rust core)

| Command | Arguments | Answer | Task |
| --- | --- | --- | --- |
| `agents_list` | — | `AgentList` | P6-T07 |
| `agents_pick_program` | `id` | `string \| null` | P6-T07 |
| `agents_clear_program` | `id` | `()` | P6-T07 |
| `agents_add_custom` | `name`, `args` | `AgentInfo \| null` (null: a dialog was cancelled) | P6-T07 |
| `agents_update_custom` | `id`, `name`, `args` | `AgentInfo \| null` | P6-T07 |
| `agents_remove_custom` | `id` | `()` | P6-T07 |
| `agents_forget` | `id` | `()` | P6-T07 |
| `agents_describe` | `id` | `AgentDescription` | P6-T08 |
| `agents_refresh_history` | `id` | `HistoryReport` | P6-T09 |
| `agent_set_agent_mode` | `key`, `modeId` | `()` | P6-T08 |
| `agent_set_config` | `key`, `configId`, `value: string \| boolean` | `()` | P6-T08 |
| `agent_authenticate` | `key`, `methodId` | `()` | P6-T08 |

`agent_start`'s request gains `agentId?: string`; `LiveSession` gains `agentId: string | null`;
`list_sessions`' `ListQuery` gains `agent?: string | null`; `SessionRow` gains `agent: string`,
`agentSessionId: string` and `listed: boolean`.

### Shared types (TypeScript; Rust mirrors them with `serde(rename_all = "camelCase")`)

```ts
type AgentInfo = { id: string; name: string; command: string; found: string | null;
  chosen: string | null; hint: string | null; licence: string | null; custom: boolean;
  consented: boolean };
type AgentList = { agents: AgentInfo[]; notice: string | null };  // notice: settings were reset
type HistoryReport = { supported: boolean; count: number; truncated: boolean; dropped: number };
```

`name` is the row's command (`gemini --acp`) or a custom agent's name; `command` the full command
line shown in code style; `hint` the install command (rows only).

### Rust (`peroun-agents`, `peroun-paths`, `peroun-index`)

```rust
pub struct AgentRow { pub id: &'static str, pub programs: &'static [&'static str],
    pub args: &'static [&'static str], pub hint: &'static str, pub licence: &'static str }
pub fn rows() -> &'static [AgentRow];
pub struct CustomAgent { pub id: String, pub name: String, pub program: PathBuf,
    pub args: Vec<String> }
pub struct AgentSettings { pub chosen: BTreeMap<String, PathBuf>, pub custom: Vec<CustomAgent>,
    pub consented: BTreeSet<PathBuf> }
pub struct Launch { pub agent_id: String, pub name: String, pub program: PathBuf,
    pub args: Vec<String> }
pub enum Resolved { Ready(Launch), NeedsConsent(Launch), NotFound { hint: String }, Unknown }
pub fn resolve(s: &AgentSettings, id: &str, path: &OsStr, pathext: Option<&OsStr>) -> Resolved;

// peroun-paths
pub fn find_program(names: &[&str], path: &OsStr, pathext: Option<&OsStr>) -> Option<PathBuf>;

// peroun-index
pub trait SessionSource { fn agent(&self) -> &str;
    fn sync(&mut self, store: &mut Store) -> anyhow::Result<SyncReport>; }
pub struct ListedSession { pub session_id: String, pub cwd: String, pub title: Option<String>,
    pub updated_ms: Option<i64> }
pub struct Listed { pub agent: String, pub rows: Vec<ListedSession> }   // a SessionSource
impl Store { pub fn replace_listed(&mut self, agent: &str, rows: &[ListedSession])
    -> Result<usize>; }
```

## Constraints

- Initial JS ≤ 170 KiB gzip -9 and CSS ≤ 20 KiB (the existing gate). The plan adds at most
  1.5 KiB of initial JS: about 0.5 KiB in P6-T02 (the slots, the new event kinds' types, the
  wrappers), 0.4 KiB in P6-T10 (the agent choice's routing, the badge, the status line) and
  0.6 KiB in P6-T11 (the reducer's new cases, the features check, the card's title fallback). As
  Plans 4 and 5 ruled, the shares are guidance; the gate and the plan cap, 0.8.0's initial JS plus
  1,536 B as P6-S1's M1 measures it, are binding. When 0.8.0 leaves less than 1,536 B under the
  gate, P6-T02 first moves the part M1 names into a lazy chunk.
- Lazy chunks, each declared in `app/ui/lazy-chunks.d/` (KiB gzip): `AgentSettings` 4,
  `AgentPlan` 2, `SignInCard` 2, `AgentOptions` 3, `ListedSession` 2, and `agentsShared` 2 for the
  lazy-only wrappers in `agents/agentsApi.ts` when the bundler splits them out; `NewSessionDialog`
  keeps 3 and `SettingsView` 3 unless M1 rules otherwise.
- No new runtime dependency in the sidecar or the UI. Rust: one new crate, `peroun-agents`
  (`serde`, `serde_json`, `tempfile` 3 for the atomic write, and `peroun-paths` by path, all
  already in `Cargo.lock`); the app gains it by path. All added by P6-T02, so no lane edits a
  manifest or a lock file. `cargo deny`, the licence lists and the notices pass unchanged.
- The CSP does not change; nothing new loads from outside the app.
- Light and dark themes from existing tokens; AA contrast; colour never the only signal.
- macOS, Windows and Linux; OS-specific code only in `#[cfg]` modules or the sidecar's
  `acp/windows.ts`; paths through `Path` in Rust and `node:path` in the sidecar; CRLF tolerated.
- In-app and public text names no product or brand; agents appear as commands in code style.
- Synthetic test data only. Tests use the fake agent `fixtures/acp/fake-agent.mjs` (P6-S1),
  never a real agent program or a model.
- Blind-test TDD with the exact interfaces of each task file; task ids never in code.
- No lane edits a crate root or a shared sidecar file: `peroun-agents`' `lib.rs` declares every
  lane's module, `sidecar/src/acp/` holds one file per lane's part, and `server.ts` routes every
  new method from P6-T02 on (per-lane exports).

## Tests

Each task file lists its tests by name. In outline:

- **Connection:** split, joined and CRLF lines; a line of 8,388,609 B refused before it is kept;
  malformed lines counted and the 100th stopping the agent; unknown response ids; requests
  answered "method not found"; time-outs; a writer that backs up past 16 MiB; standard error kept
  to its ring; stop steps and process groups on Unix; the Windows command rule and `taskkill` (run
  on the Windows CI runner); the version check.
- **Sessions and turns:** new, load (replay), resume and the fallback; every update kind's mapping;
  caps on every string and list; coalesced deltas; tool calls with one, several and too large
  diffs; tool results; plans; usage and cost; stop reasons; unknown kinds counted; interrupt with
  open permissions and the 10 s rule; images refused without the capability; a crash mid-turn.
- **Requests and options:** each permission answer's option, missing kinds, too many open
  requests; modes, model options, the unstable model field, other options; sign-in methods,
  `authenticate` and the retry.
- **Listing and describing:** pages, caps, bad ids and dates, an agent that does not list, the
  time limit, the process always stopped.
- **Core:** the table's rows and lookup through `find_program`; settings read, caps and atomic
  write; custom agents' validation; consent before any start, per path, asked again for a new
  path; resolve answers; the host's launch, the per-session agent id, the pid list ended with the
  sidecar, the 16-session cap, the ACP resume id pattern; listed rows replaced per agent, searched
  by title, filtered by agent, never mixed with the default agent's files.
- **UI:** the agent choice and the disabled connection; badges and status; listed rows' resume
  panel; `toolUpdate`, plans, the sign-in card, agent modes, model and options menus; hidden
  actions by features; Settings → Agents against mocked commands; every lazy chunk boundary.
- **End to end and visual (P6-T13):** the browser demo shows an ACP session's turn, a plan, a
  permission, the sign-in card, the options menu, the new session dialog and Settings → Agents at
  three sizes in both themes; a fresh load holds none of the new chunks; no request outside the app.

## Decisions

Made by the coordinator on 2026-12-26 under the owner's delegation; each is decision — why — cost
if wrong. Licences are as read on 2026-12-26; P6-S1 confirms them.

1. **The protocol client is a second backend in the sidecar.** — The session table, the events,
   the host's history and the chat already fit the protocol's concepts (ADR 0003); only process
   supervision needs new care (Decisions 14 and 15). — A client in the core later would move
   `acp/` into Rust; the core's and the UI's interfaces stay.
2. **An own bounded client, not `@agentclientprotocol/sdk` (Apache-2.0, 2.15.0).** — No dependency
   or peer (`zod`), no release train of 14 versions in five weeks, and the byte limits Plan 5
   proved for language servers. — Peroun follows new protocol shapes by hand; P6-S1's M2 may show
   the library bounds its input, and a later plan can adopt it behind `acp/connection.ts`.
3. **Protocol version 1 only.** — The only version there is; one integer, negotiated at
   `initialize`. — A version 2 agent is refused with a clear line until Peroun learns it.
4. **One agent process per session, at most 16 at once.** — A crash, flood or stuck turn stays in
   one tab, and a stop is a process stop. — More memory per session than one process per agent.
5. **Peroun declares no client capabilities: no `fs`, no `terminal`, no elicitation.** — The
   agent's own tools already read and write the folder and run commands; serving them through
   Peroun would need its write rule (ADR 0014) and terminal tabs bound to an agent. — An agent that
   needs them cannot run until Plan 6b; P6-S1's E1 checks the table's.
6. **The agent table holds eight rows, in this order: `codex-acp` (Apache-2.0), `gemini --acp`
   (Apache-2.0), `copilot --acp --stdio` (proprietary, its makers' licence and terms; protocol mode
   in public preview), `opencode acp` (MIT), `goose acp` (Apache-2.0), `qwen --acp` (Apache-2.0),
   `vibe-acp` (Apache-2.0) and `kimi acp` (licence to be read by P6-S1).** — The providers the
   original design named come first, then open programs that can drive any model, the owner's
   local ones included; each documents its protocol mode, so running it from Peroun is its makers'
   intended use. None is bundled, so no licence enters Peroun's lists. — A row whose terms turn
   out to forbid it moves to Plan 6b by Section 10's rule; the owner can still add it as a custom
   agent.
7. **No chat with a model without an agent program: not here, not in a Plan 6b.** — It would make
   Peroun itself call a service, against "the app makes no network calls", and bring keys and
   terms into the app; agent programs in the table already chat with any model the owner sets up.
   — An owner who wants only a plain chat installs one more program.
8. **No agent registry.** — It is a catalogue fetched over the network. — Agents outside the table
   are added by hand as custom agents.
9. **Custom agents: the program from the core's dialog, the arguments typed by the owner, the
   whole command line confirmed in a native dialog.** — "Any agent the owner installs" needs it,
   and the webview never names a program; the native dialog is a step the page cannot take. — One
   dialog more per custom agent; arguments are capped at 32 of 1,024 characters.
10. **Consent once per program path, in a native dialog; not per folder.** — Starting a session is
    already an explicit choice of folder; what is new is running a newly installed program with
    the owner's environment and keys, which is per program. A new path (an update elsewhere, a
    chosen program) asks again. — A consented agent can be started in any folder from the dialog.
11. **The default agent keeps its native backend; its protocol adapter is not a row.** — The
    native backend carries hooks, rewind, fork, plugins, MCP status and the owner's settings
    precedence, which the protocol does not. — The adapter runs only as a custom agent.
12. **The agent is its own choice in the new session dialog; connection profiles stay the default
    agent's.** — Profiles are settings and keys for one agent's service; every other agent keeps
    its own configuration. — A profile per agent, if the owner wants one, is a later change of the
    profile kinds.
13. **An agent runs with the login-shell environment, without Peroun's session variables, profiles
    or secrets.** — The same environment as the owner's terminal, where the agent's own keys live.
    — An agent configured only through a profile-like setting must be configured in its own files.
14. **On Windows a `.cmd` or `.bat` program runs through `cmd.exe /d /s /c` only when its path and
    arguments hold no shell syntax; anything else is refused.** — `node` cannot start such shims
    without a shell, and a strict character rule is the only safe quoting. — A program installed
    under a path with `&` or `%`, or a custom argument with them, needs its `.exe`.
15. **The core keeps every agent's process id and ends the trees with the sidecar and at quit.** —
    `node` has no job objects, and a process group outlives a killed sidecar. — A process the
    agent starts in a new group of its own escapes on Unix (P6-S1's E5 records the table's).
16. **On Unix each agent leads its own process group; a stop ends the group.** — The agent's
    shells and tools end with it. — None known.
17. **Exact limits for every message, string and list (the Limits table), 8,388,608 B a message.**
    — Untrusted output; a diff of a large file fits; the sidecar never holds more than one partial
    line. — A tool call carrying a larger file shows "too large to show".
18. **A hundred malformed lines stop the agent.** — One bad line is noise, a stream of them is a
    broken or hostile program. — An agent that logs to standard output is stopped; its makers'
    protocol forbids that.
19. **Tool calls map onto the tool card's existing names and inputs; no new card.** — The card's
    diff view, file links and status already serve them, for a one-line change. — Kinds the card
    does not know show as `Tool` with their title.
20. **Plans are their own lazy card.** — The protocol's plan is a list of entries with statuses,
    replaced as a whole, unlike the default agent's plan approval. — 2 KiB more for ACP sessions.
21. **The composer lists the agent's own modes, sends only listed ones, and starts every session in
    the agent's default.** — The agent owns its modes; Peroun never chooses one. — An agent's mode
    that approves everything is offered by name, as the agent offers it; Peroun's own rule never
    to offer the default agent's bypass mode does not extend to modes it cannot interpret.
22. **Models through configuration options of category `model`; the unstable `session/set_model`
    only when an agent has no such option.** — The stable shape first; at least one table program
    still uses the unstable one. — When the unstable method changes, its picker breaks for those
    agents until Peroun follows.
23. **Other configuration options in a lazy "Options" menu.** — Agents offer speed and thought
    levels in this shape, and the generic menu needs no per-agent code. — 3 KiB more on use.
24. **`authenticate` only when the owner presses "Sign in"; no terminal sign-in.** — Signing in may
    open a page; it must be the owner's act. Terminal sign-in needs a client capability Plan 6
    does not declare. — An agent that signs in only through a terminal method is signed in with its
    own command in a terminal tab.
25. **Permission answers pick the first option of the matching kind; the deny message is not
    sent.** — The protocol has kinds, not fixed buttons, and no message field. — An agent with two
    options of one kind gets the first.
26. **Resuming uses `session/load`, else `session/resume`, else a new session with a notice.** —
    Load replays history, which a reopened tab needs; resume continues where the chat already holds
    it. — An agent with neither cannot reopen; the notice says so.
27. **History through `session/list` into Peroun's index, by title only, read on the owner's action
    and after a session of that agent closes.** — No format to parse, no file of the agent's read;
    starting an agent is never done behind the owner's back. — No full-text search in those
    sessions; listings go stale until refreshed.
28. **`SessionSource` lands now, with two sources: the default agent's files and the protocol's
    listings.** — Plan 6b's file readers then add a source, not a new path through the app. — A
    small trait with two implementations for now.
29. **Listed rows are kept apart: `acp:<agent>:<sessionId>` ids, a `listed` flag, replaced per agent
    in one transaction.** — A listing can never touch the default agent's rows or another agent's.
    — None known.
30. **Opening a listed session resumes it; there is no read-only transcript of it.** — A transcript
    would start the agent anyway, through `session/load`. — Looking at an old session starts the
    agent.
31. **`mcpServers` is always empty.** — The agent keeps the servers it configured; Peroun's MCP view
    manages the default agent's. — An owner who wants the same servers configures them in each
    agent (Plan 6b may pass them).
32. **`ready.features` names what a session can do, and the chat hides the rest; an absent list
    means all.** — The default agent's backend needs no change, and ACP sessions show no buttons
    that would fail. — A feature added to the default agent later must keep the absent-means-all
    rule.
33. **After `session/cancel` the agent has 10 s; then Peroun ends the turn and stops the agent.** —
    The protocol requires the agent to answer; a stuck one must not hold the tab. — A slow but
    honest agent loses its process; the next prompt starts it again with `session/load`.
34. **`find_program` moves to `peroun-paths`; the language table and the agent table share it.** —
    One lookup rule for every program Peroun runs. — None known.
35. **`agents.json` is its own settings file.** — The agent table, consent and custom agents are not
    editor or profile settings, and a damaged file then affects only agents. — One file more.
36. **No test or probe sends a prompt to a real agent or reaches a model.** — Tests use the fake
    agent; the probe's real programs answer only `initialize` and `session/new`. — Real agents'
    turn shapes are first seen in the manual checks (P2-T16 rows, P6-T13).
37. **Release 0.9.0.** — Plan 6 is the next minor version after the editor's 0.8.0. — None known.

## Amendments from P6-S1

None yet. P6-S1 lists each ruling here with the passage it changes.

## Plan 6b

Planned as P6-T14, detailed after 0.9.0 from what the owner asks for after using other agents:

- A `SessionSource` that reads an agent's own history files, where its makers document the
  format, for full-text search and a transcript that does not start the agent.
- Offering the agent Peroun's file system (`fs/read_text_file` with unsaved editor text,
  `fs/write_text_file` through the editor's write rule) and terminal (`terminal/*` in Peroun's
  terminal tabs).
- Questions through elicitation; terminal-based sign-in methods; logging out.
- Passing Peroun's MCP server list to an agent; more folders for a session
  (`additionalDirectories`); a session's title from the agent; deleting an agent's sessions.
- Subagent sessions, compaction notices and session messages shown as their own items.
- Any table row that Section 10's rule stopped, with its reason.
