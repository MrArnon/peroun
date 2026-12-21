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

## Principles

- The agent's own program runs every session, so its hooks, permissions and provider settings
  apply unchanged. Simargl never calls a model directly.
- History file formats are internal to each agent and change between versions; parsers ignore
  what they don't know and count, never fail on, malformed lines.
- Decisions behind this layout are in [adr/](adr/).
