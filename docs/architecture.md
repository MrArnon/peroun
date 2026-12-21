# Architecture

Simargl is a [Tauri 2](https://tauri.app) desktop app: a Rust core and a React + TypeScript user
interface in the system web view, plus a Node.js sidecar that runs agent SDKs.

```text
┌──────────── Tauri 2 window (React + TS + Vite), macOS / Windows / Linux ──────────────┐
│ Sessions │ Tabs: chat · editor · viewer · terminal │ Plugins & MCP │ Profiles          │
└────┬───────────────────────┬──────────────────────────────┬───────────────────────────┘
┌────▼──────────────┐ ┌──────▼────────────────────────┐ ┌────▼─────────────────────────┐
│ Rust core         │ │ Agent sidecar (Node/TS)       │ │ Rust services                │
│ simargl-paths     │ │ AgentBackend interface        │ │ simargl-pty (ConPTY on Win)  │
│ simargl-index     │ │  ├ claude-sdk (Plan 2)        │ │ simargl-cli: `claude plugin` │
│ (SQLite FTS5)     │ │  └ acp: other agents (Plan 6) │ │   and `claude mcp` (Plan 3)  │
│                   │ │                               │ │ LSP proxy, DuckDB, calamine  │
└───────────────────┘ └───────────────────────────────┘ └──────────────────────────────┘
```

## Components

| Component | Responsibility | Plan |
| --- | --- | --- |
| `simargl-paths` | Where the agent keeps its files and where its program is, on each OS | 1 |
| `simargl-index` | Reads session history files incrementally into a SQLite + FTS5 index; transcripts | 1 |
| `simargl-pty` | Pseudo-terminals for running agents and shells (ConPTY on Windows) | 1 |
| `app/src-tauri` | Window, app state, Tauri commands and events | 1 |
| `app/ui` | Sidebar, transcript, terminal, and later chat, viewers and editor | 1+ |
| Agent sidecar | `AgentBackend` implementations: Claude Agent SDK first, ACP agents later | 2, 6 |
| `simargl-cli` | Drives the agent's own CLI for plugins, marketplaces and MCP servers | 3 |
| Viewers | Tables (DuckDB, calamine), PDF, HTML, Office, images, notebooks | 4 |
| Editor | Monaco, file tree, search, git, language servers over LSP | 5 |

## Data flow for the session list

1. `simargl-paths` finds the agent's projects directory.
2. `simargl-index` discovers session and subagent files, reads only bytes appended since the last
   run, parses each line tolerantly, and stores metadata and search text in SQLite.
3. A file watcher re-syncs changed files; the UI reads through its own connection and refreshes on
   an `index-updated` event.

## Threads and connections

| Thread | Owns | Does |
| --- | --- | --- |
| Main (Tauri) | The window and the event loop | Builds `AppState` in `setup`, registers it, and only then creates the window, so the UI's first requests always find it |
| `simargl-index` | The writer connection to `index.db`, through the `Indexer` | Waits for the projects directory if it is missing (checking every 5 s), runs the first full sync, starts the watcher, then re-syncs the paths the watcher reports |
| `simargl-watch` | The file watcher | Debounces changes under the projects directory and calls the index thread's sync |
| Tauri's blocking pool | Nothing; it borrows `AppState` | Runs every command that reads SQLite, files or starts and stops terminals, so the async runtime never blocks |
| `simargl-pty-read`, `simargl-pty-wait` | One terminal each | Forward output and the exit code to the UI |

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
Simargl launched inside an agent session does not think it is nested. Closing a terminal ends its
whole process tree (process group on Unix, `taskkill /T` on Windows); on exit all terminals are
closed in parallel.

## Principles

- The agent's own program runs every session, so its hooks, permissions and provider settings
  apply unchanged. Simargl never calls a model directly.
- History file formats are internal to each agent and change between versions; parsers ignore
  what they don't know and count, never fail on, malformed lines.
- Decisions behind this layout are in [adr/](adr/).
