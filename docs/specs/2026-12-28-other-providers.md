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
   list has an exact limit, checked before it grows; so do the bytes and the count of the events
   one agent makes Peroun send and keep, so no event is ever too large for the core to read; a
   program that floods, stalls or stops reading is stopped, never waited on.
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
versions between 2026-11-18 and 2026-12-24. It validates shapes, and its stream reader bounds a
line before buffering it (`maxMessageBytes`, 32 MiB by default; P6-S1's M2), but its client side
adds 143 KiB to a bundle, most of it `zod`. An own client is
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
| `@agentclientprotocol/sdk` 2.15.0 (2026-12-11; 2.16.1 current) | Apache-2.0 | 5.3 MiB unpacked, 181 files; peers `zod` 3.25 or 4 and, optionally, an MCP server library; its stdio reader bounds a line (`maxMessageBytes`, default 32 MiB); its client side bundles to 146,868 B with `zod` (P6-S1's M2); not used (see Approaches) |

### Agent programs

The table's candidates, in the order the original design named the providers, then the open
programs that can drive a model of the owner's choice. "14-day" is the newest release at least 14
days old on 2026-12-26, which `cargo xtask` and the hints pin; none is bundled, so none enters
Peroun's licence lists, and each licence is recorded for the owner.

| Command | Kind | Licence of the program | Installed with | 14-day release | Notes |
| --- | --- | --- | --- | --- | --- |
| `codex-acp` | adapter | Apache-2.0 | `npm` | 2.14.1 (2026-12-12; P6-S1) | signs in through its own agent's login; at start its own `git` children reach a code host (P6-S1's E1) |
| `gemini --acp` | native | Apache-2.0 | `npm` | 0.73.0 (2026-12-08) | loads sessions but does not list them; models through the unstable `session/set_model`; offers to read files through the client, which Peroun declines |
| `copilot --acp --stdio` | native | proprietary (`SEE LICENSE IN LICENSE.md`) | `npm` | 1.0.125 (2026-12-11) | the protocol mode is a documented public preview; needs the service's login or the owner's own provider keys |
| `opencode acp` | native | MIT | `npm` | 1.19.6 (2026-11-17) | opens a session without signing in; its mode and model are configuration options; it listens on `127.0.0.1:4096` (P6-S1's E1) |
| `goose acp` | native | Apache-2.0 | its own installer | 1.63.0 (2026-12-10) | not in the table: Plan 6b (P6-S1's E1 ruling 5) |
| `qwen --acp` | native | Apache-2.0 (the repository and the package's `LICENSE`; the `npm` entry has no licence field) | `npm` | 0.29.10 (2026-12-12; P6-S1) | the flag was `--experimental-acp` in older releases |
| `vibe-acp` | native | Apache-2.0 | `uv` | 3.2.3 (2026-12-11; P6-S1) | |
| `kimi acp` | native | MIT | `npm` | 2.10.0 (2026-12-10; P6-S1) | the `uv` package of the same command is archived and never answers (P6-S1's E1 ruling 6) |

Package names appear only inside install commands, in code style, in P6-S1's spike document and
in `docs/verification/plan-6.md`'s agents table (Decision 53); in-app text names the program's
command and the tool that installs it.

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

- **Rows.** `peroun-agents` holds one row per program of the Research table that P6-S1's E1 kept
  (all but `goose acp`), in that order: an
  id (the command's first word, such as `gemini`), the programs looked for in order, the fixed
  arguments (`--acp`, `acp`, `--acp --stdio`, none for `codex-acp` and `vibe-acp`), the hint (the
  tool that installs it: `npm` or `uv`; no package name, Decision 53), and
  the licence as recorded. A row lands only while the rule in Section 10 holds; P6-S1's E1 checks
  each.
- **Finding.** Each row's programs are looked for on the login-shell `PATH` (P2-T02), skipping
  relative entries, by the same function as the language table's: P6-T02 moves it from
  `peroun-lsp` to `peroun_paths::find_program(names, path, pathext)`, and the language table calls
  it there. On Windows the agent table passes the fixed list `.COM;.EXE;.BAT;.CMD` as `pathext`,
  never the environment's `PATHEXT`, so a `.ps1`, `.js` or `.vbs` file is never found, and
  a name without one of those extensions is never found either (amendment 13).
- **Settings → Agents.** Per row: the command in code style, the program found and its path, or
  "Not found" with "install it with" and the hint in code style; "Choose program…" opens the
  core's own file dialog and keeps the choice per row until "Use the default"; "Check" runs the
  program's `initialize` (Section 8) and shows its name, version and what it offers; "Forget"
  drops the consent. The default agent is listed first, without these controls.
- **Custom agents.** "Add agent…" asks for a name (1 to 100 characters) and arguments (a list of
  at most 32, each at most 1,024 characters); neither may hold a control character or a hidden
  formatting character (bidirectional controls, zero-width characters and the byte order mark, as
  `peroun_cli::text::is_invisible_format` names them). The core's file dialog then picks the
  program, and a native dialog shows the full command line, word for word as it runs (a word that
  is empty or holds a space in double quotes), "Add" or "Cancel"; when an argument looks like a
  secret (`peroun_cli::mcp::redact_args` masks it) the dialog adds "An argument looks like a
  secret. It will be kept in clear in Peroun's agent settings and passed on the agent's command
  line; the agent's own configuration is a safer place for it." Editing a custom agent shows the
  dialog again; removing one asks nothing and also removes its listed sessions. At most 32 custom
  agents; ids are `custom-<n>` from a counter kept in `agents.json` and never reused. The webview
  never sends a program path: the core keeps it from its own dialog.
- **Program paths.** A program's path is kept and launched in the system's plain form (on Windows
  without a `\\?\` prefix, as `dunce` gives it); its canonical form is used only to compare
  consents. A path whose text is not valid Unicode or holds a control or hidden formatting
  character is refused with "This program's path holds hidden characters", so every dialog shows
  exactly what runs.
- **The settings file.** `agents.json` in the app's config folder holds the chosen programs, the
  custom agents, the next custom id and the consented programs (at most 256 canonical paths);
  read only up to 1,048,576 B, written atomically through a temporary file in the same folder;
  a file that does not parse is kept as `agents.json.bad` and Peroun starts with none, saying so
  once. On load every entry is checked as the dialogs check it (names, arguments, program paths,
  unique `custom-<n>` ids); an entry they would refuse makes the file one that does not parse. A
  save never replaces a file the run could not read or parse (amendment 14).

### 2. Consent and launching

- **Consent.** The first start of a program, by a session, a "Check" or a history refresh, shows
  a native dialog: "Start `gemini --acp` as an agent? It runs as you, with your environment, can
  read and change files in the folders it works in, and talks to its own service." with "Start"
  and "Cancel", and below it the canonical path it records ("Program: <path>") and, when the
  launch path differs, "Started as: <path>". "Start" adds the canonical path to the consented
  list; a different path (another install, a chosen program) asks again. An update installed in
  place at the same canonical path keeps the consent (a known limit, Decision 10). The webview
  cannot answer it, as with Plan 3's consent for MCP secrets (ADR 0012).
- **Which program runs.** The core resolves `agentId` to a launch: the row's chosen program, else
  the found one, with the row's arguments; or a custom agent's program and arguments. Nothing from
  the webview, a file or an agent becomes a program or an argument. `agentId` absent means the
  default agent, exactly as today.
- **The environment.** On Unix the core reads the login shell's whole environment once at start (the
  same probe that reads its `PATH`, P2-T02: it prints the `PATH` first in its own NUL-framed block,
  then the agent variables, then `env -0` between markers, and is read up to 3 ×
  `MAX_LOGIN_ENV_BYTES` + 65,536 B with the rest drained, P6-S1's E9 and amendment 11), drops
  Peroun's own session variables (`peroun_paths::NESTED_SESSION_VARS`), and starts the sidecar with
  it as its own process environment, so no value travels in an IPC payload; at most 2,000 variables,
  names matching `[A-Za-z_][A-Za-z0-9_]*`, 1,048,576 B in all, else the app's own environment with
  the merged `PATH`, as before. When Peroun was started from a terminal, its own environment already
  holds the owner's values, so the login environment only fills the variables it lacks (the `PATH`
  is still the merged one; amendment 12). On Linux one variable longer than 131,072 B makes the
  probe itself fail (the system refuses to start a program with it), so the app's own environment is
  used then too (a known limit). On Windows the app's environment is already the owner's. So an
  agent started from a file manager or a desktop launcher sees the keys, proxy and certificate
  variables of the owner's shell profile. The default agent's sessions see the same environment,
  with its profile stripping unchanged (Decision 13). `MAX_LOGIN_ENV_BYTES` counts, over the
  variables kept, the UTF-8 bytes of `name`, one for `=` and the bytes of `value` (Decision 61).
- **Loader variables.** The core never gives Peroun's own `node` the variables that change how a
  program loads: `SIDECAR_LOADER_VARS` (`NODE_OPTIONS`, `NODE_PATH`, `NODE_REPL_EXTERNAL_MODULE`,
  `NODE_PRESERVE_SYMLINKS`, `NODE_PRESERVE_SYMLINKS_MAIN`, `NODE_ICU_DATA`, `NODE_V8_COVERAGE`,
  `NODE_COMPILE_CACHE`, `LD_PRELOAD`, `LD_LIBRARY_PATH`, `LD_AUDIT`, `DYLD_INSERT_LIBRARIES`,
  `DYLD_LIBRARY_PATH`, `DYLD_FRAMEWORK_PATH`, `DYLD_FALLBACK_LIBRARY_PATH`), on every system.
  Each one present is moved to `PEROUN_AGENT_ENV_<NAME>` in the sidecar's environment;
  `agentEnv(env)` (`acp/limits.ts`) moves it back and removes every `PEROUN_AGENT_ENV_` name, so
  every agent, the default one included, gets the variable as the shell set it (Decision 59).
- **Debug output.** `SidecarSpec` and `LoginShell` have a hand-written `Debug` that prints
  variable names only, so no value reaches a log, a panic or a failed assertion.
- **How it starts.** The sidecar starts the program as an argument list with `shell: false`, the
  session's folder as its working folder, the sidecar's environment as it was when the sidecar
  started (copied before the default agent's library loads, so no variable that library sets reaches
  another agent; amendment 15) without Peroun's own session variables, no connection profile and no
  secrets, standard input and output as pipes and standard error read into a 262,144 B ring. On Unix
  it starts `detached`, so it leads its own process group, and every stop ends the group.
- **Windows.** A program whose path starts with `\\` (a share, a device or a `\\?\` path) is
  refused. `.exe` and `.com` programs start directly. `node` refuses to start a `.cmd` or `.bat`
  file without a shell, and most programs installed with `npm` are such shims. For those only, the
  sidecar runs `<system root>\System32\cmd.exe /d /s /c ""<program>" <arg> <arg>"` with
  `windowsVerbatimArguments`, and only when the program path and every argument hold none of
  `" & | < > ^ % ! ( )`, no carriage return or newline and no trailing backslash; an argument with
  a space is quoted. Anything else, any other extension included, is refused with "This agent's
  command cannot be run safely on Windows; choose its `.exe` instead". The system root is the
  sidecar's `SystemRoot` variable when it is an absolute drive path, else `C:\Windows`. Every
  program starts with `windowsHide`. A session's stop ends the process tree with
  `<system root>\System32\taskkill.exe /PID <pid> /T /F`.
- **The core knows every agent process.** `openAgent` reports each agent process it starts, a
  session's, a listing's or a "Check"'s, with its pid and start time, and again when it ends: the
  sidecar notification `agent/process`, which carries no session key and which the host keeps and
  never forwards to the webview. When the sidecar ends, crashes or is killed, and at quit, the core
  ends each recorded process tree (`killpg` on Unix, `taskkill /T` on Windows), so no agent
  outlives the app. It never ends a pid of 1 or less, its own pid or its own process group, and it
  ends a recorded pid only when no process has that pid (on Unix the group can then only be the
  agent's) or the process with it started within 2 s of the recorded start time.
- **At most 16** agent programs run at once, sessions, listings and checks together (one shared
  counter in the sidecar); the 17th answers "Sixteen agent programs are running; close a session
  first".
- **Stopping.** Closing the session sends `session/close` when the agent offers it (5 s), then
  closes the agent's input, then 1 s later `SIGTERM` to the group (`taskkill /T /F` on Windows),
  then 1 s later `SIGKILL`. At quit the sidecar closes every session with `close({ quitting:
  true })`: every agent skips `session/close` and gets the other steps at the same time, so all
  stop within 3 s after the core closes the sidecar's input. Quitting starts as soon as the input
  ends, never after in-flight requests, and stops listings, checks and sessions still starting with
  the same steps; the core's 2 s kill stays the backstop (amendment 10).

### 3. The connection

- **Reading.** The sidecar reads the agent's standard output as bytes and splits on `\n` (a `\r`
  before it is dropped). A message longer than 8,388,608 B before its newline stops the agent with
  "The agent sent a message too large", counted before the bytes are kept; a line that is not
  valid UTF-8 or not a JSON object is dropped and counted; 100 such lines in a session stop the
  agent with "The agent sent malformed messages". Only one partial line is kept.
- **What is logged.** An agent's standard error and its malformed lines may hold its own tokens:
  they are kept only in the connection (standard error in its ring) and never written to Peroun's
  standard error, its log files or a file of any kind. Peroun's logs carry counts and reasons
  only ("3 malformed lines", "an unknown response id"). The last 2,000 characters of standard
  error travel only in the `error` event that ends a session, shown on the owner's click.
- **Masking.** Every text from the agent's process that leaves the connection as a reason or an
  output (the standard error tail, an error message from the agent, the reasons of `error`,
  `TEXT.signInFailed` and `TEXT.cannotList`) first passes `maskSecrets(text, env)`
  (`acp/limits.ts`): each value of the sidecar's environment of at least `MIN_MASKED_VALUE_CHARS`
  (8) characters, longest first, and each match of `TOKEN_SHAPES` becomes `…`. The tail is masked
  over the whole ring before its last 2,000 characters are kept, so a secret cut by the tail's
  start is masked too. A secret in no variable and of no listed shape still shows (Decision 58).
- **Messages.** A response with an id Peroun did not send is dropped; a request from the agent is
  answered by Section 5; a notification other than `session/update` is dropped and counted. Every
  message is decoded into Peroun's own capped types (the limits below): lists keep their first N
  entries, strings their first N characters (cut at a character boundary), control characters
  other than tab and newline are removed (diff texts excepted: they are kept byte for byte,
  amendment 5), unknown fields are ignored, and a value of the wrong
  type makes that one entry absent, never the whole message.
- **Writing.** Peroun's messages go through one writer; when more than 16,777,216 B wait in the
  pipe (an agent that stopped reading), the agent is stopped with "The agent stopped reading". No
  caller waits on the pipe. A prompt whose JSON with 1,024 B of envelope would pass that limit is
  refused with `promptBlocked` and `TEXT.promptTooLarge`, "The prompt is too large to send to this
  agent", and the session lives (amendment 7).
- **Time limits.** `initialize` 30 s, `session/new` 60 s, `session/load` 120 s, `session/resume`
  60 s, `session/set_mode`, `session/set_config_option` and `session/set_model` 10 s,
  `authenticate` 300 s (the owner signs in on the agent's own page), `session/list` 30 s for all
  its pages, `session/close` 5 s. A `session/prompt` has no limit of its own; after
  `session/cancel` the agent has 10 s to answer it, else Peroun ends the turn as cancelled, notes
  "The agent did not stop; it was ended" and stops the agent.
- **The core's time limits.** The host's request time-out (30 s) stays for every method but
  these: `session/start` with an `agent` 45 s (spawn and `initialize`), `agent/describe` 45 s and
  `agent/listSessions` 75 s (spawn, `initialize`, every page and the stop). `session/authenticate`
  answers as soon as its method id is checked; sign-in itself ends with an event (Section 7), so
  no core request waits 300 s.
- **Versions.** Peroun sends `protocolVersion: 1`; an answer other than 1 stops the agent with
  "This agent speaks protocol version N; Peroun speaks 1".
- **What Peroun declares.** `clientCapabilities: { fs: { readTextFile: false, writeTextFile: false
  }, terminal: false }` and `clientInfo: { name: "peroun", title: "Peroun", version }`; nothing
  else, so the agent uses its own tools.

### Limits

Each limit is a named constant of `sidecar/src/acp/types.ts`, or, for a row marked (Rust), of the
crate or file P6-T02 names (`peroun-agents`, `peroun-paths`, `agent/acp.rs`). P6-T02's
`limits_match_the_spec` (sidecar) and `rust_limits_match_the_spec` (Rust) compare every one with
this table. Characters are
code points; bytes are UTF-8. A *budget period* is a prompt turn, the opening of a session (a
`session/load` replay included), or the time between two turns.

The budgets sort a session's events into three classes (`EVENT_CLASS` in `acp/types.ts`,
Decision 56):

- **Control**, never held, counted or dropped by a budget: `ready`, `turnEnd`, `error`, `closed`,
  `authRequired`, `permissionRequest`, `requestCancelled`, `promptBlocked`, and Peroun's own
  budget notices (`TEXT.overBudget`, `TEXT.eventTooLarge`, each at most once a period). Each is
  bounded without a budget: by the session's life (`ready`, `error`, `closed`, one a period for
  `turnEnd`), by an owner's action (a prompt, a sign-in, an answer) or by `MAX_OPEN_PERMISSIONS`.
  A `permissionRequest` whose JSON would pass `MAX_EVENT_BYTES` is sent with its `input` reduced
  to `title` and `kind`, so the agent's question always reaches the owner.
- **State**, coalesced: `plan`, `configOptions`, `agentModes`, `models`, `modeChanged`,
  `commands`, `contextUsage`. Past either period budget the latest of each kind is held and sent
  when the period ends, so the chat always ends a period with the agent's current state.
- **Bulk**, dropped past a budget: everything else (`textDelta`, `assistantMessage`,
  `userMessage`, `toolUpdate`, `toolResult`, an agent's `notice`, `other`). The first dropped one
  sends the visible line `TEXT.overBudget` ("Some updates from the agent were dropped"); the turn's
  end says how many ("(N updates not shown)"). Once a period has passed `MAX_PERIOD_EVENT_BYTES`
  or `MAX_PERIOD_EVENTS`, every later bulk event of that period is counted, not sent, however
  small, so a tool result never arrives for a call that was dropped (P6-S1's E4).

What the sidecar keeps for a session is bounded too: one partial message, the pending writes,
the standard error ring, a period's text and open tool calls, the held state events and the held
prompts, at most `MAX_SESSION_KEPT_BYTES` in all (the sum of those rows, Decision 57); a
period's open tool calls are freed when their result is sent or the period ends.

| What | Limit | Constant |
| --- | --- | --- |
| A message from the agent | 8,388,608 B before its newline | `MAX_MESSAGE_BYTES` |
| Bytes waiting to be written to the agent | 16,777,216 B | `MAX_PENDING_WRITE_BYTES` |
| Standard error kept in the connection | the last 262,144 B | `STDERR_RING_BYTES` |
| Standard error sent with the ending `error` | the last 2,000 characters | `STDERR_TAIL_CHARS` |
| Malformed lines before the agent is stopped | 100 a session | `MAX_MALFORMED_LINES` |
| One event to the core, as JSON | 8,388,608 B: a longer text run is split into several messages; any other event that would pass it becomes the notice "An update from the agent was too large to show" | `MAX_EVENT_BYTES` |
| Events sent per budget period | 67,108,864 B of JSON, then bulk events are counted, not sent, with one notice, and state events are held | `MAX_PERIOD_EVENT_BYTES` |
| Events other than text per budget period | 10,000 bulk and state events, then the latest state event of each kind is held and sent at the period's end, and bulk events are counted | `MAX_PERIOD_EVENTS` |
| Text of one message chunk | 1,048,576 characters (the rest dropped) | `MAX_CHUNK_CHARS` |
| Agent, thought and user text kept per budget period | 4,194,304 B, then one notice "The reply is too long to show in full" | `MAX_PERIOD_TEXT_BYTES` |
| Tool calls per budget period | 2,000, then one notice and later calls dropped | `MAX_PERIOD_TOOL_CALLS` |
| Open tool calls' kept state (diffs, raw input, result text) per budget period | 33,554,432 B; past it new diffs are left out ("too large to show"), and raw input and result text are not kept | `MAX_PERIOD_TOOL_STATE_BYTES` |
| `toolUpdate`s per tool call | 100; later changes are kept and the last state is sent with its result | `MAX_TOOL_UPDATES_PER_CALL` |
| A tool call's id | 128 characters | `MAX_TOOL_ID_CHARS` |
| A tool call's title | 500 characters | `MAX_TITLE_CHARS` |
| Content items of one tool call | 64 | `MAX_TOOL_CONTENT_ITEMS` |
| A diff's old or new text | 2,097,152 B each; a larger diff is left out and the title says "too large to show" | `MAX_DIFF_BYTES` |
| All diffs of one tool call | 3,145,728 B; later diffs are left out the same way | `MAX_CALL_DIFF_BYTES` |
| A tool call's locations | 50 | `MAX_LOCATIONS` |
| A path (location, diff, listed folder) | 4,096 characters | `MAX_PATH_CHARS` |
| A tool call's raw input as JSON | 65,536 characters, else left out | `MAX_RAW_INPUT_CHARS` |
| A tool result's text | 65,536 characters | `MAX_RESULT_CHARS` |
| Plan entries | 200 | `MAX_PLAN_ENTRIES` |
| A plan entry | 1,000 characters | `MAX_PLAN_ENTRY_CHARS` |
| Commands | 500 | `MAX_COMMANDS` |
| A command's name, description, input hint | 100, 500, 200 characters | `MAX_COMMAND_NAME_CHARS`, `MAX_COMMAND_DESCRIPTION_CHARS`, `MAX_COMMAND_HINT_CHARS` |
| Modes | 50 | `MAX_MODES` |
| A mode's id, name, description | 64, 100, 500 characters | `MAX_MODE_ID_CHARS`, `MAX_MODE_NAME_CHARS`, `MAX_MODE_DESCRIPTION_CHARS` |
| Configuration options | 50 | `MAX_OPTIONS` |
| Values of one option (groups flattened) | 200 | `MAX_OPTION_VALUES` |
| An option's or value's id, value, name, description; a permission option's id | 200, 200, 200, 500 characters; 200 characters, a longer one leaves its option out (amendment 3) | `MAX_OPTION_ID_CHARS`, `MAX_OPTION_VALUE_CHARS`, `MAX_OPTION_NAME_CHARS`, `MAX_OPTION_DESCRIPTION_CHARS` |
| Sign-in methods | 10 | `MAX_AUTH_METHODS` |
| A sign-in method's id, name, description | 64, 100, 500 characters | `MAX_AUTH_METHOD_ID_CHARS`, `MAX_AUTH_METHOD_NAME_CHARS`, `MAX_AUTH_METHOD_DESCRIPTION_CHARS` |
| Permission options | 10 | `MAX_PERMISSION_OPTIONS` |
| A permission option's name | 100 characters | `MAX_PERMISSION_OPTION_NAME_CHARS` |
| Open permission requests per session | 32; more are answered `cancelled` | `MAX_OPEN_PERMISSIONS` |
| Prompts held until the session can take them | 16, and 33,554,432 B of their JSON; more are refused with "The agent is busy" | `MAX_HELD_PROMPTS`, `MAX_HELD_PROMPT_BYTES` |
| Everything the sidecar keeps for one session | 155,451,392 B: the sum of `MAX_MESSAGE_BYTES`, `MAX_PENDING_WRITE_BYTES`, `STDERR_RING_BYTES`, `MAX_PERIOD_TEXT_BYTES`, `MAX_PERIOD_TOOL_STATE_BYTES`, seven held state events of `MAX_EVENT_BYTES` and `MAX_HELD_PROMPT_BYTES` | `MAX_SESSION_KEPT_BYTES` |
| A notice | 2,000 characters | `MAX_NOTICE_CHARS` |
| Agent name and version | 100 characters each | `MAX_INFO_CHARS` |
| An error message from the agent | 500 characters | `MAX_RPC_ERROR_CHARS` |
| An environment value masked in agent output | 8 characters or more | `MIN_MASKED_VALUE_CHARS` |
| Listed sessions | 5,000 per agent over at most 20 pages | `MAX_LISTED_SESSIONS`, `MAX_LIST_PAGES` |
| A listed session's title | 500 characters | `MAX_LISTED_TITLE_CHARS` |
| Session ids | `^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$`; others are dropped and counted | `SESSION_ID` |
| Unknown update kinds | one `other` event per kind per turn, the rest counted in the turn's end | — |
| Agent programs running | 16, sessions, listings and checks together | `MAX_AGENT_PROCESSES` |
| A launch | 32 arguments of 1,024 characters; a name of 1 to 100 | `MAX_LAUNCH_ARGS`, `MAX_LAUNCH_ARG_CHARS`, `MAX_LAUNCH_NAME_CHARS` (Rust: `MAX_CUSTOM_ARGS`, `MAX_CUSTOM_ARG_CHARS`, `MAX_CUSTOM_NAME_CHARS`) |
| A mode id or option value, sign-in method id, option id from the webview | 200, 64, 200 characters | `MAX_MODE_OR_VALUE_CHARS`, `MAX_AUTH_METHOD_ID_CHARS`, `MAX_CONFIG_ID_CHARS` (Rust) |
| A recorded agent process's start time, against the system's | within 2 s | `PID_START_TOLERANCE` (Rust) |
| The login environment | 2,000 variables; 1,048,576 B of `name`, `=` and `value` | `MAX_LOGIN_VARS`, `MAX_LOGIN_ENV_BYTES` (Rust) |
| An ACP session's history in the core | 2,000 events (as every session) and 67,108,864 B of JSON, oldest dropped first | `MAX_ACP_HISTORY_BYTES` (Rust) |
| Closed ACP sessions' histories in the core, together | 67,108,864 B of JSON; the oldest closed are emptied to their last entry, the `closed` event, first (amendment 16) | `MAX_CLOSED_ACP_HISTORY_BYTES` (Rust) |
| Custom agents; consented program paths; `agents.json` | 32; 256; 1,048,576 B | `MAX_CUSTOM`, `MAX_CONSENTED`, `MAX_SETTINGS_BYTES` (Rust) |
| Listed sessions kept per agent in the index | 5,000 | `MAX_LISTED_PER_AGENT` (Rust) |

### 4. Sessions and turns

- **Starting.** `session/start` with an `agent` launch starts the process, sends `initialize`
  and answers once the agent has answered it, within the host's 45 s for an agent start;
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
  writes into the text (Plan 3c) and stay text. Slash commands are sent as the prompt's text, as
  the protocol says.
- **Held prompts.** The chat's queue (Plan 3c) lives in the UI and sends a prompt whenever the
  session is not running a turn, so the ACP backend itself holds, in order, every prompt that
  arrives before `ready`, while the agent asks to sign in, or while a turn runs, at most
  `MAX_HELD_PROMPTS` and `MAX_HELD_PROMPT_BYTES`, and sends the next one when the session can take
  it, as the default agent's input stream does. Interrupt keeps them; the session's end drops
  them. A 17th, or one past the bytes, is refused with "The agent is busy".
- **Budgets.** The sidecar measures every event of an ACP session before it sends it (the Limits
  table's `MAX_EVENT_BYTES`, `MAX_PERIOD_EVENT_BYTES` and `MAX_PERIOD_EVENTS`), so the core never
  meets a line past its 16 MiB reader limit and no event is dropped without a trace. Control
  events always pass, state events are coalesced to the latest of each kind, and only bulk events
  are dropped, after the visible line "Some updates from the agent were dropped"; the turn's end
  says "(N updates not shown)" (the Limits section's classes).
- **Interrupt.** `session/cancel`, every open permission request answered `cancelled` (and
  `requestCancelled` sent), then the 10 s rule of Section 3.
- **Closing.** Section 2's steps; the session's last event is `closed` with the reason.

How each update becomes Peroun's events (`protocol.ts`; the new kinds are in Interfaces):

| From the agent | To the chat |
| --- | --- |
| `initialize` and the session's answer | `ready` with `agentSessionId` (the protocol's `sessionId`), `model` (the current model option's name, or ""), `permissionMode` (the current mode id, or ""), `cwd`, `mcpServers: []`, `slashCommands: []`, `agent` (name and version) and `features`; then `agentModes`, `configOptions` and `models` when the agent offers them |
| `user_message_chunk` (a replay) | one `userMessage` per run of consecutive chunks |
| `agent_message_chunk`, `agent_thought_chunk` | in a turn, `textDelta` (with `thinking: true` for thoughts), coalesced by the sidecar's delta buffer; in a `session/load` replay no `textDelta` (P6-S1's E4); when the run ends (a tool call, a user chunk, the turn's end) an `assistantMessage` with the run's `text` and `thinking` blocks, split into several messages when one would pass `MAX_EVENT_BYTES` |
| `tool_call` | an `assistantMessage` of one `toolUse` block: `id` the tool call id, `name` and `input` as below |
| `tool_call_update` | `toolUpdate` with the new `name` and `input` when its title, kind, content or locations change (at most `MAX_TOOL_UPDATES_PER_CALL`); `toolResult` once, when its status becomes `completed` or `failed`, with the text of its content and `isError` for `failed` |
| `plan`, `plan_removed` | `plan` with all entries (a plan replaces the last one), or none |
| `available_commands_update` | `commands` |
| `current_mode_update` | `modeChanged` and `agentModes` |
| `config_option_update`, and the answer to `set_config_option` | `configOptions`, and `models` when an option has the category `model`, and `agentModes` when an option of category `mode` carries the modes (Section 6) |
| `usage_update` | `contextUsage` with `usedTokens` its `used` and `windowTokens` its `size` (or `null`); a cost in `USD` is kept for the turn's end |
| `notice` | `notice` |
| `session/prompt`'s answer | `turnEnd`: `isError` for `refusal`, `max_tokens` and `max_turn_requests`, with "The agent refused", "The agent reached its token limit" or "The agent reached its turn limit"; `costUsd` when known; a count of unknown updates when there were any |
| any other update kind, `plan_update` included | `other` with the kind (Limits) |
| the process ending | `error` with the reason and `output`, the last `STDERR_TAIL_CHARS` of standard error (absent when there was none), which the chat shows behind "Show output"; then `closed` |

**Tool calls as tool cards.** The chat's tool card reads a tool's `name` and `input`, so the
sidecar maps each call onto names the card shows generically, with the icons P6-T11 maps: kind
`read` → `Read`, `edit` → `Edit`, `delete` → `Delete`, `move` → `Move`, `search` → `Search`,
`execute` → `Run`, `think` → `Think`, `fetch` → `Fetch`, `switch_mode` → `Mode`, anything else →
`Tool`. The input holds `title`, `kind`, `file_path` (the first diff's path, else the first
location's), `command` (the title, for `execute`), and the diffs of `file_path`'s path: one with
old text is `Edit` with `old_string` and `new_string`, one without is `Write` with `content`,
several are `MultiEdit` with `edits` of `{ old_string, new_string }` (`""` for no old text); the
name from diffs wins over the kind's. Diffs of other paths are left out and the title gains
" (and 1 other file)" or " (and N other files)"; a diff past `MAX_DIFF_BYTES` or
`MAX_CALL_DIFF_BYTES` is left out and the title gains " (diff too large to show)" once; each such
note is also the input's `note`, without its parentheses ("and 1 other file; diff too large to
show" when both). A diff is also left out the same way when the kept diffs' escaped JSON would
pass `MAX_EVENT_BYTES` − 262,144 B (`TOOL_EVENT_ROOM`), and when the whole card, measured as it is
sent, would still pass `MAX_EVENT_BYTES` − 1,024 B, the last kept diffs and then the raw input are
left out until it fits, so a call's updates and result never reach a card the chat did not get
(amendment 6). P6-T04 states each shape exactly. P6-S1's E3 checked every shape in the test DOM:
the card's summary prefers `file_path`, so the notes never showed, and a title-only tool showed
no summary. P6-T11's card therefore falls back to `title` for the summary, shows `note` in
parentheses after it, and draws a diff only for an `Edit` whose `old_string` or `new_string` is a
string and a `Write` whose `content` is (an `Edit` whose diff was left out drew an empty one).

**Features.** `ready.features` lists what the session can do: `images` (from the prompt
capabilities), `agentModes`, `options`, and for the default agent also `rewind`, `fork`, `mcp`,
`plugins`, `tasks` and `effort`. A `ready` without `features` (the default agent before Plan 6)
means all of them. The chat hides an action its session's features leave out.

### 5. What the agent may ask

- **`session/request_permission`** becomes `permissionRequest`: `requestId` Peroun's own,
  `toolName` and `input` from the request's tool call mapped as in Section 4, `canAllowAlways`
  when an option of kind `allow_always` is offered, and `canAllowOnce: false` when no option of
  kind `allow_once` is (the field is absent otherwise); the card then shows no "Allow once"
  (amendment 1). The owner's answer picks the option:
  "Allow once" → the first `allow_once` option, "Allow always" → the first `allow_always`,
  "Deny" → the first `reject_once`, else the first `reject_always`; when the wanted kind is not
  offered the card offers only what is. An "Allow once" is never answered with an `allow_always`
  option: when one still arrives without an `allow_once` offered, it is answered with the first
  reject option if the request offered `allow_always`, else `cancelled`, and the chat gets the
  notice `TEXT.noAllowOnce`, "This agent offers no one-time approval for this request, so it was
  not allowed" (amendment 2). A request for a session that is not Peroun's, or with no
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
  default. An agent that has no `modes` but a `select` configuration option of category `mode`
  gets the same menu from that option's values (`agentModes.configId` names it), and picking one
  sends `session/set_config_option` for it.
- **Models.** A configuration option of category `model` becomes `models` (each value a
  `ModelOption` with no effort levels) and the composer's model picker sends
  `session/set_config_option` for it. An agent with no such option but the unstable `models`
  field (`availableModels`, `currentModelId`) gets the same picker through `session/set_model`.
- **Other options.** Every other option (`select` or `boolean`, any category, except the one
  that carries the mode menu and the first `select` of category `model`) appears in an "Options"
  menu beside the model picker (a lazy chunk); a change sends
  `session/set_config_option`, and the agent's answer, the full list, replaces the menu.

### 7. Signing in

When `session/new` (or load, or resume) fails with the protocol's "authentication required"
error, code `-32000` whatever its message says (P6-S1's E1 met five messages, two of them not
naming authentication), the sidecar sends `authRequired` with the agent's `authMethods`. The chat
shows a sign-in card: each method's name and description and a "Sign in" button, and the line "Or
sign in with the agent's own command in a terminal, then try again", with "Try again". A method
that runs in a terminal (`terminal: true`: its `type` is `"terminal"`, its `_meta` holds
`terminal-auth` or its `_meta.type` is `"terminal"`) shows its name and description without a
button, since terminal sign-in waits for Plan 6b. "Sign in" sends
`authenticate` with that method's id (300 s; the agent may open its own page in the browser),
then opens the session again; "Try again" only opens it again (the same command with an empty
method id). The core's `session/authenticate` answers at once; the outcome is an event: `ready`
when the session opens, or `authRequired` again after the notice "Signing in did not finish:
<reason>". Prompts typed meanwhile are held by the backend (Section 4). Peroun stores nothing of
the sign-in.

### 8. Describing an agent

`agent/describe` starts the program (after consent), sends `initialize`, stops it and answers
the agent's name and version, the protocol version, whether it loads, lists, resumes and closes
sessions, whether it takes images, and its sign-in methods. Settings → Agents shows it after
"Check"; nothing describes an agent by itself.

### 9. History

- **`SessionSource`.** `peroun-index` gains the trait `SessionSource`: an agent id and a `sync` that
  writes the source's own store. The existing file indexer is the default agent's source; `Listed`
  is the protocol's, holding the rows one listing returned. Plan 6b adds file readers behind the
  same trait.
- **Listing.** `agents_refresh_history(agentId)` resolves the agent (consent first), asks the
  sidecar's `agent/listSessions`, which starts the program, sends `initialize` and, when the agent
  offers `sessionCapabilities.list`, pages `session/list` with no `cwd` (Limits), then stops it. The
  store replaces that agent's listed rows in one transaction, through a write connection the refresh
  opens for itself (SQLite orders it with the indexer's own transactions): id
  `acp:<agent>:<sessionId>`, the folder as `cwd` and `project_cwd`, the title or "(untitled)", the
  last activity parsed from ISO 8601, and the title in the search index. A folder that is not a
  plain local path (a drive path, or a `/` path not starting with `//`, Decision 64; so a share,
  a device, a `\\?\` or a `\??\` path is not) is dropped
  and counted, both in the sidecar's decoder and in the store, so resuming never opens a network
  path. An agent that does not list answers "This agent does not list its sessions", and its rows
  stay as they were.
- **Keeping them.** The indexer's `clear()` (a new parser version) keeps listed rows; an index
  rebuilt because it was damaged loses them until the next refresh (a known limit). Removing a
  custom agent removes its listed rows.
- **When.** Only on the owner's action ("Read sessions" in Settings → Agents, "Refresh agent
  sessions" in the sidebar's menu) and after an ACP session of that agent closes. Never at start,
  on a timer, or for an agent without consent.
- **In the sidebar.** Listed rows sit with the folder's other sessions, newest first, each with
  the agent's command as a small badge in code style; search finds them by title. Opening one
  shows a panel (a lazy chunk), "This agent's history opens by resuming the session", with
  "Resume", which starts a session of that agent with the protocol's session id as `resumeId`;
  the agent replays it into the chat. When a tab already runs that agent's session (its
  `agentSessionId` matches), "Resume" focuses that tab instead. Sessions Peroun ran show the
  badge too, from the live list. "Rename…" is not offered for listed rows or ACP sessions.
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
  default agent uses connection profiles; this agent uses its own configuration", and the
  permission mode select is disabled with the line "This agent offers its own modes in the chat";
  the start then sends neither a profile nor a permission mode.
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
| `session/authenticate` | `sessionKey`, `methodId` | `{}` at once; the outcome is an event | P6-T05 |
| `agent/listSessions` | `agent: AgentLaunch`, `cwd: string` | `Listing` | P6-T06 |
| `agent/describe` | `agent: AgentLaunch`, `cwd: string` | `AgentDescription` | P6-T06 |
| `agent/process` (notification, sidecar to core) | `{ pid, startMs, running }` | — | P6-T02 (`acp/processes.ts`), P6-T03 |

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
type AuthMethod = { id: string; name: string; description: string | null; terminal: boolean };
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
  | { kind: "agentModes"; current: string | null; modes: AgentMode[]; configId: string | null }
  | { kind: "configOptions"; options: ConfigOption[] }
  | { kind: "authRequired"; methods: AuthMethod[] }
```

`error` gains `output?: string` (at most `STDERR_TAIL_CHARS`). `agentModes.configId` is the
configuration option that carries the modes, or `null` when they come from `session/set_mode`.
`AgentSession` gains `setAgentMode?(modeId)`, `setConfig?(configId, value)` and
`authenticate?(methodId)`, and its `close` becomes `close(opts?: { quitting?: boolean })` (the
default agent's backend ignores the option); the server's `closeAll` passes `{ quitting: true }`.
`StartParams` gains `agent?: AgentLaunch` and its `claudePath` becomes optional (required without
`agent`). The `agent/process` notification replaces any per-session pid event: it has no session
key, so a listing's or a check's process is known to the core too.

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
| `agents_describe` | `id` | `AgentDescription` (the sidecar's JSON passed through) | P6-T08 |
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
line shown in code style; `hint` the tool that installs it, such as `npm` (rows only).

### Rust (`peroun-agents`, `peroun-paths`, `peroun-index`)

```rust
pub struct AgentRow { pub id: &'static str, pub programs: &'static [&'static str],
    pub args: &'static [&'static str], pub hint: &'static str, pub licence: &'static str }
pub fn rows() -> &'static [AgentRow];
pub struct CustomAgent { pub id: String, pub name: String, pub program: PathBuf,
    pub args: Vec<String> }
pub struct AgentSettings { pub chosen: BTreeMap<String, PathBuf>, pub custom: Vec<CustomAgent>,
    pub next_custom: u32, pub consented: BTreeSet<PathBuf> }
pub struct Launch { pub agent_id: String, pub name: String, pub program: PathBuf,
    pub args: Vec<String> }
pub enum Resolved { Ready(Launch), NeedsConsent(Launch), NotFound { hint: String },
    Refused { reason: String }, Unknown }
pub fn resolve(s: &AgentSettings, id: &str, path: &OsStr, pathext: Option<&OsStr>) -> Resolved;

// peroun-paths
pub fn find_program(names: &[&str], path: &OsStr, pathext: Option<&OsStr>) -> Option<PathBuf>;
pub const SIDECAR_LOADER_VARS: [&str; 15];   // Section 2's list, moved for the sidecar
pub const AGENT_ENV_PREFIX: &str = "PEROUN_AGENT_ENV_";
pub fn sidecar_env(vars: Vec<(String, String)>) -> Vec<(String, String)>;   // the move

// peroun-index
pub trait SessionSource { fn agent(&self) -> &str;
    fn sync(&mut self) -> anyhow::Result<SyncReport>; }   // each source writes its own store
pub struct ListedSession { pub session_id: String, pub cwd: String, pub title: Option<String>,
    pub updated_ms: Option<i64> }
pub struct Listed { pub agent: String, pub rows: Vec<ListedSession>, pub store: Store }
impl Store { pub fn replace_listed(&mut self, agent: &str, rows: &[ListedSession])
    -> Result<usize>; }
```

## Constraints

- Initial JS ≤ 170 KiB gzip -9 and CSS ≤ 20 KiB (the existing gate). The plan adds at most 1.5 KiB
  of initial JS: about 0.5 KiB in P6-T02 (the slots, the new event kinds' types, the five initial
  wrappers `agentsList`, `agentsRefreshHistory`, `agentSetAgentMode`, `agentAuthenticate` and
  `agentSetConfig`), 0.4 KiB in P6-T10 (the
  agent choice's routing, the badge, the status line) and 0.6 KiB in P6-T11 (the reducer's new
  cases, the features check, the card's title fallback). As Plans 4 and 5 ruled, the shares are
  guidance; the gate and the plan cap are binding. P6-S1's M1 measured 0.8.0's initial JS at
  172,720 B, 1,360 B under the gate, so P6-T02 first moves `PlanCard` and `HooksItem` into lazy
  chunks (172,344 B), and the plan cap is that plus 1,536 B: 173,880 B.
- Lazy chunks, each declared in `app/ui/lazy-chunks.d/` (KiB gzip): `AgentSettings` 4,
  `AgentPlan` 2, `SignInCard` 2, `AgentOptions` 3, `ListedSession` 2, `agentsShared` 2 for the
  lazy-only wrappers in `agents/agentsApi.ts`, which the bundler splits out (M1), and the moved
  `PlanCard` 2 and `HooksItem` 2; `NewSessionDialog` keeps 3 and `SettingsView` 3.
- No new runtime dependency in the sidecar or the UI. Rust: one new crate, `peroun-agents` (`serde`,
  `serde_json`, `tempfile` 3 for the atomic write, `dunce` 1 for plain-form paths, and
  `peroun-paths` and `peroun-cli` by path, all already in `Cargo.lock`); the app gains it by path,
  and any feature flag the host's pid guard needs on a crate already in the lock. All added by
  P6-T02, so no lane edits a manifest or a lock file. `cargo deny`, the licence lists and the
  notices pass unchanged.
- The CSP does not change; nothing new loads from outside the app.
- Light and dark themes from existing tokens; AA contrast; colour never the only signal.
- macOS, Windows and Linux; OS-specific code only in `#[cfg]` modules or the sidecar's
  `acp/windows.ts`; paths through `Path` in Rust and `node:path` in the sidecar; CRLF tolerated.
- In-app and public text names no product or brand; agents appear as commands in code style.
  Package names appear only inside install commands in code style, in
  `docs/spikes/s8-acp-probe.md` and `docs/verification/plan-6.md` (Decision 53); P6-T13's
  product-name sweep checks that rule.
- Synthetic test data only. Tests use the fake agent `fixtures/acp/fake-agent.mjs` (P6-S1),
  never a real agent program or a model.
- Blind-test TDD with the exact interfaces of each task file; task ids never in code.
- No lane edits a crate root or a shared sidecar file: `peroun-agents`' `lib.rs` declares every
  lane's module, `sidecar/src/acp/` holds one file per lane's part, and `server.ts` routes every
  new method from P6-T02 on (per-lane exports).

## Tests

Each task file lists its tests by name. In outline:

- **Connection:** the shared process counter and its `agent/process` reports; split, joined and
  CRLF lines; a line of 8,388,609 B refused before it is kept;
  malformed lines counted and the 100th stopping the agent; unknown response ids; requests
  answered "method not found"; time-outs; a writer that backs up past 16 MiB; standard error kept
  to its ring and masked; agents' error text masked; loader variables given back to agents; stop
  steps and process groups on Unix; the Windows command rule and `taskkill` (run on the Windows CI
  runner); the version check.
- **Sessions and turns:** new, load (replay), resume and the fallback; every update kind's mapping;
  caps on every string and list; coalesced deltas; tool calls with one, several and too large
  diffs; tool results; plans; usage and cost; stop reasons; unknown kinds counted; interrupt with
  open permissions and the 10 s rule; images refused without the capability; a crash mid-turn;
  held prompts, by count and bytes; every event under `MAX_EVENT_BYTES`, the period budgets with
  control events always passing and state coalesced, per-call update caps; open tool calls' state
  capped and freed; quitting without `session/close`.
- **Requests and options:** each permission answer's option, missing kinds, too many open
  requests; modes, modes carried by a configuration option, model options, the unstable model
  field, other options; sign-in methods, `authenticate` answering at once, and the retry.
- **Listing and describing:** pages, caps, bad ids, network folders and dates, an agent that does
  not list, the time limit, the shared process counter, the process always stopped.
- **Core:** the table's rows and lookup through `find_program`; settings read, caps and atomic
  write; custom agents' validation, hidden characters, never-reused ids and the secret warning;
  consent before any start, per path, asked again for a new path; resolve answers; the login-shell
  environment, its byte count, loader variables kept from the sidecar, names-only `Debug`; every
  Rust limit against this spec; the host's launch, its per-method time-outs and its history byte
  cap, the
  per-session agent id, the guarded pid list ended with the sidecar (on Windows too), the ACP
  resume id pattern and network folders refused; listed rows replaced per agent, kept across
  `clear()`, searched by title, filtered by agent, never mixed with the default agent's files; and,
  once the lanes have merged, the refresh's consent end to end (P6-T13).
- **UI:** the agent choice and the disabled connection; badges and status; listed rows' resume
  panel; `toolUpdate`, plans, the sign-in card, agent modes, model and options menus; hidden
  actions by features; Settings → Agents against mocked commands; every lazy chunk boundary.
- **End to end and visual (P6-T13):** the browser demo shows an ACP session's turn, a plan, a
  permission, the sign-in card, the options menu, the new session dialog and Settings → Agents at
  three sizes in both themes; a fresh load holds none of the new chunks; no request outside the app.

## Decisions

Made by the coordinator on 2026-12-26 under the owner's delegation; each is decision — why — cost
if wrong. Licences are as read on 2026-12-26; P6-S1 confirms them. Decisions 38 to 55, and the
changes to Decisions 4, 10, 12, 13, 17 and 19, followed the design review of the same day.

1. **The protocol client is a second backend in the sidecar.** — The session table, the events,
   the host's history and the chat already fit the protocol's concepts (ADR 0003); only process
   supervision needs new care (Decisions 14 and 15). — A client in the core later would move
   `acp/` into Rust; the core's and the UI's interfaces stay.
2. **An own bounded client, not `@agentclientprotocol/sdk` (Apache-2.0, 2.15.0).** — No dependency
   or peer (`zod`), no release train of 14 versions in five weeks, and the byte limits Plan 5
   proved for language servers. — Peroun follows new protocol shapes by hand. P6-S1's M2 found
   that the library bounds its input (`maxMessageBytes`), so a later plan can adopt it behind
   `acp/connection.ts` with that limit set to `MAX_MESSAGE_BYTES`.
3. **Protocol version 1 only.** — The only version there is; one integer, negotiated at
   `initialize`. — A version 2 agent is refused with a clear line until Peroun learns it.
4. **One agent process per session; at most 16 agent programs at once, sessions, listings and
   checks together, through one counter in the sidecar.** — A crash, flood or stuck turn stays in
   one tab, a stop is a process stop, and short-lived processes cannot slip past the cap. — More
   memory per session than one process per agent; a "Read sessions" with 16 tabs open waits for
   one to close.
5. **Peroun declares no client capabilities: no `fs`, no `terminal`, no elicitation.** — The
   agent's own tools already read and write the folder and run commands; serving them through
   Peroun would need its write rule (ADR 0014) and terminal tabs bound to an agent. — An agent that
   needs them cannot run until Plan 6b; P6-S1's E1 checks the table's.
6. **The agent table holds seven rows, in this order: `codex-acp` (Apache-2.0), `gemini --acp`
   (Apache-2.0), `copilot --acp --stdio` (proprietary, its makers' licence and terms; protocol mode
   in public preview), `opencode acp` (MIT), `qwen --acp` (Apache-2.0), `vibe-acp` (Apache-2.0)
   and `kimi acp` (MIT, installed with `npm`). `goose acp` (Apache-2.0) moved to Plan 6b by
   P6-S1's E1: its `session/new` fails with an internal error, not the sign-in error, until it is
   configured in a terminal.** — The providers the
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
    chosen program) asks again; the dialog shows the canonical path it records. — A consented
    agent can be started in any folder from the dialog, and an update installed in place at the
    same canonical path (on Unix a package manager's link to the same entry file) keeps the
    consent; P6-T13 lists it as a known limit.
11. **The default agent keeps its native backend; its protocol adapter is not a row.** — The
    native backend carries hooks, rewind, fork, plugins, MCP status and the owner's settings
    precedence, which the protocol does not. — The adapter runs only as a custom agent.
12. **The agent is its own choice in the new session dialog; connection profiles stay the default
    agent's.** — Profiles are settings and keys for one agent's service; every other agent keeps
    its own configuration; with an agent chosen, the dialog sends neither a profile nor a
    permission mode, and the host refuses both for an agent. — A profile per agent, if the owner
    wants one, is a later change of the profile kinds.
13. **An agent runs with the login shell's whole environment, captured by the core on Unix and given
    to the sidecar as its process environment, without Peroun's session variables, profiles or
    secrets.** — The same environment as the owner's terminal, where the agent's own keys, proxies
    and certificates live, even when Peroun starts from a file manager or a desktop launcher; for an
    ACP session no value crosses an IPC payload (the default agent's `session/start` still carries
    its agent variables in `env`, as since Plan 2). Loader variables go to agents only (Decision
    59). When Peroun starts from a terminal, the login environment fills only the variables the
    terminal's environment lacks, so the terminal's values win (amendment 12). — The default agent's
    sessions then see the shell's variables too, as `claude` in a terminal would (its profile
    stripping is unchanged), and a variable that misbehaves outside a terminal now applies; an agent
    configured only through a profile-like setting must be configured in its own files.
14. **On Windows a `.cmd` or `.bat` program runs through `cmd.exe /d /s /c` only when its path and
    arguments hold no shell syntax; anything else is refused.** — `node` cannot start such shims
    without a shell, and a strict character rule is the only safe quoting. — A program installed
    under a path with `&` or `%`, or a custom argument with them, needs its `.exe`.
15. **The core keeps every agent's process id and ends the trees with the sidecar and at quit.** —
    `node` has no job objects, and a process group outlives a killed sidecar. — A process the
    agent starts in a new group of its own escapes on Unix (P6-S1's E5 records the table's).
16. **On Unix each agent leads its own process group; a stop ends the group.** — The agent's
    shells and tools end with it. — None known.
17. **Exact limits for every message, string and list, and for the bytes and count of the events
    an agent causes (the Limits table, each a named constant): 8,388,608 B a message and an event,
    64 MiB and 10,000 non-text events a budget period, 64 MiB of history per ACP session in the
    core.** — Untrusted output; a diff of a large file fits; the sidecar never holds more than one
    partial line, the core's 16 MiB line limit is never reached, so no event vanishes, and one agent
    cannot hold gigabytes in the core or the webview. — A tool call carrying a larger file shows
    "too large to show"; a flooding agent's later bulk updates are counted, not shown (Decision
    56).
18. **A hundred malformed lines stop the agent.** — One bad line is noise, a stream of them is a
    broken or hostile program. — An agent that logs to standard output is stopped; its makers'
    protocol forbids that.
19. **Tool calls map onto the tool card's names and inputs (`Edit`, `Write` and `MultiEdit` for
    diffs, generic names with mapped icons otherwise); no new card.** — The card's diff view, file
    links and status already serve them, for a one-line change. — Kinds the card does not know
    show as `Tool` with their title.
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

38. **The ACP backend holds prompts that arrive before `ready`, during sign-in or during a turn,
    in order, at most 16.** — The chat's queue lives in the UI and sends whenever no turn runs, so
    a prompt typed while a session opens would otherwise be refused and lost; the default agent's
    input stream already holds them. — A 17th prompt is refused; held prompts are invisible in the
    UI's queue strip until sent.
39. **`session/authenticate` answers at once and sign-in ends with an event; the host's time-out
    is 45 s for an agent start and `agent/describe` and 75 s for `agent/listSessions`.** — A 300 s
    sign-in and a 30 s `initialize` both outlast the host's 30 s, which would report an error
    while the work goes on. — The sign-in card waits for `ready` or a new `authRequired` instead
    of the call's answer.
40. **`agentsList` and `agentsRefreshHistory` join `agentSetAgentMode` in the initial `api.ts`
    (and, by Decision 60, `agentAuthenticate` and `agentSetConfig`).**
    — The status strip, tab tooltips, the session menu and the sidebar's refresh menu are initial
    and need them; three wrappers cost about 0.2 KiB, less than a dynamic import's glue. — The
    other wrappers stay in the lazy `agents/agentsApi.ts`; P6-T02's share grows by those bytes.
41. **An ending session's `error` carries `output`, the last 2,000 characters of standard error,
    masked (Decision 58), shown on the owner's click; nothing of an agent's standard error or
    malformed lines reaches a log or a file.** — The owner needs the agent's own words to fix a
    broken setup, and they may hold the agent's tokens. — Output older than the tail is not shown;
    the 256 KiB ring only feeds the tail.
42. **`openAgent` reports every agent process through the `agent/process` notification (pid,
    start time, running), and one counter in `acp/processes.ts` caps them all.** — Listings and
    checks have no session to carry a pid event, and a sidecar crash during one would leave an
    orphan. — One notification more per process start and end.
43. **At quit the sidecar closes sessions with `close({ quitting: true })`, which skips
    `session/close`.** — Waiting 5 s per agent for `session/close` would break "all stop within
    3 s". — An agent does not save a session it would have saved on `session/close`; `session/load`
    still finds what it wrote.
44. **`SessionSource::sync(&mut self)`: each source writes its own store; a refresh opens its own
    write connection; `clear()` keeps listed rows.** — `Indexer` owns its store and the app holds
    only a reader, so a store argument fitted neither; SQLite's busy wait orders the two writers.
    — A damaged index rebuilt from scratch loses listed rows until the next refresh (a known
    limit).
45. **Custom agent ids come from a counter in `agents.json` and are never reused; removing one also
    removes its listed rows.** — A reused id would inherit another agent's history, the dialog's
    remembered choice and live tabs. — Ids grow without bound in name only (`custom-1000`).
46. **Names, arguments and program paths with control or hidden formatting characters are refused;
    the native dialogs show each word exactly as it runs, and the canonical path consent records.**
    — The native dialog is the trust boundary against the webview, and `clean_line`, which MCP
    consent uses, collapses spaces, so it would show a line other than the one that runs; refusing
    hidden characters keeps exact display safe. — An argument that needs such a character cannot be
    a custom agent's.
47. **A secret-looking custom argument gets a warning in the confirmation, as MCP health commands
    do; it is not refused.** — The owner typed it and confirmed it; the shared detector has false
    positives (`--token-limit`). — A real secret kept that way sits in `agents.json` and in argv,
    as the warning says.
48. **Windows: programs are kept and launched in plain form; `.exe` and `.com` run directly,
    `.cmd` and `.bat` by the cmd rule, everything else and every `\\` path is refused; the agent
    table looks only for `.COM;.EXE;.BAT;.CMD`; the system root is `SystemRoot` when it is a drive
    path, else `C:\Windows`.** — `canonicalize` gives `\\?\` paths that the cmd rule never meant to
    quote, and `spawn` cannot start scripts of other kinds. — An agent shipped only as `.ps1` must
    be started through a custom agent whose program is an `.exe` that runs it.
49. **Folders that are not plain local paths (`\\` or `//` at the start) are refused in listings,
    in the store and in the host's ACP start.** — Resuming would make the app open a share an
    agent named, a network call and a credential leak. — A session an agent really ran on a share
    cannot be resumed from the sidebar.
50. **The core ends a recorded pid only when it is above 1, not its own or its group, and either no
    process has it or that process started within 2 s of the reported start time; the Windows
    path is tested on the Windows runner.** — A pid can be reused after its process exits. — A
    reused pid whose new process started within the same 2 s is still ended; only after a sidecar
    crash.
51. **The probe runs each real program with `HOME`, the `XDG_*` folders, `APPDATA`,
    `LOCALAPPDATA` and `USERPROFILE` under `/tmp/peroun-p6/<row>`, with its documented telemetry
    opt-out, and deletes the folder after.** — Otherwise `initialize` and `session/new` read the
    owner's credentials and write into the owner's agent folders, and some programs send usage
    data at start. — A program that ignores those variables still reaches the owner's folders; E1
    records whether it reached the network.
52. **When an agent has no `modes`, its first `select` option of category `mode` drives the mode
    menu through `session/set_config_option`.** — Agents moving to configuration options would
    otherwise lose their mode switch. — An agent with two such options shows the first as modes
    and the second in Options.
53. **In-app hints name the program's command and the tool that installs it; package names appear
    only inside install commands in the probe's spike document and the verification document.**
    — Package scopes carry organisation names, and the hints ship in the app. — The owner looks up
    the package in `docs/verification/plan-6.md` or the program's own documentation.
54. **The refresh's consent is tested end to end in P6-T13, once lanes B and C have merged.** —
    Lane C's tests inject the resolve step so that no lane waits for another; the composition
    can only be tested when both are in, through the entry points of Decision 62. — A composition
    fault is found at verification, not in the lane.
55. **The shared decoders (`acp/decode-common.ts`) and the process counter (`acp/processes.ts`)
    are real and tested in P6-T02, like `find_program`.** — Lanes A and A2 both use them and must
    not wait on each other. — P6-T02 grows by two small modules.
56. **Budgets drop or coalesce only bulk and state events; control events always pass.** —
    `ready`, permission requests, sign-in, errors and `closed` either change what the session can
    do or wait on the owner, and withholding one leaves a session stuck (a replay past 64 MiB would
    never send `ready`); each is bounded by the session's life, an owner's action or
    `MAX_OPEN_PERMISSIONS`. `modeChanged` and `models` are state, not control, because an agent can
    send them without end and only the latest matters. Better than exempting `modeChanged`, as the
    re-review proposed: coalescing it keeps the chat right and bounded. — A flooding agent's
    permission requests still each reach the owner; the chat shows a state up to one period late.
57. **The sidecar's memory is bounded per budget period and per session: text, tool calls and
    open tool calls' state per period (`MAX_PERIOD_TEXT_BYTES`, `MAX_PERIOD_TOOL_CALLS`,
    `MAX_PERIOD_TOOL_STATE_BYTES` = 32 MiB), held prompts (`MAX_HELD_PROMPT_BYTES` = 32 MiB), and
    `MAX_SESSION_KEPT_BYTES` (148.25 MiB) as their sum with the connection's buffers.** — The
    budgets bounded what is sent, not what is kept; one hostile agent could fill the heap and end
    every session. Per period, not per turn, so a replay and the time between turns are bounded
    too; 32 MiB rather than the re-review's 64 MiB keeps sixteen sessions near 2.3 GiB. — A turn
    with more than 32 MiB of live diffs shows later ones as "too large to show"; the bound counts
    UTF-8 bytes, not the heap, and P6-S1's E4 measures the heap against it.
58. **The sidecar masks secrets in every agent text it passes on as a reason or an output: every
    environment value of 8 or more characters and the `TOKEN_SHAPES` (authorization values,
    JSON web tokens, a URL's password, a secret-named key's value, long opaque words).** — Since
    Decision 13 an agent holds the owner's whole environment, and its standard error or an error
    message can quote it into an event, the host's history and the webview. Every value, not only
    secret-looking names as the re-review proposed: a name says nothing about a proxy URL or a
    custom key, and a masked folder costs only readability. — A secret held in no variable and of
    no listed shape still shows (a known limit); long words such as commit ids and paths that
    equal a variable, such as the home folder, show as `…`.
59. **Loader variables (`SIDECAR_LOADER_VARS`) never configure Peroun's own `node`; they travel as
    `PEROUN_AGENT_ENV_<NAME>` and every agent gets them back.** — A shell profile's
    `NODE_OPTIONS=--inspect` or `--require`, or an `LD_PRELOAD`, would otherwise open a port in,
    or load code into, the sidecar on a GUI launch, while agents expect them as in a terminal. —
    A `node` that only runs with one of them set (an unusual library path) cannot start the
    sidecar; the owner sees the existing "sidecar could not start" notice.
60. **`agentAuthenticate` and `agentSetConfig` move to the initial `api.ts`, beside the three of
    Decision 40.** — `ChatView` (initial) sends sign-in, "Try again" and option changes; two
    wrappers cost about 0.1 KiB, less than a dynamic import's glue and without its delay on a
    click, and the frozen slot props stay callbacks with no session key in lazy views. — P6-T02's
    share grows by those bytes; `agents/agentsApi.ts` keeps only the settings view's wrappers.
61. **Every Rust limit is a named constant with an exact value, compared with the spec by
    `rust_limits_match_the_spec`; `MAX_LOGIN_ENV_BYTES` counts `name.len() + 1 + value.len()` in
    UTF-8 bytes over the variables kept.** — Lane B would otherwise restate numbers that drift from
    the sidecar's and the table's, and a boundary test needs one counting rule. — None known.
62. **The cross-lane paths have test entry points that take a fake consent:
    `agents::history::refresh_agent`, `agents::history::after_event_with` and
    `agents::settings::remove_custom_in`.** — The commands take an `AppHandle` and the native
    dialog, which no test can drive; P6-T08's `start_request` set the pattern. The commands call
    these with `NativeConsent`, so P6-T13 tests the product's composition. — Three more `pub`
    functions in the app crate.
63. **An option whose id, or a value whose value, passes its limit is left out, not cut.** — A
    cut id names an option the agent does not have when sent back. — An agent with ids over 200
    characters shows fewer options.
64. **A session folder is plain and local only as a drive path (`X:\` or `X:/`) or a `/` path not
    starting with `//`; the sidecar requires the drive form on Windows and the `/` form elsewhere,
    and `is_plain_local_folder` accepts either.** — `\foo` and `\??\` paths are absolute to
    `node` but not to Rust, so their rows could never resume. — None known.

## Amendments from P6-S1

P6-S1's rulings (`docs/spikes/s8-acp-probe.md`), each with the passages it changed:

- **M1 (rulings 1 and 2):** Constraints (the plan cap of 173,880 B after P6-T02 moves `PlanCard`
  and `HooksItem` into lazy chunks; their budgets and the `agentsShared` chunk). Also the plan's
  Global Constraints and P6-T02, and P6-T02's tests change four of `hooks.test.tsx`.
- **M2 (ruling 3):** Approaches considered (the protocol library), Research (the library's row),
  Decision 2 (the library bounds its input; Decision 2 stands).
- **E1 (rulings 5 to 7):** Research (the agent programs' pins, licences and notes), Section 1
  (seven rows; hints `npm` or `uv`), Decision 6 (seven rows; `goose acp` to Plan 6b; `kimi acp`
  MIT with `npm`), Plan 6b (`goose acp`'s reason). Also the plan (P6-T07) and P6-T07's rows.
- **E1 (rulings 8 and 9):** Section 7 (the sign-in error is any `-32000`; methods that run in a
  terminal have no button), Interfaces (`AuthMethod.terminal`). Also P6-T02, P6-T05 and P6-T11.
- **E3 (ruling 10):** Section 4 (tool cards: the input's `note`, the title fallback, no empty
  diff). Also P6-T04 and P6-T11.
- **E4 (ruling 11):** Section 4 (no `textDelta` in a `session/load` replay), Limits (a passed
  period budget drops every later bulk event of the period). Also P6-T04.
- **E9 (ruling 14):** Section 2 (the probe prints `env -0` and reads up to
  `MAX_LOGIN_ENV_BYTES` + 65,536 B; a Linux variable over 131,072 B is a known limit). Also
  P6-T08.
- **Unchanged by the probe:** `MAX_PERIOD_TOOL_STATE_BYTES`, `MAX_PERIOD_EVENT_BYTES` and
  `MAX_ACP_HISTORY_BYTES` (rulings 11 and 12; ruling 12 departs from the pre-set rule for the
  owner to review), the process steps and the pid guard (ruling 13), the listed rows' store (E7),
  and Section 2's Windows rule, which the Windows runner confirmed (ruling 15; a found path
  carries `PATHEXT`'s case, so Windows paths are compared without case).

## Amendments from P6-T02

- **Token shapes, linear.** `TOKEN_SHAPES` holds two linear patterns, `JWT_RUN` and
  `OPAQUE_WORD`; `maskSecrets` refines their matches (an opaque word is masked when it holds a
  digit and a letter; a JWT run is scanned once). The output equals the shapes this spec gives,
  checked on 10,000 seeded strings, and a hostile input of 262,144 characters masks in under
  500 ms. The literal shapes took about 15 s on such an input.
- **`stdio.ts`** gains the optional `StdioOptions` fields `extra` and `onServer`, an additive
  change to a file otherwise frozen, so `main.ts` can pass the ACP backend and reach the process
  report.
- **Optional fields in the interface.** `SessionRow.agent`, `agentSessionId`, `listed` and
  `LiveSession.agentId` are optional in TypeScript; `undefined` means the default agent and a row
  that is not listed.

## Amendments from the final review

The final review of Plan 6 and its fix wave changed these passages:

1. **`canAllowOnce`** (Section 5). `permissionRequest` gains the optional `canAllowOnce`, `false`
   when the request offers no `allow_once` option and absent otherwise, in the sidecar's
   protocol and in the webview's `AgentEvent`. The card then shows no "Allow once", and Enter
   does not allow.
2. **No one-time approval** (Section 5). "Allow once" is never answered with an `allow_always`
   option. When it arrives for a request without `allow_once`, the answer is the first reject
   option if the request offered `allow_always` (the only case where a card could show an allow),
   else `cancelled`, and the chat gets `TEXT.noAllowOnce`, "This agent offers no one-time approval
   for this request, so it was not allowed", which is true for both answers.
3. **Permission option ids** (Limits). `MAX_OPTION_ID_CHARS` (200) also caps a permission
   option's id; an option with a longer id is left out, never cut.
4. **Kept strings are copies.** Every string the sidecar keeps from agent input (cut strings, ids,
   titles, kinds, option names and ids, the decoded `initialize` answer) is a flat copy, so the
   message it came from can be freed; open calls keep only whether they ended.
5. **Diffs stay byte-exact** (Section 3). Agent, thought and user chunk text and tool result
   text lose control characters other than tab and newline; diff texts are kept byte for byte.
6. **A tool card fits one event** (Section 4). Kept diffs must also fit `MAX_EVENT_BYTES` −
   262,144 B (`TOOL_EVENT_ROOM`) once escaped. When a bound on the whole card's escaped size
   passes `MAX_EVENT_BYTES` − 1,024 B, the card is measured as it is sent, and its last kept
   diffs, then its raw input, are left out until it fits (the title then says "diff too large to
   show").
7. **`TEXT.promptTooLarge`** (Section 3). A prompt whose JSON plus 1,024 B of envelope would pass
   `MAX_PENDING_WRITE_BYTES` gets `promptBlocked` with "The prompt is too large to send to this
   agent", and the session lives.
8. **Current ids are exact.** A current mode id, a select option's `currentValue` and
   `currentModelId` past their limit are left out (null or `""`), never cut.
9. **Plan statuses and other agent-keyed lookups.** A plan entry status outside the spec's values,
   and any agent string used as a lookup key (kinds, modes, option kinds, tool ids), is looked up
   by own key, in the sidecar and in the webview, and falls back to the default.
10. **Quitting and `stdio.ts`** (Section 2, Stopping). `stdio.ts`'s end handler calls `closeAll`
    before it waits for pending requests, a second change to that otherwise frozen file. Every
    agent connection (sessions, sessions still starting, listings, checks) is tracked and stopped
    with the same steps; a session that finishes starting after the quit began is closed. The
    core's 2 s kill stays the backstop.
11. **The login probe** (Section 2). The probe prints the `PATH` first in its own NUL-framed
    block, then the agent variables, then `env -0`; the core reads up to 3 ×
    `MAX_LOGIN_ENV_BYTES` + 65,536 B (3,211,264 B) and drains the rest, so the shell exits
    normally and a large environment never loses the merged `PATH`. One recently read `PATH`
    (reused for 30 s) serves Settings, starts, "Check" and refreshes; "Check" and a manual
    refresh read it again.
12. **A terminal launch** (Section 2, Decision 13). When the app's own environment already holds
    a variable, the login environment does not replace it; only the merged `PATH` is always set.
13. **No bare name on Windows** (Section 1). The agent table finds a program only with one of
    `AGENT_PATHEXT`'s extensions (`peroun_paths::find_program_as`), never a name without one.
14. **`agents.json` is checked on load** (Section 1). `parse` checks each custom agent as the
    dialogs do (name, arguments, program path), each chosen path's `program_refusal`, and unique
    `custom-<n>` ids; a failure is a file that does not parse (kept as `agents.json.bad`, with the
    notice). A save never replaces a file the run could not read or parse.
15. **Other agents' starting environment** (Section 2). Listings, checks and ACP sessions start
    from a copy of the sidecar's environment taken in `main.ts` before any query, so a variable
    the default agent's library sets never reaches another agent; masking uses the same copy.
16. **Closed histories** (Limits). `MAX_CLOSED_ACP_HISTORY_BYTES` (67,108,864 B) bounds the
    histories of closed ACP sessions together; the oldest closed are emptied to their last entry,
    the `closed` event. At quit no refresh starts after a session closes.
17. **Program paths** (Section 1, P6-T07). A chosen or custom program is kept and launched in the
    plain form the owner picked, not its link target; consent stays keyed on the canonical path,
    so a changed link target asks again. Two first starts of one program share one dialog.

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
- Any table row that Section 10's rule stopped, with its reason: `goose acp`, whose `session/new`
  answers `-32603` until `goose configure` has run in a terminal (P6-S1's E1), so it needs a
  sign-in path for configuration errors.
