# Architecture

Peroun is a [Tauri 2](https://tauri.app) desktop app: a Rust core and a React + TypeScript user
interface in the system web view, plus a Node.js sidecar that runs the default agent's SDK and
speaks the Agent Client Protocol to other agent programs.

```text
┌──────────── Tauri 2 window (React + TS + Vite), macOS / Windows / Linux ──────────────┐
│ Sessions │ Tabs: chat · editor · viewer · terminal │ Plugins & MCP │ Profiles          │
└────┬───────────────────────┬──────────────────────────────┬───────────────────────────┘
┌────▼──────────────┐ ┌──────▼────────────────────────┐ ┌────▼─────────────────────────┐
│ Rust core         │ │ Agent sidecar (Node/TS)       │ │ Rust services                │
│ peroun-paths     │ │ AgentBackend interface        │ │ peroun-pty (ConPTY on Win)  │
│ peroun-index     │ │  ├ claude-sdk (Plan 2)        │ │ peroun-cli: `claude plugin` │
│ (SQLite FTS5)     │ │  └ acp: other agents (Plan 6) │ │   and `claude mcp` (Plan 3)  │
│                   │ │                               │ │ peroun-tables, peroun-docs   │
│                   │ │                               │ │ peroun-edit, peroun-lsp      │
│                   │ │                               │ │ peroun-reader (a process)    │
└───────────────────┘ └───────────────────────────────┘ └──────────────────────────────┘
```

## Components

| Component | Responsibility | Plan |
| --- | --- | --- |
| `peroun-paths` | Where the agent keeps its files and where its program is, on each OS | 1 |
| `peroun-index` | Reads session history files incrementally into a SQLite + FTS5 index; transcripts | 1 |
| `peroun-pty` | Pseudo-terminals for running agents and shells (ConPTY on Windows) | 1 |
| `app/src-tauri` | Window, app state, Tauri commands and events | 1 |
| `app/ui` | Sidebar, transcript, terminal, and later chat, viewers and editor | 1+ |
| Agent sidecar | `AgentBackend` implementations: the default agent's SDK, and `acp/` for other agent programs | 2, 6 |
| `peroun-cli` | Drives the agent's own CLI for plugins, marketplaces and MCP servers | 3 |
| `peroun-secrets` | OS keychain entries for connection profiles and MCP server values; the key helpers | 2, 3 |
| `peroun-tables` | Streams CSV and TSV and reads `.xlsx` sheets for the table viewer, within memory bounds; sort, find and filters; result tables; behind its `reader` feature, Parquet, `.xls`, `.xlsb` and `.ods` with their pre-scans, for the reader process only | 4, 4b |
| `peroun-reader` | The reader process: a program of its own that reads one isolated table file, or draws one Windows preview, under a memory cap and a seal | 4b |
| `peroun-reader-protocol` | The reader's requests and answers, its line codec and every reader and preview limit; the app depends on it, never on `peroun-reader` | 4b |
| `peroun-test-tools` | Test programs only, such as the fake query tool; never shipped | 4b |
| `peroun-docs` | Reads notebooks and slide decks into bounded models; checks a DOCX archive before the web view unpacks it | 4 |
| Viewers | The core's access rule, kinds and reads, the reader pool, the query tool, reject and drops (`app/src-tauri/src/viewer/`), and a lazy view per kind in `app/ui`, with review, filters, SQL and slides | 4, 4b |
| `peroun-edit` | Hashes, encodes and atomically replaces an edited file; compares unsaved text with the file on disk | 5 |
| `peroun-lsp` | The bounded language-server client: the language table, message framing, capped decoders, documents and server processes | 5 |
| Editor | The viewer tab's edit mode on a lazy editor library, the file tree, quick open, search in files, the staged view, and language features (`app/src-tauri/src/editor/`, `app/ui/src/editor/`) | 5 |
| `peroun-agents` | The agent table, custom agents, `agents.json` and its consented programs, and resolving an agent id to a launch | 6 |
| Other agents | Consent dialogs, starts, listings and checks in the core (`app/src-tauri/src/agents/`, `agent/acp.rs`); the agent choice, cards, badges and Settings → Agents in `app/ui/src/agents/` | 6 |
| `peroun-winproc` | Windows job objects and process start times, the shell's image factory for still previews and its "Open with" dialog; with `peroun-reader`'s allocator, the only `unsafe` code | 7, 4b, 9 |
| `peroun-config` | The agent's configuration levels and locations, the scan of its files, settings parsed with spans and edited in place, shape and front matter checks, hooks, code and guard keys, and masking | 8 |
| Configuration view | The config write rule, previews, backups, turned-off hooks, test-runs, native confirmations and restart notices in the core (`app/src-tauri/src/config/`); the view, forms, hook editor and review dialog in `app/ui/src/config/` | 8 |
| Release 1.0 parts | Files from outside (`outside.rs`), "Open with…" (`open_with.rs`) and tree attaches (`attachments/tree.rs`) in the core; the pending options in the sidecar; the tasks bar, pane dividers, tree drags, the open-with menu and in-window notices in `app/ui` | 9 |
| `peroun-notify` | The `peroun-notify` helper an agent's hook runs in a terminal tab, and the one-line format and limits the core's channel reads | 10 |
| Release 1.1 parts | Source control steps (`editor/scm.rs` over `peroun-git`'s `stage`, `step`, `commit`, `branch` and `sync`), file operations and Save As (`editor/files.rs`, `editor/save.rs` over `peroun-edit::files`), the consent module (`editor/consent.rs`), sign-in (`agents/signin.rs`, `agents/account.rs`), the notify channel and hook entries (`notify_channel.rs`, `config/notify_hooks.rs`) and the session folders' states (`session_folders.rs`) in the core; account requests and plan limits in the sidecar; source control, file actions, parked terminals and drops, the plugin watcher, file links, other folders, terminal attention and plan limits in `app/ui` | 10 |
| Release 1.1.1 parts | The help-decided sign-in route, the status poll, the code path and the sign-in tabs' state (`agents/account.rs`), the MCP sign-in route (`extensions/core.rs`) and a quiet first start (`state.rs`) in the core; the sign-in panel and its guide (`profiles/`), the problem rows' "Sign in" and reconnects (`extensions/mcp/`, `workspace/mcpRecheck.ts`), Other folders' "Show all" and the activity bar's checklist (`workspace/`) in `app/ui` | 11 |

## Release bundles

`cargo tauri build --config app/src-tauri/tauri.release.conf.json` runs `cargo xtask bundle-prep`
first. It builds the interface and the sidecar, stages the compiled sidecar with the one runtime
package it imports (the agent SDK, without its per-platform CLI packages, since the app runs the
user's own `claude`) and builds the two key helpers, `peroun-key` and `peroun-mcp-env`, and the
notify helper, `peroun-notify`, for the target, and builds the reader, `peroun-reader`, in a cargo
invocation of its own, so the app's build never turns on the Parquet code. The bundle ships the
sidecar under `sidecar/` in the app's resources, the helpers and the reader next to the app binary
(named in `tauri.release.conf.json`; the portable Windows archive holds the same four `.exe` files,
which `xtask/tests/release_workflow.rs` checks), and the license files. The release check
`app_tree_has_no_parquet` reads the app's dependency tree for each target. At start the app runs
`sidecar/main.js` from its
resources when it is there, and the development build in the source tree otherwise. Node.js is not
bundled: the app looks for `node` on `PATH`, the login shell's `PATH` and the usual
version-manager folders.

The release workflow (`.github/workflows/release.yml`, steps in
[publishing.md](publishing.md)) builds macOS on both architectures, Windows x64 and Linux x64 and
arm64 from a `v*` tag. Each row checks its files against its `files` list; the publishing job
writes `SHA256SUMS`, attests every file and the checksums with a build provenance attestation,
and only then creates the release.

The bundles declare the viewer's file types without ever taking a type's default: on macOS
`tauri.macos.conf.json` lists them with role `Viewer` and rank `Alternate`, plus text and source
code; on Windows there are no stock associations, and an NSIS hook (`windows/open-with.nsh`) and a
WiX fragment (`windows/open-with.wxs`) write only each extension's `OpenWithProgids` entry and the
`Peroun.Document` class's open command (the NSIS hook also the app's `SupportedTypes`), removed on
uninstall; on Linux the committed desktop template's `Exec` line takes files (`%F`) and has no
`MimeType` line. A push to a `release-dry/**` branch is a dry run: every row
builds and checks its files, and nothing is uploaded or published. `cargo xtask apt-repo` writes
the flat apt repository's indexes from the two `.deb` files; signing them and the other
outward-facing steps (winget, code signing, token-only checks) are the owner's.

## Data flow for the session list

1. `peroun-paths` finds the agent's projects directory.
2. `peroun-index` discovers session and subagent files, reads only bytes appended since the last
   run, parses each line tolerantly, and stores metadata and search text in SQLite.
3. A file watcher re-syncs changed files; the UI reads through its own connection and refreshes on
   an `index-updated` event.
4. Other agents' sessions come from their own session lists, read only on the owner's action and
   after one of their sessions closes, and stored beside the default agent's (see
   [Other agents](#other-agents)).

## Threads and connections

| Thread | Owns | Does |
| --- | --- | --- |
| Main (Tauri) | The window and the event loop | Builds `AppState` in `setup`, registers it, and only then creates the window, so the UI's first requests always find it. The outside log is managed on the builder before `setup`, so a file named by macOS's open event at a cold launch is kept |
| `peroun-index` | The writer connection to `index.db`, through the `Indexer` | Waits for the projects directory if it is missing (checking every 5 s), runs the first full sync, starts the watcher, then re-syncs the paths the watcher reports |
| `peroun-watch` | The file watcher | Debounces changes under the projects directory and calls the index thread's sync |
| Tauri's blocking pool | Nothing; it borrows `AppState` | Runs every command that reads SQLite, files or starts and stops terminals, so the async runtime never blocks |
| `peroun-pty-read`, `peroun-pty-wait` | One terminal each | Forward output and the exit code to the UI |

The index lives in the app data directory (private to the user on Unix: `0700` for the
directory, `0600` for `index.db`, `-wal` and `-shm`). It is a cache: when it is damaged or from
another schema version it is deleted and rebuilt. Commands read through a separate reader
connection, so a long sync never blocks the session list; both connections wait up to 5 s for a
lock. When the index cannot be opened at all, or no home directory is found, the app still opens
and shows the reason in the status bar (`IndexStatus.lastError`).

## IPC

Commands (UI to Rust, through `invoke`):

| Command | Arguments | Returns |
| --- | --- | --- |
| `list_sessions` | `q: { repo, limit, offset }` | Top-level sessions, newest first |
| `search_sessions` | `text`, `limit` | Sessions matching in title, prompt or file |
| `session_children` | `id` | Subagent sessions of a session |
| `session_parent` | `id` | The parent id of a subagent session, if any |
| `index_status` | none | `{ indexing, filesDone, filesTotal, sessions, lastError }` |
| `get_transcript` | `id` | The session's transcript items |
| `pty_open_resume` | `sessionId`, `cols`, `rows` | A terminal id running the agent's resume command |
| `pty_write` | `id`, `dataBase64` | Nothing; sends keystrokes |
| `pty_resize` | `id`, `cols`, `rows` | Nothing; the first resize also releases buffered output |
| `pty_close` | `id` | Nothing; ends the terminal's process tree |

Events (Rust to UI):

| Event | Payload | When |
| --- | --- | --- |
| `index-updated` | `SyncReport` | After the first sync and after each sync that changed files |
| `pty-data` | `{ id, dataBase64 }` | Terminal output |
| `pty-exit` | `{ id, code }` | The terminal's process exited |

## Terminals

`PtyHub` in `app/src-tauri` holds every open terminal by id. Output produced before the UI has
attached is buffered (up to 1 MiB) and released on the first resize. A terminal's environment is
the app's own, minus `CLAUDECODE` and `CLAUDE_CODE_*` variables, so an agent started from a
Peroun launched inside an agent session does not think it is nested. Closing a terminal ends its
whole process tree (see [Process trees](#process-trees)); on exit all terminals are closed in
parallel.

## Process trees

What Peroun starts ends with whatever owns it.

- **Unix: process groups.** A terminal's shell, the sidecar, each agent program and each CLI run
  lead a process group of their own, and ending one signals the whole group. A child that starts
  a new group of its own may outlive it.
- **Windows: job objects.** Peroun puts each sidecar and each terminal's process in a job
  object as soon as it starts (a reader process and a query tool run get one too; see
  [The reader process](#viewers)), before the sidecar gets its first request. The job permits no
  breakaway and ends every process in it when it is terminated or its last handle closes, so a
  tree ends even when its root has already exited, and the app's exit or crash ends it too. A
  program under `node`'s own job that breaks away climbs to Peroun's job and stays there. When
  the sidecar ends, the core runs its stop and the recorded agents' ends, then terminates the
  job; closing a tab terminates its job and dropping it ends what the shell left. Without a job
  (one that could not be made or joined, logged once), and for language servers, CLI runs and git
  runs, `taskkill /T` ends the tree by its root's pid. Start times that guard a recorded pid come
  from a system call.
- **`unsafe` code.** `peroun-winproc` wraps those calls over `windows-sys` in `src/windows.rs`,
  and the shell's image factory, a COM interface reached through the `windows` crate, in
  `src/thumbnail.rs`, with a `// SAFETY:` comment per `unsafe` block and every handle owned by a
  type that closes it on drop. `peroun-reader`'s `src/alloc.rs` holds one `unsafe impl
  GlobalAlloc` around its capped allocator, so a refused allocation exits instead of aborting.
  Every other crate keeps the workspace's `forbid(unsafe_code)`; the gate's `unsafe code` step
  holds the exceptions to AGENTS.md's table
  ([ADR 0017](adr/0017-windows-process-control.md)).

## Plugins and MCP manager

The Plugins and MCP view in the activity bar has three tabs, Plugins, MCP servers and
Marketplaces, and a folder picker: Everywhere, or one folder the app knows. Its code loads only
when the view is first opened.

- **The agent's own tool does the work.** Peroun never edits the agent's configuration files.
  Every list, install, enable, update, add and remove runs the agent's command-line tool through
  `peroun-cli`, with a time limit, capped output and terminal control sequences stripped; parsers
  keep what they know and ignore the rest. `ExtensionsCore` in `app/src-tauri` queues these runs
  as jobs. A command returns a job id at once; the result arrives as an `ext-job` event, and a
  change the UI should re-read as `ext-changed`.
- **The core asks before code runs.** Installing a plugin, adding a local-program server,
  setting a health command and removing a marketplace each show a native confirmation the core
  reads itself, so the web view cannot answer it. A value that looks like a secret and
  cannot leave the agent's configuration gets its own dialog, with Cancel first.
- **Values live in the keychain.** Environment and header values a user types go to one OS
  keychain entry per server through `peroun-secrets`. The agent's configuration names only the
  keychain helper `peroun-mcp-env`, which starts the server with its saved environment or prints
  its saved headers, and `extensions.json` in the data folder records which entry belongs to
  which server. Values cross IPC once, from the UI to the core, and never back. See
  [ADR 0012](adr/0012-mcp-secrets-and-consent-in-the-core.md).
- **Status from three sources.** A server's badge comes from open sessions first (live status
  from the sidecar), then the last check (the tool's list command, which starts every configured
  local server), then the user's health command when the check could not tell. Checks run on
  Check now, or on an interval while the tab is open. A server that failed or needs sign-in in
  an open session puts a problem marker on the activity bar item.
- **Network only on request.** Peroun itself makes no network calls. The agent's tool reaches the
  network on Show available plugins (it contacts the plugin directories), on Check now (it
  contacts every configured remote server), on opening a server's details (it contacts that
  server), and when a marketplace is added or updated. The UI says so before each.
- **Open sessions keep their plugins.** After a plugin change a banner offers to reload open
  sessions; a session where that would cost an uncached request is held until the user agrees.

## Composer and sessions

The message box, the chat's message actions, the tasks panel, the Changes view and the session
marks. The design and its decisions are in the
[composer and sessions spec](specs/2026-12-25-composer-and-sessions.md).

- **The attachment store.** The core keeps each session's waiting attachments in memory and
  hands the web view only an id, the name, the type, the size and, for images, a small preview.
  It reads a file only when the user chose it: from its own file dialog (`attachment_pick`) or
  from a native drop it saw itself in the last 60 s, each drop used once
  (`attachment_add_paths`), or from a tree attach (`attachment_add_tree_paths`, see
  [Release 1.0](#release-10)); pasted image bytes come from the user's paste
  (`attachment_add_image`). Image types are read from the bytes and the size from the header,
  without decoding; SVG and names with control or bidirectional characters are refused. On send
  (`agent_prompt` with the attachment ids) images become image blocks before the text, and
  files and folders become mentions after it; the history keeps names and sizes, never image
  data.
- **Mentions.** `workspace_files` lists a session folder's paths for the mention picker: the
  tracked and untracked files git does not ignore, or outside a repository a bounded walk that
  skips dot-entries and `node_modules`. It returns paths only, never contents.
- **The queue lives in the web view.** Messages written while the agent works wait in the
  window's memory per session and go one at a time after a turn that ended normally; nothing is
  written to disk.
- **The rewind consent.** Every message Peroun sends carries a message id that the web view
  makes and the core checks (a lowercase UUID, never reused in a live session). For
  `agent_rewind_files` and `agent_fork` with rewind, the core asks the agent for a dry run,
  shows the files it lists in a native confirmation (Cancel is the default) and only then
  rewinds; the web view cannot pass a file list or skip the dialog. Both work only while the
  session is open and idle. A fork starts a new session from before the message, with the
  restart's folder, profile and mode.
- **Background tasks.** The sidecar maps the agent's task frames to `task` events, cleaned and
  bounded: `local_bash` is a shell, or a monitor when its `tool_use_id` names a `Monitor` call;
  `local_agent` a subagent; `local_workflow` a workflow with its `workflow_name`; `mcp_task` a
  monitor; any other type `other` with its type word; `ambient` and `parentTaskId` are kept.
  `agent_stop_task` and `agent_background_tasks` stop a task or move a running command to the
  background. `TasksSlot` shows a one-line strip until a task that is not ambient exists, then
  loads the lazy `TasksPanel` chunk, which holds the tasks bar and the panel.
- **The git readers.** `git_changes` and `git_file_diff` in `peroun-git` run git as an argument
  list with `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, `-c core.fsmonitor=false`,
  `--no-ext-diff`, `--no-textconv` and a 10 s limit, so a repository's configuration cannot run
  a program and the index is never locked under the agent. They take only an open session's
  folder or a known repository, and paths that stay inside it. Ignored files are named, never
  read; diffs compare with the last commit and stop at 20,000 lines or 2 MiB. The Changes view
  is a lazy chunk and shows bidirectional and zero-width characters as visible marks.
- **Session marks.** Names, pins, archive and unread marks live in the web view's storage under
  `peroun.sessionMeta`, keyed by the agent's session id, at most 5,000 entries. The row menu and
  the rename dialog are a lazy chunk.
- **The shell terminal.** `pty_open_shell` opens the user's shell in an open session's folder
  or a known repository (else the home folder) through the same `PtyHub`, with the user's own
  environment less the nested-session markers.

## Viewers

Read-only tabs for the files sessions touch. The design and its decisions are in the
[viewers spec](specs/2026-12-26-viewers.md); the access rule is
[ADR 0013](adr/0013-viewer-file-access.md).

- **The access rule.** `viewer_open` admits a path only when, before it is resolved, it is
  absolute, holds no `..` and lies under a known folder (known repositories and open session
  folders), is a file the core resolved for a chat link, or a file the core granted in this run
  (its own Open File… dialog, `viewer_pick`, or a relative open from a granted file), or a file
  the system dropped on a pane (`viewer_open_dropped` claims it from the attachments' drop log,
  each path once within 60 s, and `ViewerState::admit_dropped` makes the file its own root, so
  its neighbours do not load; Open File… keeps the picked file's folder as its root); then its
  canonical form must be a regular file inside that root. A file from outside is admitted the
  same way, claimed once from the outside log by `viewer_open_outside` (see
  [Release 1.0](#release-10)). Links and the viewer share one lexical
  check. The answer is an opaque viewer id that keeps its root; every later read names the id,
  never a path, and checks the root again. At most 256 ids are open; an id a tab reads is never
  evicted, and every id is forgotten when the page loads again.
- **Kinds and reads.** `viewer/kind.rs` decides the kind from the first bytes and the name.
  `viewer_text` decodes UTF-8 or UTF-16 text; `viewer_bytes` answers raw bytes, which the web
  view turns into a `blob:` URL (the only change to the CSP is `blob:` in `img-src`). Each kind
  has a size limit; reads open the file once, as a regular file, without blocking on special
  files, and refuse a file whose kind changed since it was opened. `viewer_stat` gives the
  size and modification time the open tab polls every 2 s while visible.
  `viewer_open_relative` resolves a Markdown image or link inside the id's root.
- **Changes.** `git_file_diff_full` in `peroun-git` gives a file's hunks against the last commit
  with whole-file context, under the same hardening as the Changes view's readers. `file_facts`
  names the file's own repository, the nearest folder holding `.git` (a folder or a file) between
  the file's folder and the granted root (`own_repository`), else the root when a folder above it
  holds one, so a file of a nested repository is compared with that repository. A file git does
  not track (`FileDiff.status` `untracked`) shows with no marks and "Not committed yet".
- **`peroun-tables`.** Streams CSV and TSV and reads `.xlsx` sheets behind a ZIP guard (entries,
  declared and counted unpacked sizes, the packing ratio), a bound on shared strings and on the
  sheet's box, and page and sample budgets. The table commands (`table_open`, `_rows`, `_status`,
  `_sort`, `_find`, `_filter`, `_select_sheet`, `_set_header`, `_close`) run off the IPC thread;
  at most 16 tables are open, result tables included. Filters (`filter.rs`) hold column
  conditions and an any-cell text, all of which must hold, and keep a list of the matching rows'
  numbers up to 5,000,000 rows; sort and find then work inside it. An in-process table filters
  on a worker thread and shows the rows found so far.
- **Table routing.** `TableState` keeps a `Box<dyn TableOps>` per table id, so a table read in
  the app, a table read in a reader process (`ReaderTable`) and a result table share every table
  command. `table_open` sends a file to the reader pool when its kind is `table` (from its bytes)
  and its extension is `.parquet`, `.xls`, `.xlsb` or `.ods`; everything else opens in process.
  The app is built without `peroun-tables`' `parquet` and `reader` features, so a misnamed file
  of those formats answers "not supported" in process, and no hostile parser runs in the app.
- **The reader process.** `viewer/isolated.rs`'s `ReaderPool` is the only code that starts
  `peroun-reader`: one per isolated table, at most 4 (the least recently used ends first, its view
  saying "Closed to make room; Reload"), plus one Windows preview at a time outside that count; a
  reader idle for 300 s ends and the next request starts it again at the view's place. It starts
  as an argument list with `--serve`, an empty environment (on Windows only `SystemRoot`) and the
  app's temporary folder; requests and answers are one JSON line each (`peroun-reader-protocol`,
  at most 32 MiB). Its standard error is read to its end and dropped, as it may quote document
  text. The reader's global allocator caps its heap at 1 GiB and exits with status 86 when it
  refuses; on Linux it also sets a 4 GiB address-space limit, and on Windows the host puts it in a
  job with a 1.5 GiB memory limit, one active process, kill on close, and an unhandled exception
  ending it at once. It opens the file with `peroun-tables`' grant rules, then seals itself before
  it reads a row: on Unix every descriptor hole filled with `/dev/null`, no file write
  (`RLIMIT_FSIZE` 0) and no new descriptor, on Linux also no new process (`RLIMIT_NPROC` 0) and no
  new privileges; on Windows the job's one-process limit stands for the seal. An `.xls`, `.xlsb`
  or `.ods` workbook is still parsed before the seal, which Plan 4c moves after it. Each step has
  a time limit (start 10 s, open 60 s, a page 30 s, sort, filter and find 120 s); past it, or on a
  crash or a broken line, the host ends the reader and the view offers the default app. A filter
  in a sealed reader runs inline, since a sealed Linux reader cannot start a thread. `.xls`,
  `.xlsb` and `.ods` are pre-scanned first by Peroun's own compound-file, record and streaming XML
  readers, which refuse a forged size before the sheet library allocates for it. The seal stops a
  parser's logic bugs, not code run through a memory-safety bug; it is not an operating-system
  sandbox.
- **SQL.** `viewer/query.rs` finds the query tool (`duckdb`, 1.2.0 or later) on the login
  shell's `PATH` at start, or takes the one picked in the core's own dialog (`viewers.json`,
  written only by Choose… and Use found). `table_query` takes the table's `TableSource` (path,
  delimiter, header), starts the tool as an argument list in a new private scratch folder with
  `config::run::run_vars`' environment, and writes a prelude to its standard input: the
  settings that turn off extension loading, the load of the one file as `t`, then external
  access off, the configuration locked, `.safe_mode` and a sentinel row, before the owner's SQL.
  Only the result after the sentinel's is read, so a run that stopped before the lock shows the
  tool's error. Output is capped (16 MiB, 64 KiB of errors), a run lasts at most 60 s and two
  run at once; the scratch folder is removed after. The result becomes a result table
  (`memory_table.rs`) under a table id of its own.
- **`peroun-docs`.** `notebook_read` streams a notebook into a bounded model (cells, outputs,
  images, ANSI removed) and `slides_read` reads a deck into an outline with notes. Before
  `viewer_bytes` hands a DOCX to the web view, `check_docx_package` bounds its archive and its
  XML and refuses an archive that another reader would list differently.
- **The quick preview.** On macOS `viewer_quick_look` runs `/usr/bin/qlmanage -p` as an argument
  list off the main thread, replaces an open preview and stops it when Peroun quits. On Linux a
  thread started at launch lists the session bus's names with `gdbus` (only when
  `DBUS_SESSION_BUS_ADDRESS` is set, starting nothing), and where the desktop's previewer is
  found, the same command calls its `ShowFile` with the file's percent-encoded URI.
- **System previews on Windows.** `viewer_system_preview` asks the reader pool for a one-shot
  reader that draws a still image (at most 1,024 px, 16 MiB, 20 s) through the shell's image
  factory, thumbnails only, never a type's icon; shell links and shortcuts and files kept in the
  cloud are refused before the shell is asked. The answer is PNG bytes, shown like any image.
- **Documents.** `slides_layout` reads a deck's shapes, text, pictures, tables and backgrounds
  into a bounded layout model (`peroun-docs`' `layout.rs`), and `slides_media` answers only the
  pictures it names. `notebook_read` adds ANSI spans and widget trees read from the notebook's
  saved state. `viewer_pdf_cmap` answers a standard character map by name from the frontend
  files the app embeds, so the PDF library never fetches a URL. An HTML file's relative
  stylesheets, images and fonts are inlined by the view, which parses the file with `DOMParser`
  (nothing loads or runs) and reads each file through `viewer_open_relative` and `viewer_bytes`.
- **The review path.** The core sends each hunk of `git_file_diff_full` with its `changes`
  (`peroun_git::hunks::changes`: the runs of the whole-file hunk, each with a fingerprint, a
  SHA-256 of its old start and its lines), so the view never hashes. Comments and accept marks
  live in the webview: comments in the tab's review store, marks in the window's memory by
  repository, path and fingerprint. "Send to session" goes through `SessionLinksContext`, which
  the workspace provides beside the open-file context: `reviewSessions` lists the open sessions
  whose folder holds the file and `sendToSession` appends the review text to that session's
  draft, which only the owner sends. Reject calls `viewer_change_revert` with the change's
  reference and the hash `viewer_text` answered: `change_revert_with` re-reads the file, checks
  the hash, asks git for the same diff, finds the change by its fingerprint, rebuilds the text
  and saves it through `editor_save_routed`, so the editor's write rule, or Plan 8's config write
  rule with its confirmations, applies. Its answer holds the text from before, which Undo writes
  back through `editor_save` while the file still has the hash the reject wrote.
- **Lazy views.** The first chunk holds only the viewer slot and the open-file context.
  `ViewerView` (header, router, errors, the stamp poll) and one view per kind (`CodeView`,
  `TableView`, `ImageView`, `PdfView`, `MarkdownView`, `HtmlView`, `NotebookView`, `DocxView`,
  `PptxView`) are lazy chunks; their shared parts are `viewerShared`. The review parts
  (`ReviewParts`), the SQL bar (`SqlBar`), the slides (`SlideView`) and the system preview
  (`SystemPreview`, loaded only on Windows) are lazy chunks of their own, as is the app
  framework's webview module a pane loads on its first drop. Code is tokenized in a
  lazy worker; the PDF library, its worker and two image decoders, and the DOCX library, load
  only with their views. Each has a budget in `app/ui/lazy-chunks.d/`, and the gate fails a lazy
  chunk without one.
- **Untrusted content.** HTML files and notebook HTML outputs render only in a sandboxed frame
  with no permissions and its own CSP meta; Markdown renders no raw HTML and loads no remote
  image; DOCX renders in a shadow root with links held and no frames; PDF annotations are
  off. Markdown images load four at a time, at most 64 and 64 MiB a document.

## Editor

Editing, finding files and language features. The design and its decisions are in the
[editor spec](specs/2026-12-27-editor.md); the write rule is
[ADR 0014](adr/0014-editor-writes.md) and the language client
[ADR 0015](adr/0015-language-servers.md).

- **A mode, not a tab kind.** A viewer tab of kind code, Markdown or HTML gains the mode `edit`,
  so one tab per file, its key, placement, reopen stack and stamp poll stay as the viewers made
  them; `ViewerView` renders the lazy `EditorView` in that mode. The editor keeps the code
  viewer's tokenizer worker and change overlay. A save never changes the text in the editor, and
  a stamp poll or turn end reads the file again only when its stamp moved, then reloads only
  when its hash changed.
- **The write rule.** `editor_save` (`app/src-tauri/src/editor/save.rs`, on `peroun-edit`)
  writes only the file of a granted viewer id, and checks again at every save: the canonical
  path is a regular file inside the id's root, it lies in a known folder or is the file the
  core's own dialog picked, no path component is `.git`, it is not a read-only grant, its kind is
  still text, it read without loss, the encoded text fits the 10 MiB text limit, and the process
  may write it (effective access on Unix, the read-only attribute on Windows). The web view sends
  the base hash it loaded; the core reads the file again, answers a conflict when the hashes
  differ or the file is gone, and checks once more just before the rename. The bytes go to an
  exclusively created `.peroun-<16 hex digits>.tmp` in the file's own folder with its permission
  bits, are flushed, and are renamed over the file (the folder is flushed too on Unix); any
  failure removes the temporary file. Encoding, BOM and line ends are written back as read; a
  file with mixed line ends saves only after the owner picks LF or CRLF. Unix refuses a file with
  several hard links; Windows retries a rename over a file held open three times over 300 ms.
  `editor_compare` diffs the unsaved text with the file on disk through `git diff --no-index` in
  the app's own cache folder, outside any repository.
- **Unsaved text and the guards.** `editor/dirty.ts` keeps the unsaved editors by path and parks
  an editor's text, undo history, base and line ends when its tab remounts. The guards, Save and
  Save All and the quit answer live in the lazy `edits` chunk, which the workspace loads at
  mount; only lazy editors mark files, so nothing is unsaved before it arrives. The web view
  reports its unsaved count with `editor_dirty`; `editor/guard.rs` holds the window close and the
  quit while it is above zero, sends `editor://quit-requested`, and exits on `editor_exit`. On
  macOS ⌘Q is a plain menu item, since the system's own Quit ends the app without a hook. If the
  guards cannot load, closes and quits that would drop text are refused with a line naming the
  files.
- **Files, search and git status.** `files_list` (`editor/tree.rs`) lists one folder level of a
  known folder, never `.git`, never following a link, at most 10,000 entries; a folder holding
  `.git` is flagged `repo`, and the tree asks `git_status` of such a nested repository, once
  expanded, for its files' marks (at most 16 per tree). `files_search`
  (`editor/search.rs`) runs `git grep` with the Changes view's hardening, `--threads=1`, `-e`
  before the query and literal pathspecs, reads its output through a bounded channel and stops
  it at 2,000 matches, 32 MiB of output or 10 s. `git_status` and `git_file_diff_side`
  (`editor/git.rs`) read `git status --porcelain=v2` and the staged and unstaged diffs under the
  same rules; nothing writes to the repository. Quick open reuses `workspace_files`.
- **The language client.** `peroun-lsp` holds the language table (one row per server), the
  framing reader (ASCII headers of at most 8 KiB, a body of at most 16 MiB), decoders that keep
  only capped fields while they read, the document copies that apply UTF-16 changes, and the
  server process. The hub in `editor/lsp.rs` runs at most 8 servers, one per language group and
  project root, stops one idle for 5 minutes, and names documents to the web view by an id, never
  a path. A single writer thread feeds each server from a queue of at most 32 MiB, so no caller
  blocks on a pipe; a full queue stops the server. Every answer is capped (completion items,
  hover, diagnostics, definition targets, progress) before it reaches the web view; no server
  message is forwarded as it came.
- **Process supervision.** A server is the table's program, or the owner's choice from the core's
  dialog, found on the login shell's `PATH` and started as an argument list with the table's
  arguments only. It leads its own process group on Unix and runs in a job object with
  `CREATE_NO_WINDOW` on Windows (`process-wrap`), so its children end with it. Stopping is
  `shutdown`, `exit` a second later and a kill of the group a second after that; on quit every
  server stops at once, within 3 s. A server that ends is restarted at most 3 times in 5 minutes.
- **Consent and read-only grants.** No server starts in a folder until the owner turns language
  features on for it from the consent bar, which names the program; the core checks the folder
  again and keeps the choice, and chosen programs, in `editor.json` in the app's config folder.
  A file a definition names outside every known folder becomes a read-only grant: its own root,
  a list of its own of at most 512, opened but never saved.
- **Lazy chunks.** The first chunk holds only the slots. Each new chunk has a budget in
  `app/ui/lazy-chunks.d/`: `editorLibrary` (the editor library's modules) 119 KiB, `EditorView`
  16 KiB (with the find and replace panel Peroun builds), `editorLanguage` (the language glue,
  loaded only for a file with a server) 7 KiB, `editorShared` (the change model and line parts
  shared with `CodeView`, and the lazy wrappers) 6 KiB, `ExplorerPanel` 7 KiB, `SearchPanel`
  5 KiB, `QuickOpen` and `LanguageSettings` 3 KiB, `notify` (notices and the dock badge) and
  `UnsavedDialog` 2 KiB, and `edits`, `dirty` and `useModal` 1 KiB each. To make room, the
  chat's `QueueList`, `QuestionCard` and `DiffView` (2, 2 and 3 KiB, with `wordDiff` 2 KiB) left
  the first chunk.

## Other agents

Sessions with agent programs other than the default agent, over the Agent Client Protocol. The
design and its decisions are in the [other providers spec](specs/2026-12-28-other-providers.md);
which programs may run, and how, is [ADR 0016](adr/0016-agent-programs.md).

- **The ACP client in the sidecar.** `sidecar/src/acp/` is a second `AgentBackend` and Peroun's
  own bounded client, not the protocol library. `connection.ts` starts one process per session as
  an argument list with `shell: false`, leading its own process group on Unix, and reads its
  standard output as newline-framed JSON-RPC: a message of at most 8 MiB, malformed lines counted
  and 100 of them ending the session. One writer feeds the agent and stops it when more than
  16 MiB wait; standard error stays in a 256 KiB ring in the connection and is never logged.
  Stopping is `session/close` when offered, the end of input, then `SIGTERM` and `SIGKILL` to the
  group a second apart (`taskkill /T /F` on Windows, inside the sidecar's job); at quit every
  agent gets the steps at once.
  `decode.ts` turns each message into Peroun's own capped types, `map.ts` turns `session/update`
  into the chat's events under per-period budgets that never hold control events, coalesce state
  events and drop bulk ones with a visible notice, and `requests.ts`, `signin.ts` and `options.ts`
  answer permission requests with the option the owner picked and handle sign-in, modes, models
  and options. `list.ts` lists or describes an agent in a short-lived process. Every limit is a
  named constant in `acp/types.ts`; what the sidecar keeps for a session stays under
  `MAX_SESSION_KEPT_BYTES`, and strings it keeps from agent input are copies. Peroun declares no
  file system or terminal capability, so the agent uses its own tools.
- **In the core.** `AgentHost` keys an ACP session, keeps its history (2,000 events and 64 MiB; all
  closed ones together 64 MiB) and replays it to a reloaded web view like any session. The sidecar
  reports each agent process with its pid and start time (`agent/process`, never forwarded to the
  web view); `agent/acp.rs` ends every recorded tree when the sidecar ends, crashes or is killed,
  and at quit, and only for a pid whose process started within 2 s of the recorded time. At most
  16 agent programs run at once.
- **The agent table and consent.** `peroun-agents` holds seven rows and finds each row's programs
  on the login shell's `PATH` (on Windows only with `.COM`, `.EXE`, `.BAT` or `.CMD`). It keeps
  `agents.json` in the config folder: chosen programs, at most 32 custom agents and at most 256
  consented canonical paths, checked on load as the dialogs check them, written atomically and
  never over a file the run could not read. It resolves an agent id to a `Launch`; the web view
  never names a program or an argument. `app/src-tauri/src/agents/` shows the consent dialog
  before a program's first start by a session, a "Check" or a refresh, with its command, its
  canonical path and, when it differs, the path it starts as; the web view cannot answer it, and
  two first starts of one program share one dialog. A `.cmd` or `.bat` program on Windows runs
  through `cmd.exe /d /s /c` only when neither its path nor its arguments hold shell syntax.
- **The login environment and masking.** On Unix the core reads the login shell's whole
  environment once at start, in the probe that reads its `PATH` (the `PATH` first in its own
  block, then the agent variables, then `env -0`; at most 2,000 variables and 1 MiB, all or
  nothing), and starts the sidecar with it as its process environment, so no value crosses IPC. A
  Peroun started from a terminal keeps its own values and takes only the ones it lacks. Variables
  that change how a program loads (`NODE_OPTIONS`, `LD_PRELOAD` and the like) are moved aside for
  Peroun's own `node` and moved back for each agent. Other agents start from a copy of the
  sidecar's environment taken before the default agent's library loads. Every text from an agent's
  process that leaves the connection, such as the standard error tail and its error messages,
  passes `maskSecrets` first: each environment value of 8 characters or more and each token shape
  becomes `…`. `SidecarSpec` and `LoginShell` print variable names only in `Debug`.
- **The listed sessions source.** `peroun-index`'s `SessionSource` trait has two sources: the
  file indexer for the default agent and `Listed` for another agent's own session list.
  `agents_refresh_history` runs on "Read sessions" in Settings → Agents, on "Refresh agent
  sessions" in the sidebar's menu and after an ACP session of that agent closes, never at start
  or for an agent without consent. It asks the sidecar's `agent/listSessions`, which pages
  `session/list` (5,000 sessions over at most 20 pages in 30 s), and `Store::replace_listed`
  replaces that agent's rows (`acp:<agent>:<id>`) in one transaction on a write connection of its
  own. Folders that are not plain local paths are dropped, the indexer's `clear()` keeps listed
  rows, and only their titles are searched. "Resume" starts the agent with the session id and the
  agent replays it.
- **Lazy chunks.** Each new chunk has a budget in `app/ui/lazy-chunks.d/`: `AgentSettings`
  4 KiB, `AgentOptions` 3 KiB, and `AgentPlan`, `SignInCard`, `ListedSession` and `agentsShared`
  (the lazy command wrappers) 2 KiB each. The first chunk holds only their slots, the agent choice
  and the badges; the Settings-only styles load with `AgentSettings` and `ListedSession`. To make
  room, the chat's `PlanCard` and `HooksItem` (2 KiB each) left the first chunk.

## Agent configuration

The default agent's own configuration, read and edited in place. The design and its decisions are
in the [agent configuration spec](specs/2026-12-30-agent-configuration.md) and its
[follow-up](specs/2027-01-03-agent-configuration-follow-up.md); why Peroun writes the files itself
is [ADR 0018](adr/0018-agent-configuration-writes.md).

- **The view.** "Agent configuration" in the activity bar opens the lazy `ConfigView` for
  "Everywhere" or one known folder, with the Settings, Hooks, Files and Other agents tabs.
  `config_overview` answers the levels (managed, command line, local, project, user), each level's
  files and items, the masked settings and the hooks; rows carry ids (`cfg-<n>`) the core maps to
  canonical paths, so the web view never sends a path back. While the view is visible,
  `config_stamps` compares sizes and modification times every 5 s, opening no file, and the overview
  is read again only when they changed.
- **Levels and provenance.** `peroun-config` is pure: roots from the environment the agent host
  gives the sidecar, the scan within fixed caps, a link out of a level's root listed read-only. For
  which level sets which key, the core asks the sidecar's `config/resolve`, which calls the agent's
  own merge engine for the folder (for "Everywhere", the empty `config-everywhere` folder in the
  app's cache folder, its project and local tiers dropped), so the winners shown are the agent's.
- **The config write rule.** Every config write (a form or hook save, a switch, a new file, a
  delete, a restore, an editor save of a config file from anywhere) goes through one writer lock
  in `config/write.rs`: the canonical path inside the config directory, a known folder's `.claude/`
  or its top instruction files, never a managed folder or `.git`; the file read again and its
  hash compared; the checks and the no-bypass rule run again on the bytes; then
  `peroun_edit::save`. A form edit is a span edit, so the rest of the file keeps its text, order and
  line ends. A preview holds the checked bytes under an id with the masked diff (git's, or
  Peroun's own line diff without git); only "Save" with that id writes them.
- **Code keys and the native confirmation.** The core compares the code keys of the old and new
  file (hook commands, the status line, loader variables in `env`, allow rules, shell lines in
  commands and skills) and their guards (deny rules, `disableAllHooks: true`, and a higher
  `false` outranking a lower `true`). Any new or changed code key and any lost guard asks one
  native dialog in the core, each change in full as it will be written, "Cancel" first; the web
  view cannot answer it, and a message over `MAX_CONFIRM_CHARS` or `MAX_CONFIRM_LINES` is refused.
  Turning a plugin on asks the same dialog. The mode that skips every permission prompt is shown,
  never written.
- **Backups.** Before every replace, delete and restore the file's bytes go to
  `<app data>/config-backups/<id>/` (`0700` and `0600` on Unix): the newest 10 per file, 64 MiB in
  all, never inside a write root. A restore is a reviewed save with the same checks.
- **Turned-off hooks.** Turning a hook off removes it in a reviewed save and keeps its exact JSON
  in `agent-config.json` in Peroun's config folder (at most 1,000 records); turning it on puts it
  back at the end of its group after the native confirmation.
- **Test-runs.** `config/run.rs` runs one command hook at a time after a native confirmation every
  time, which names the shell by its full path: in a new `0700` scratch folder under `config-runs`
  in the app's cache folder, the sample on standard input, an environment without Peroun's
  variables, connection settings, agent sockets or secret-looking values, for the hook's timeout or
  60 s, 64 KiB of each output kept, the whole tree ended at the limit. It is not a sandbox. Which
  hooks can run, and through which shell, is one rule in the crate,
  `peroun_config::hooks::Hook::run_shell`, that the overview's "Test run" and the run both call: a
  command hook of a known event with no `args` runs with no `shell` (the default), `"bash"` or
  `"powershell"`; any other `shell`, and every other hook, is refused with its line. `hook_shell`
  answers the program: on macOS and Linux `/bin/sh -c` for the default and `bash` (the agent runs
  both that way), and `pwsh`, else `powershell`, on the environment's `PATH` with `-NoProfile
  -NonInteractive -ExecutionPolicy Bypass -Command` and the agent's exit-2 suffix. Whether the
  program exists is decided at the run (`TEXT_NO_SHELL`), so a row can offer "Test run" on a machine
  that lacks it. The result names the shell by its short label (`HookRun.shell`).
- **The Windows run.** The same `run_with` as on Unix, the variables compared without regard to
  case. The default and `bash` run through `git`'s `bash.exe` with `-c`, searched in the agent's
  order (P8-S2's E1): `CLAUDE_CODE_GIT_BASH_PATH` when it names an absolute file, then
  `bin\bash.exe` of the install whose `git.exe` is on `PATH`, then `Git\bin\bash.exe` under
  `ProgramFiles` and `ProgramFiles(x86)`; `bash` without `git` answers `TEXT_NO_SHELL`.
  `"powershell"`, and the default without `git`, run through `pwsh.exe` on `PATH`, then
  `PowerShell\7\pwsh.exe` and `PowerShell\7-preview\pwsh.exe` under `ProgramFiles`, then
  `System32\WindowsPowerShell\v1.0\powershell.exe` under `SystemRoot`, with the Unix arguments. The
  shell starts with no window and is assigned at once to a job object that kills its tree on close
  (`peroun_winproc::Job::kill_on_close`); after the shell exits or at the limit the job is
  terminated, and at the limit `guard::kill_tree` (`taskkill /T /F`) also ends what started before
  the assignment took hold. A process that breaks away from the job can outlive the run.
- **Restart notices.** After a write `config/notice.rs` finds the open default-agent sessions it
  reaches (every one for the user level, the folder's own for a project file) and sends each one
  `notice` event through the host: whether the change applies now, to new sessions only, or after
  "Restart session", which the session menu offers and which resumes the session in the same tab.
- **The plugin listing.** `config/plugin_items.rs` answers `config_plugin_items` apart from the
  overview, when the view opens, its folder changes and on Refresh, never on the stamp poll. It
  runs Plan 3's `plugin list --json` through the same job runner, timeout and flag as the Plugins
  view (no scheduler slot), with the folder's canonical path as `cwd` (for "Everywhere" the
  scratch folder, so only user and managed rows load), and keeps the rows that read
  `enabled: true` and whose canonical `installPath` lies inside `<config>/plugins/`; the others
  are counted in a status line, at most 100 plugins are read. `peroun_config::plugins` scans each
  folder by the documented layout (the manifest's `agents`, `commands` and `skills` paths in place
  of the default folders, its `hooks` beside `hooks/hooks.json`) with Plan 8's scanner rules.
  Items are named as the agent offers them (`<plugin>:<name>`), sit after the levels' rows and
  never shadow them; hook commands are masked word by word. Their ids, `plg-<n>`, live in
  `ConfigState.plugin_files`, apart from `ConfigIds`, so every write path answers them as unknown;
  `config_open` opens one read-only with "Part of plugin `<id>`". `installPath` never reaches the
  web view.
- **Skill files, imports and keyboard settings.** The scan lists a skill folder's other files
  (`skillFile`, at most 200, 4 folders deep), saved through the write rule with a backup and no
  native dialog; `peroun_config::imports::follow` follows an instruction file's `@path` imports as
  the agent does (4 hops, 100 per file, each file once, Markdown only, 16 MiB of reads per
  overview). An import outside every config root gets an `imp-<n>` id no path resolves; outside
  the known folder too, it is decided lexically before any file-system call and is never read or
  checked for existence. `keybindings.json` is a user-level `keybindings` item, parsed before a
  save; it applies at once, so no notice names it.
- **The rulings.** `config/rulings.rs` keeps, for the app run, the read-only lines the overview
  gave: the user level when the agent reads its user settings from another folder
  (`TEXT_OTHER_CONFIG_DIR`, for every file of the config folder), and a folder's project level
  when its settings file is the user's own (`TEXT_SAME_FILE`, for that folder's own project files
  and its `.claude` folder wherever it leads, not for projects below it; `Local` stays writable).
  `config_overview` records them through `OverviewDeps.rulings`; every overview replaces the
  user entries and its folder's own, and one whose provenance fails clears the user entry. A write
  before any overview asks the provenance once (`ensure_with`); a failed call leaves the level
  writable. Every write path calls `refusal` first, at the routed file's level and at the level a
  held preview aimed at: previews (forms, hook switches, key moves) answer the line as a problem;
  saves, new files, deletes, restores of a live or a deleted file and the off-record switch as an
  error; the editor opens a ruled file read-only and refuses its save. A ruling can be one
  overview old.
- **The key move.** `config/move_key.rs` answers a preview that removes an `ANTHROPIC_API_KEY` or
  `ANTHROPIC_AUTH_TOKEN` entry, with a new profile (`key-<12 hex digits>`, API key, or Gateway
  when the file's base URL passes the profile rule). `save_with` runs the hash check and Plan 8's
  checks first, then reads the value from the checked bytes, saves it through `KeyStore` (the
  keychain) and reads it back, and only then backs up and writes the file; afterwards it removes
  the entry from every backup of the file that holds the same value, and the answer says how many
  it could not rewrite. A keychain failure removes the profile again; a failure after it keeps the
  key in both places and says so. The value never crosses the web view, a log or the sidecar's
  pipe.
- **The watch.** `config/watch.rs` polls on a thread of its own every 5 s while an open
  default-agent session exists, and forgets its baselines when none is. `peroun_config::stamps`
  filters the scan's own walk (`walk_paths`): the managed and user levels once per poll, then the
  folders of the open sessions (at most 64, the oldest session's first), stopping at 5,000 files,
  memory left out; no file is opened. The first poll after a folder joins sets its baselines. A
  stamp that differs and then holds for two polls is a change; a settings file is read and
  compared by `applies::changed` with every `SERVER_KEYS` key removed first, so Plan 3's plugin
  and marketplace commands are never announced. Categories that apply now are dropped; each
  session the rest reach gets one line per poll (`TEXT_NOTICE_OUTSIDE`, or
  `TEXT_NOTICE_OUTSIDE_NEW` when only new sessions need it). Every config write calls
  `watch.wrote(path)` after it lands, so Peroun's own writes keep Plan 8's notice only.
- **Deleted files.** `config/deleted.rs` lists, from the backups folder, files whose `path` record
  no longer exists and that still route to a writable root (at most 1,000, newest first), and
  restores one as a reviewed new file through the write rule, whenever the app was started.
- **Other agents.** `peroun_config::others::AGENT_FILES` lists, per Plan 6 agent, the files its
  makers document at the system, user and project levels; `config_other_agents` answers them with
  ids of their own (`oth-<n>`) that no write path and no `config_open` knows, and
  `config_other_text` reads one (1 MiB at most) only while its canonical path stays inside its
  base with no sign-in name, masked by `masked_lines` for JSON, JSON with comments, TOML and
  Markdown. `SECRET_ONLY_FILES` are never listed or entered.
- **Lazy chunks.** `ConfigView` 14 KiB, `ConfigForms` 10 KiB, `HookEditor` 6 KiB, `ConfigDiff`
  4 KiB, `OtherAgentsTab` 4 KiB, and `ConfigDiffSlot`, `configApi`, `configShared` and `text`
  2 KiB each. The first chunk holds their slots; to make room, the chat's `PermissionCard` and
  `MessageActions` left it.

## Release 1.0

What Plan 9 added for 1.0.0. The design and its decisions are in the
[release 1.0 spec](specs/2027-01-04-release-1-0.md); the probe's facts are in
[spike S12](spikes/s12-release-1-0-probe.md).

- **Pending options.** Until the agent answers (its `supportedModels` resolving or an init frame
  arriving, or at once when `supportedModels` is not offered or rejects), the sidecar's
  `setMode`, `setModel` and `setEffort` check their value as before, keep it as the pending pick
  of its kind (the last one wins), answer `{ queued: true }` and emit `optionsQueued` with every
  pending value. When the agent answers they are sent in the order model, effort, mode, each
  counting as failed after `PENDING_APPLY_MAX_MS` (30 s) with a notice; a later call goes straight
  through (`{ queued: false }`). `prompt()` holds a message sent while options are pending and
  pushes it into the agent's input only once they have answered or failed. When the mode fails,
  the held messages are not sent: `promptsReturned` gives their texts back to the message box,
  then `modeChanged` names the agent's real mode (from the init frame, the start or the settings
  files) or an empty `optionsQueued` clears the pick; the host marks the session ready. A pending
  mode keeps the settings' mode off the pill, and the late settings answer is applied up to
  `SETTINGS_LATE_MS` (120 s) after the ask. The UI shows the pills at once: "Default" for the
  mode, and the agent's last model list for the agent and profile, kept in the webview's storage
  by `chat/modelCache.ts` (names and levels only, 16 keys, 64 rows each, 32 KiB in all), until the
  agent's own list arrives.
- **The page policy.** `tauri.conf.json` sets `dangerousDisableAssetCspModification:
  ["style-src"]`, so the framework adds its nonces to `script-src` only and the page's
  `style-src 'self' 'unsafe-inline'` holds as written: style elements that libraries make at run
  time (the editor and its find panel, the tasks panel, the DOCX view, the terminal) apply, while
  `script-src` keeps `'self'` and the framework's hashes. HTML previews and notebook outputs keep
  their frame policy and empty sandbox. `tests/page_policy.rs` reads the policy the framework
  serves from a context built in production form, in a gate run of its own
  (`--features tauri/custom-protocol --test page_policy`, with `TAURI_CONFIG` naming only
  `app/ui/index.html`): a control config must show a nonce and the app's must not, and the app's
  header goes to `target/served-policy.txt`, which the release round's headless server sends.
- **The outside log.** `outside.rs` takes file arguments from the first launch (`args_os` in
  `setup`), from a second launch (the single-instance callback's arguments, program first, with
  its folder) and, on macOS, the system's open-file event (`RunEvent::Opened`, `file:` URLs only).
  `paths_from_args` keeps arguments that do not start with `-` and resolve, against the launch's
  folder, to existing regular files within 4,096 bytes, and counts the folders it skips.
  `OutsideLog`, managed before `setup`, holds at most 64 paths recorded or taken and not yet
  claimed, and each `take` drops what the one before gave and was never claimed. Once the window
  exists the core emits `outside-files`, and a second launch or an open event that kept a path
  brings the window forward (shown, unminimized, focused); the lazy `outside` chunk
  calls `outside_files_take` at start and on each event, opens at most 20 a batch in the focused
  pane through `viewer_open_outside`, which claims each path once and grants it as its own root
  (`ViewerState::admit_dropped`), and shows one notice for the rest and for skipped folders.
- **Open with.** `open_with_pick(id)` takes a viewer id, never a path or an application: a
  folder, a file marked executable, an alias, and on Windows a file whose extension is in
  `PATHEXT` or `WINDOWS_PROGRAM_EXTENSIONS`, are refused. On macOS the core shows the system's
  file picker in `/Applications` for applications, off the main thread with the main window as its
  parent, then runs `/usr/bin/open -a <app> <file>` as an argument list; on Windows
  `peroun-winproc` shows the shell's "Open with" dialog with the main window as its parent, on a
  thread of its own in a single-threaded apartment; on Linux it answers `unsupported` and the
  item is hidden. The link menu, the tree and the viewer header open a fresh viewer id for each
  pick, which `ui/openWith.ts` closes after it.
- **Tree attaches.** A tree drag is pointer-driven (the window's native drop handler takes the
  webview's own drag events) and lives in the lazy `treeDrag` chunk, loaded at the press.
  Dropped on a message box, it calls `attachment_add_tree_paths(key, paths)`, which admits only
  paths whose canonical form lies inside a known folder (`check_known`, then `resolve_inside`, so
  a link that leads out is refused), at most `TREE_ATTACH_MAX` (20) a call, and hands them to the
  attachment store under its usual rules; with Shift held the drop inserts a mention at the caret
  instead. Dropped on a pane, a file opens there through the open-file context.
- **Panes.** Each pane carries a weight saved with the layout; the grid's columns are
  `minmax(0, <w>fr)` per pane with a 4 px divider column between, each pane placed in its own
  column, so the row never overflows. The dividers are the lazy `PaneDividers` chunk, shown with
  two panes or more; a pane keeps at least 280 px, or the row's width over the pane count when
  that is less.
- **Notifications.** `notifyAttention` sends while Peroun's window is not focused; while it is
  focused, only with "Also notify while Peroun is in front" on and the session out of view, and
  then it asks for an in-window notice through `workspace/toast/signal.ts` in the first chunk. The
  workspace keeps the last 3 asks with rising sequence numbers and renders the lazy `NoticeSlot`,
  which shows each once for 8 s. The window calls (focus, badge, theme) go through
  `ui/windowCalls.ts` and `invoke`, which took the framework's window module out of the first
  chunk.
- **Lazy chunks.** `PaneDividers` 2 KiB, `treeDrag` 3 KiB, `NoticeSlot` 2 KiB, `openWith` 2 KiB
  (with the tree's `ContextMenu`), `outside` 1 KiB; `webview` grew to 4 KiB with the window
  module, `notify` to 2 KiB, `SettingsView` to 5 KiB. The first chunk's cap for the plan was
  173,610 B, with no net growth.

## Release 1.1

What Plan 10 added for 1.1.0. The design and its decisions are in the
[release 1.1 spec](specs/2027-01-05-release-1-1.md); the probes' facts are in
[spike S13](spikes/s13-release-1-1-probe.md) and [spike S14](spikes/s14-plan-limits-probe.md).

- **The step runner.** Every git step that changes a repository goes through `peroun-git`'s
  `run_step` (`step.rs`): an argument list, never a shell, in the repository's top folder, with
  the runner's switches (`GIT_TERMINAL_PROMPT=0`, no askpass, no pager, `LC_ALL=C`, the
  redirecting variables removed, `GIT_EDITOR=true`), in its own process group (`process-wrap`'s
  session wrapper on Unix) or job object (Windows), so a stop or a time limit ends git with every
  hook and helper it started. Stage, unstage and discard get `STEP_TIME` (120 s); commit, switch,
  push, pull and fetch `LONG_STEP_TIME` (600 s); the last `STEP_OUTPUT_MAX` (131,072 B) of both
  streams is kept and masked. `editor/scm.rs` holds one step per repository (a second answers
  "Git is busy"), registers it by id so `git_step_cancel` can stop it, notes the step's runnable
  hooks first (`hooks_present`) so a failure names the hook git did not, and maps sign-in lines to
  "sign in from a terminal". Push, pull and fetch run with standard input closed and
  `SSH_ASKPASS_REQUIRE=never`; no step adds a force flag, `--no-verify` or a `core.hooksPath`;
  every read runs with `GIT_NO_LAZY_FETCH=1`. A hunk step runs the side's diff again, takes the
  hunk whose id ([Hunk id](../CONTEXT.md)) the view showed and feeds exactly its bytes to `git
  apply`. After each step the page calls `repoChanged`, and the tree and the Changes view
  refresh.
- **The Trash.** `peroun_edit::files::Trash` has one production form, `SystemTrash`, over the
  `trash` crate: on macOS through `NsFileManager` (no automation prompt, no "Put Back"), on
  Windows through the Recycle Bin on a thread of its own in a single-threaded apartment (an item
  it cannot keep stays where it is), on Linux the freedesktop Trash with its `.trashinfo`. A link
  goes as a link. A discard sends the current file, or for a hunk a copy, to the Trash before git
  changes anything, and a tree delete moves the item there; without a Trash both are refused.
  Renames and moves never replace: `renameat2(RENAME_NOREPLACE)` on Linux, `RENAME_EXCL` on
  macOS, and on Windows a hard link then a removal for a file ([ADR 0020](adr/0020-file-operations-and-the-trash.md)).
  `editor/files.rs` checks every path inside a known folder, refuses `.git` components and the
  agent's configuration paths, and never moves or deletes a known or session folder, or deletes
  a nested repository.
- **The consent module.** `editor/consent.rs`'s `EditConsent` is the one native question before a
  delete, a discard and a sign-in terminal (and the sign-out asks the same way): the system's own
  dialog, "Cancel" first, its text built in the core (at most `MAX_SHOWN_NAMES`, 10, names, then
  "and N more"), and a text too long to show whole is refused. Production passes `NativeConsent`;
  tests pass `FakeConsent`, which records each question. The webview cannot answer it.
- **Sign-in.** `agents/signin.rs` asks an other agent's `auth/status` and runs its own method or
  `logout` on a short-lived sidecar process; a terminal method runs only the consented program
  with the method the core recorded from the session's latest `authRequired`, after the question
  shows its command word for word. For the default agent `agents/account.rs` runs its own `auth`
  commands hidden under the connection's folder, keeps the output in memory only (64 KiB,
  never logged), recognises only the prompts P10-S1 recorded and otherwise falls back to a
  terminal tab; an account connection's folder is `<app data>/accounts/<id>/` (0700), passed as
  the agent's configuration folder to every run of it. 1.1.1 replaced the known versions and the
  recognised prompts ([Release 1.1.1](#release-111)).
- **The latest-release job.** `.github/workflows/latest.yml` runs on a push to `main` or
  `release/**` and on dispatch; the release job dispatches it after publishing, since a release
  made with the workflow's own token starts no other workflow. Its one job, with `contents: write`
  only, builds `xtask` with no token, reads the releases and the current latest, and runs `cargo
  xtask mark-latest`, which prints the newest published `vX.Y.Z` pre-release whose tag is an
  ancestor of `origin/main` and newer than the latest, or nothing (with a warning for a squashed
  or rebased release); only then, and only with a tag, one `gh release edit --prerelease=false
  --latest` carries the token ([publishing.md](publishing.md#the-latest-release)).
- **Terminal agent notifications.** `PtyHub::open` sets `PEROUN_TERMINAL_TAB` to each pty's id,
  and the sidecar sets `PEROUN_SESSION=1` for the agents it starts itself, which the helper skips.
  With the switch on, `config/notify_hooks.rs` adds three entries to the agent's user hooks
  (`UserPromptSubmit` runs `peroun-notify working`, `Notification` runs `peroun-notify waiting`,
  `Stop` runs `peroun-notify finished`) through Plan 8's reviewed save and code confirmation, and
  removes only those entries again. The helper sends
  one line of at most `NOTIFY_MSG_MAX` (256 B) to `notify_channel.rs`: a Unix socket in Peroun's
  data folder (a short one under the temporary folder when that path is too long), or on Windows
  a named pipe from `peroun-winproc` that refuses remote clients and admits only the user. The
  channel reads each line within 1 s, takes at most 20 a second, and emits `terminalAttention`
  for a known tab (any terminal with "Also from other terminals"); the lazy `terminalNotify` chunk
  marks the tab, counts it in the status bar and asks for a notice. The helper never prints and
  always exits 0.
- **Plan limits.** The sidecar's `claude/planLimits.ts` decodes the agent's own
  `rate_limit_event` (its `unifiedWindows`, shares of 1, and the top level's claimed window) and
  an `api_retry` waiting on a usage limit, and asks `accountInfo()` once to tell a plan from
  usage-based access; it makes no request and sends `planLimits` and `access` events. The
  workspace keeps them in the `planSeen` store; the lazy `PlanLimits` slot in the message box's
  row shows the limit with the least left and opens the list, and Settings → Connections shows
  each connection's last values, kept in the page's storage (`lastKnown.ts`, at most 16 limits
  each).
- **Parked terminals.** `terminalAttach.ts` keeps one live terminal per pty id; a tab that
  unmounts parks its element in an off-screen, inert holder, and the next pane takes it back with
  its screen, resizing only when the size differs; after `TERMINAL_PARK_MS` (10 s) unclaimed it is
  disposed. A drop or a tree drag on a shown terminal pastes the paths quoted for its shell, from
  the `quoting` word `pty_list` reports, and opens nothing.
- **Lazy chunks.** New: `SourceControl` 8 KiB, `FileActions` 4, `ContextMenu` 2, `markdownGfm`
  8 (the Markdown syntax, after the first paint), `targetLink` 3, `mcpRecheck` 2, `turnFold` 2,
  `otherFolders` 3, `terminalNotify` 2, `AccountSignIn` 4, `PlanLimits` 3, and the shared
  `agentsApi`, `accountApi`, `repoSignal` and `terminalTargets` 1 each; raised: `AgentSettings` 6,
  `ExplorerPanel` 8, `ProfileForm` 4, `SignInCard` 3, `dirty` 2, `terminalAttach` 3. The first
  chunk's cap stayed 173,610 B.

## Release 1.1.1

What Plan 11 added for 1.1.1. The design and its decisions are in the
[release 1.1.1 spec](specs/2027-01-12-release-1-1-1.md); the probe's facts are in
[spike S15](spikes/s15-release-1-1-1-probe.md).

- **The sign-in route comes from the agent's help.** Before the first sign-in or status of a
  launch, `agents/account.rs` runs `<agent> auth --help` and `<agent> auth login --help`
  (`ACCOUNT_HELP_MS`, 21 s each, input closed, output capped at 64 KiB) and keeps, per program
  path and modification time, whether `login`, `status` and `logout` are listed and which choice
  options the login lists; a time-out is not kept and is asked again. With `login` and `status`
  the sign-in runs hidden with the listed choices (none or one: the plain login, no choice step);
  without them it runs in a terminal tab with the [sign-in guide](../CONTEXT.md). No version is
  listed anywhere.
- **The status by its fields.** `<agent> auth status` is read as JSON by `loggedIn`, with
  `authMethod` and `subscriptionType` for the kind; no answer, no JSON object or no `loggedIn` is
  unknown. An account connection whose folder is missing or empty reads signed out without a
  run, since the first status writes into the folder.
- **The hidden run and its status poll.** The login runs in pipes in its own process group, is
  never stopped for silence, and treats the agent's "Paste code here if prompted >" as a wait;
  any other settled question still goes to the terminal. While it waits the core asks the status
  `ACCOUNT_STATUS_POLL_MS` (5 s) after each answer, never two at once: the first signed-in answer
  ends it as `done`, the run gets `ACCOUNT_DONE_DRAIN_MS` (2 s) to exit before its group is
  stopped, and a line beginning `Couldn't log in:` or an exit other than 0 is `failed`. A whole
  sign-in is capped at 10 minutes, and a cancel ends it within 1 s, also while a status hangs.
- **One sign-in per connection.** A second `account_sign_in` answers the waiting run's id, and a
  second `account_sign_in_terminal` the live tab's answer, so the page shows the one in progress;
  the tab route cancels a waiting hidden run first. The status ends the tab route too: on the
  first signed-in answer while the tab still sits at the paste prompt, the core writes Ctrl+C
  into it once. This is the fix for the sign-in that stayed at its prompt after the browser said
  it was done (two logins waiting at once, spike S15 E3). "Open the page again" ends the login and
  starts it again, so the agent opens a new page; Peroun never opens an address itself.
- **The code path.** `account_sign_in_code` (the hidden run) and `account_sign_in_tab_code` (a
  sign-in tab) take a pasted code in one call, check its shape (8 to 512 printable ASCII, exactly
  one inner `#`) and write it with a line end once per appearance of the paste prompt; a tab takes
  one only when the core opened it with `login: true` through `PtyHub::open_command_tapped`, whose
  tap hands the tab's output to the core's bounded tail. From a write until the next prompt no
  output line is kept or read for an address. `account_sign_in_tab_state` answers the printed
  address, a refused code or the end, kept `ACCOUNT_TAB_KEEP_MS` (60 s) after the end.
- **An MCP server's sign-in.** `ExtensionsCore::login_spec` opens a tab in the row's first
  session folder: `<agent> mcp login <name>` (`via: "login"`) where the help lists it and the
  name is no plugin's, else the agent itself with a `/mcp` hint (`via: "agent"`). On the tab's
  clean end the page's `reconnectEverywhere` reconnects the server in every open session that
  lists it. `workspace/mcpRecheck.ts` also reconnects needs-sign-in problems on "Check now", on
  the window's focus (at most every 30 s) and periodically (at most every 120 s, five unchanged
  tries), with one timestamp per server and session and at most 8 sessions at once
  (`AUTO_AUTH_RECONNECT`, on since spike S15 E8 saw no page opened by a reconnect).
- **Other folders and the first start.** "Hide all" also keeps the group's ids in
  `peroun.hiddenOtherFolders` (at most 5,000), which "Show all" and Settings' "Show" bring back in
  one step. While the agent's projects folder is missing, `state.rs`' `wait_for_dir` sets no
  error and indexes once it appears.
- **The activity bar's checklist.** `workspace/activityPrefs.ts` keeps the unticked view ids in
  `peroun.activityHidden` (at most 6, `settings` never) and follows the `storage` event of that key
  only; the lazy `activityMenu` opens `ContextMenu` with its checkbox kind (`menuitemcheckbox`).
- **Lazy chunks.** New: `SignInGuide` 3 KiB and `activityMenu` 2 KiB; the rest kept. The first
  chunk's cap stayed 173,610 B.

## Principles

- The agent's own program runs every session, so its hooks, permissions and provider settings
  apply unchanged. Peroun never calls a model directly.
- History file formats are internal to each agent and change between versions; parsers ignore
  what they don't know and count, never fail on, malformed lines.
- Decisions behind this layout are in [adr/](adr/).
