---
id: P3-T06
title: "Live MCP status and plugin reload in open sessions"
plan: plan-3-plugins-and-mcp
status: done
depends_on: [P2-T14, P3-T04]
test_commit: da01fe4242b50242523b6a0783145b5fd67aa297
feat_commit: 954304e2caabe45697993dcba266492deae4fbab
---

# P3-T06: Live MCP status and plugin reload in open sessions

Open sessions already know which of their MCP servers are connected. This task lets the manager ask
them, reconnect a server in one session, turn a server off or on in a session's folder, and reload
plugins after a change, through the Agent SDK. The server's configuration, which holds URLs, headers
and environment, never leaves the sidecar.

**Files:** `sidecar/src/{protocol.ts,backend.ts,server.ts,mock-backend.ts,clean.ts}`,
`sidecar/src/claude/{backend.ts,mcp.ts}`, `app/ui/src/agent-types.ts`,
`app/src-tauri/src/agent/{host.rs,mod.rs}`, `app/src-tauri/src/ipc.rs`,
`app/src-tauri/tests/fake-sidecar.mjs`; Tests: `sidecar/tests/mcp-live.test.ts`,
`sidecar/tests/reload-plugins.test.ts`, `app/src-tauri/tests/agent_mcp.rs`. The four new Tauri
commands are registered in `lib.rs` by P3-T08 (lane F owns `lib.rs`).

## Interfaces

```ts
// protocol.ts: Method gains
//   "session/mcpStatus" | "session/mcpReconnect" | "session/mcpToggle" | "session/reloadPlugins"
// params: { sessionKey } · { sessionKey, name } · { sessionKey, name, enabled } ·
//         { sessionKey, force?: boolean }
export const MCP_LIVE_STATUSES =
  ["connected", "failed", "needs-auth", "pending", "disabled", "unknown"] as const;
export type McpLiveStatus = (typeof MCP_LIVE_STATUSES)[number];
export type McpLive = {
  name: string; status: McpLiveStatus; source: string | null; scope: string | null;
  error: string | null; toolCount: number; serverVersion: string | null;
};
export type PluginsReloaded = {
  held: boolean; errorCount: number; mcpAdded: string[]; mcpRemoved: string[];
};

// backend.ts: AgentSession gains optional methods
mcpStatus?(): Promise<McpLive[]>;
mcpReconnect?(name: string): Promise<void>;
mcpToggle?(name: string, enabled: boolean): Promise<void>;
reloadPlugins?(force: boolean): Promise<PluginsReloaded>;

// claude/mcp.ts
export function toLive(row: unknown): McpLive | null;
export function toReloaded(response: unknown): PluginsReloaded;

// clean.ts — same rules as peroun-cli's text::clean_line (ANSI, C0/C1 controls, bidi and
// zero-width characters removed; whitespace runs to one space; trimmed; cut with "…")
export function cleanLine(s: string, maxBytes: number): string;
```

`app/ui/src/agent-types.ts` gains the same `McpLiveStatus`, `McpLive` and `PluginsReloaded` types.

```rust
// app/src-tauri/src/agent/host.rs
pub fn valid_mcp_name(name: &str) -> bool;  // 1..=200 chars; none below U+0020, none of
                                            // U+007F..=U+009F, U+200B..=U+200F, U+202A..=U+202E,
                                            // U+2066..=U+2069, U+FEFF
impl AgentHost {
    pub fn mcp_status(&self, key: &str) -> Result<serde_json::Value, String>;   // the McpLive array,
                                                // every `error` through redact_detail
    pub fn mcp_reconnect(&self, key: &str, name: &str) -> Result<(), String>;
    pub fn mcp_toggle(&self, key: &str, name: &str, enabled: bool) -> Result<(), String>;
    pub fn reload_plugins(&self, key: &str, force: bool) -> Result<serde_json::Value, String>;
}
// app/src-tauri/src/ipc.rs
#[tauri::command] pub async fn agent_mcp_status(app: AppHandle, key: String)
    -> Result<serde_json::Value, String>;
#[tauri::command] pub async fn agent_mcp_reconnect(app: AppHandle, key: String, name: String)
    -> Result<(), String>;
#[tauri::command] pub async fn agent_mcp_toggle(app: AppHandle, key: String, name: String,
    enabled: bool) -> Result<(), String>;
#[tauri::command] pub async fn agent_reload_plugins(app: AppHandle, key: String, force: bool)
    -> Result<serde_json::Value, String>;
```

## Behaviour

- `session/mcpStatus` returns `{ servers: McpLive[] }` as the RPC result: `mcpServerStatus()`
  mapped through `toLive`, rows that map to `null` dropped, at most 200 rows.
- `toLive`: `null` unless the row is an object with a string `name`. `name` is
  `cleanLine(_, 200)`; `status` is kept when it is one of `MCP_LIVE_STATUSES`, else `unknown`;
  `source` and `scope` are `cleanLine(_, 64)` when strings, else `null`; `error` is
  `cleanLine(_, 65536)` when a non-empty string, else `null` (the host redacts it whole and then
  bounds it to 500); `toolCount` is the length of `tools`
  when it is an array, else 0; `serverVersion` is `cleanLine(serverInfo.version, 64)` when a
  string, else `null`. `config`, the tools' contents and `_meta` are never read into the result.
- `session/mcpReconnect` and `session/mcpToggle` validate `name` (a string of 1 to 200 characters
  with no control character; else invalid params) and call `reconnectMcpServer` and
  `toggleMcpServer`. Turning a server off or on is not limited to the session: the agent records it
  for the session's folder, so it holds for every later session and terminal in that folder until it
  is turned back (spike S4, check C13). The UI calls it "Turn off in this folder" and "Turn on in
  this folder" (P3-T11). A throw becomes the error "Could not reconnect the server" or "Could not
  change the server".
- `session/reloadPlugins` calls `reloadPlugins({ holdOnCacheImpact: true, refuseIfBusy: true })`,
  or `reloadPlugins({ refuseIfBusy: true })` when `force` is true, and returns `toReloaded` of the
  answer: `held` is true only for `held === true`; `errorCount` is a non-negative integer or 0;
  `mcpAdded` and `mcpRemoved` come from `cache_impact.mcp_servers_added` and `_removed`, each name
  `cleanLine(_, 200)`, at most 100 each, else empty. A throw whose message contains `busy` (any
  case) becomes "The session is busy; try again when it is idle."; any other throw "Could not
  reload plugins".
- A session whose SDK query lacks the method answers method-not-found with "this agent cannot
  report MCP status", "this agent cannot reconnect servers", "this agent cannot turn servers off"
  or "this agent cannot reload plugins".
- The mock backend implements all four with canned data so the demo and UI tests can use them.
- Host: each method validates `name` with `valid_mcp_name` (else `Err("not a valid server name")`)
  and forwards over the existing RPC with the existing request timeout; `mcp_status` returns the
  `servers` array, `reload_plugins` the result object.
- **Live errors are redacted in the host, then bounded.** `mcp_status` passes every row's
  non-null `error`, whole, through `peroun_cli::mcp::redact_detail` (P3-T04) and only then bounds
  it with `peroun_cli::text::clean_line(_, 500)` before returning (a cut first could split a
  secret so that redaction no longer recognises it), because the SDK's error text can echo
  addresses and tokens like the agent CLI's details do. The sidecar's `cleanLine` stays as it is.

## Tests

`sidecar/tests/mcp-live.test.ts`:

- `status_rows_mapped`: a fake query returning two rows (connected with 3 tools and
  `serverInfo.version`, failed with an error) → the exact `McpLive` objects.
- `config_never_forwarded`: a row with `config: { headers: { Authorization: "fake-token-1234" },
  env: { K: "fake-token-1234" }, url: "https://h.invalid/?k=fake-token-1234" }` → the JSON of
  the result contains neither `fake-token-1234` nor `config`.
- `unknown_status_is_unknown`: `status: "weird"` → `unknown`; a row without a name is dropped.
- `error_cleaned_and_bounded`: an error with ANSI codes, `\u202e` and 70,000 characters → no
  escape, no bidi character, at most 65,539 bytes.
- `reconnect_and_toggle_call_sdk`: the fake records `reconnectMcpServer("a")` and
  `toggleMcpServer("a", false)`; a name with `\n` is refused before the SDK is called.
- `missing_sdk_method_reports_error`: a query without `mcpServerStatus` → method-not-found with
  "this agent cannot report MCP status"; the same for the other three.

`sidecar/tests/reload-plugins.test.ts`:

- `reload_holds_on_cache_impact`: the fake receives `{ holdOnCacheImpact: true, refuseIfBusy:
  true }`; an answer `{ held: true, error_count: 0, cache_impact: { mcp_servers_added: ["plugin:a:b"],
  mcp_servers_removed: [], lsp_tool_change: null } }` → `{ held: true, errorCount: 0, mcpAdded:
  ["plugin:a:b"], mcpRemoved: [] }`.
- `reload_force_skips_hold`: `force: true` → the fake receives `{ refuseIfBusy: true }` only.
- `reload_busy_reports_busy`: the fake throws `Error("session busy")` → "The session is busy; try
  again when it is idle."; `Error("x")` → "Could not reload plugins".

`app/src-tauri/tests/agent_mcp.rs` (with `fake-sidecar.mjs` taught the four methods):

- `mcp_commands_forward_to_sidecar`: each host method sends its method name and params and
  returns the fake's answer.
- `invalid_server_name_refused`: `""`, a 201-character name and `"a\u{202e}b"` → `Err("not a valid
  server name")`, and the fake receives nothing.
- `error_redacted`: the fake answers a row whose `error` is
  `"Failed https://u:p@h.invalid/?k=fake-token-1234 Bearer fake-token-1234"` → the returned
  array holds no `fake-token-1234` and no `u:p@`.
- `error_redacted_before_cut`: an `error` of `"x"` 468 times, a space and
  `postgresql://admin:fake-pass-long-enough@h.invalid/db` (469 characters before the URL; the
  prefix length places the cut inside the password, so a cut-then-redact host keeps
  `admin:fake-pass-lo`) → the returned error holds `postgresql://•••@`, no `fake`, and is at most
  503 bytes.

## Rulings

- No new agent event kinds; results travel as RPC results.
- The sidecar logs no row content.
- `bypassPermissions` rules and every existing method are untouched.

## Steps

- [ ] Tests written blind and failing.
- [ ] Sidecar, mock backend, host methods and IPC commands.
- [ ] `cargo xtask check` passes.
