# Plan 2: Chat and agents

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development with the
> blind-test protocol from Plan 1 (CONTRIBUTING.md). Steps use checkbox (`- [ ]`) syntax. Each
> task's status lives in `docs/tasks/<id>-<slug>.md`.

**Goal:** Talk to Claude Code from Peroun: live chat sessions in any repository (new, resumed, or
in a fresh worktree), with permission, question and plan cards, interrupt, mode switching, several
sessions side by side, and per-session connection profiles — while the agent's own hooks,
permissions and settings keep applying.

**Architecture:** A Node.js sidecar (`sidecar/`, TypeScript) runs the Claude Agent SDK and speaks
newline-delimited JSON-RPC 2.0 over stdio to the Rust app. The sidecar exposes one `AgentBackend`
interface shaped after the Agent Client Protocol; the Claude backend is its first implementation.
Rust (`app/src-tauri/src/agent/`) spawns and supervises the sidecar, correlates requests, and
forwards every agent event to the UI unchanged as the Tauri event `agent-event`. The UI renders
chat from those events. New crates: `peroun-git` (worktrees) and `peroun-secrets` (keychain and
the `peroun-key` helper binary).

**Tech stack:** as Plan 1, plus `@anthropic-ai/claude-agent-sdk` 0.3.x (production exception,
P2-T01), `keyring` (MIT/Apache), `tauri-plugin-single-instance` (MIT/Apache).

**Spec:** `docs/specs/2026-12-21-design.md`. **Evidence:** `docs/spikes/s2-sdk-probe.md`.

## Global Constraints

Plan 1's Global Constraints apply unchanged, plus:

- The sidecar runs the user's installed `claude` (`pathToClaudeCodeExecutable` = the path from
  `peroun_paths::find_claude`), with `settingSources: ["user", "project", "local"]`. It never
  sets `permissionMode` unless the user picked one, so the user's default mode applies.
- The only production license exception is `@anthropic-ai/claude-agent-sdk` (ADR 0008).
- Secrets live only in the OS keychain. They never appear in files, argv, logs, events or IPC
  payloads; the agent receives them through an `apiKeyHelper` command that reads the keychain.
- No organisation-specific names, paths or commands in code, tests or default config. Workflow rules
  such as branch naming are user settings.
- Every agent event reaches the UI; unknown SDK messages become `{ kind: "other" }` events, never
  dropped silently.

## Review Focus

1. The sidecar dies mid-turn → every live session gets a `closed` event with a reason; the UI
   offers "Restart session" (resume) (P2-T08).
2. A permission, question or plan request is pending when the user closes the session or
   interrupts → the request is answered with a deny/cancel so the SDK does not hang (P2-T07).
3. A prompt blocked by a hook → shown as a blocked prompt with its reason, never as an empty
   answer (P2-T07, P2-T10).
4. Two sessions in the same repository and a session in a worktree → events never cross sessions;
   each keeps its own cwd (P2-T08, P2-T12).
5. A profile secret missing from the keychain → the session fails to start with a clear message
   naming the profile, never with the secret's value (P2-T13).

---

### P2-T01: Production license exception for the Agent SDK

**Files:** `docs/adr/0008-agent-sdk-production-exception.md`, `xtask/src/licenses.rs`,
`CONTRIBUTING.md`, `deny.toml`; Tests: `xtask/tests/licenses.rs`.

**Interfaces (Produces):**

```rust
pub struct ProductionException { pub package: String, pub major: u64, pub license: String }
pub fn production_exceptions() -> &'static [ProductionException];
pub fn allowlist() -> &'static [&'static str];
pub fn deny_toml_allowlist(deny_toml: &str) -> Result<Vec<String>, String>;
pub fn contributing_allowlist(contributing_md: &str) -> Result<Vec<String>, String>;
```

**Behaviour:** `allowlist()` is the single list in xtask. `deny_toml_allowlist` returns the
`[licenses].allow` entries; `contributing_allowlist` parses the license list sentence in
CONTRIBUTING.md's "Dependencies and licenses" section into SPDX ids. The gate fails when the three
lists differ. A production package matches an exception only by exact name, major version and the
license string found in its `package.json` (`SEE LICENSE IN README.md` for the SDK).

**Tests:** `allowlists_agree_with_repo_files` (reads the real `deny.toml` and CONTRIBUTING.md),
`deny_toml_parse`, `contributing_parse`, `exception_requires_name_major_and_license`,
`exception_list_contains_only_agent_sdk`.

### P2-T02: Login-shell PATH and Node lookup

**Files:** `crates/peroun-paths/src/{lib.rs,shell.rs}`; Tests: `crates/peroun-paths/tests/shell.rs`.

**Interfaces (Produces):**

```rust
pub fn merge_paths(primary: &[PathBuf], extra: &[PathBuf]) -> Vec<PathBuf>;
pub fn parse_shell_path(output: &str, os: Os) -> Vec<PathBuf>;
pub fn login_shell_path(env: &Env, timeout: Duration) -> Option<Vec<PathBuf>>;
pub fn with_login_path(env: Env, timeout: Duration) -> Env;
pub fn find_node(env: &Env) -> Option<PathBuf>;
```

**Behaviour:** On macOS and Linux, `login_shell_path` runs `$SHELL -l -c 'printf "__PEROUN__%s__" "$PATH"'`
(fallback `/bin/zsh` on macOS, `/bin/sh` on Linux) with the timeout, and returns the entries
between the markers; on Windows it returns `None`. `parse_shell_path` finds the marked segment
(ignoring any other output from shell startup files) and splits on `:` (`;` on Windows), dropping
empty entries. `merge_paths` keeps `primary` order, then appends unseen `extra` entries.
`with_login_path` merges the login PATH after the process PATH. `find_node` searches `env.path`
for `node` (`node.exe` on Windows), executable as in `find_claude`.

**Tests:** `parse_marked_segment_ignores_noise`, `parse_windows_separator`, `parse_missing_marker_is_empty`,
`merge_keeps_order_and_dedupes`, `find_node_on_path`, `find_node_windows_exe`,
`login_shell_path_none_on_windows` (`Env` with `os: Windows`), `login_shell_path_times_out`
(`#[cfg(unix)]`, `SHELL` pointing at a script that sleeps 5 s, timeout 200 ms → `None` within 1 s).

### P2-T03: Index schema 2 — agent field and project directory

**Files:** `crates/peroun-index/src/{session.rs,store.rs,indexer.rs}`, `app/src-tauri/src/pty.rs`,
the affected blind tests (updated by a test author, not the implementer).

**Interfaces (Changes):** `SessionMeta.provider` is renamed `agent` (value `"claude-code"`).
`SessionMeta` gains `project_cwd: Option<String>` = the FIRST non-empty `cwd` seen.
`Store::SCHEMA_VERSION = 2`; `PARSER_VERSION = 2`. `resume_spec` uses `project_cwd` when it
exists on disk, else `cwd` when it exists, else home.

**Tests (test author edits, blind):** in `tests/session.rs` rename `provider` → `agent` and add
`project_cwd_is_first_cwd`; in `tests/store.rs` add `project_cwd_roundtrip`; in
`app/src-tauri/tests/resume.rs` add `resume_prefers_project_cwd` and `resume_falls_back_to_cwd`.

### P2-T04: Startup robustness and single instance

**Files:** `app/src-tauri/src/{state.rs,lib.rs}`, `crates/peroun-index/src/store.rs`, `xtask/src/check.rs`.

**Behaviour:** The writer's `open_or_rebuild` (with `quick_check`) runs on the index thread, not in
`setup`; until it finishes, commands answer from an empty in-memory store and `IndexStatus.indexing`
is true. A rebuild happens only for a schema mismatch or a corruption error (`SQLITE_CORRUPT`,
`SQLITE_NOTADB`, failing `quick_check`); other open errors are reported in `last_error` and leave
the files alone. A second app launch focuses the existing window (`tauri-plugin-single-instance`)
and exits. The coverage floor also gates `app/src-tauri`, excluding `src/ipc.rs` and `src/lib.rs`.

**Tests:** (blind) `app/src-tauri/tests/startup.rs`: `commands_answer_before_index_opens`,
`transient_open_error_keeps_files` (a db file locked by another connection for the first open),
`corrupt_db_is_rebuilt`, `schema_mismatch_is_rebuilt`.

### P2-T05: Terminal reliability

**Files:** `app/src-tauri/src/pty.rs`, `app/ui/src/{TerminalTab.tsx,api.ts}`.

**Interfaces (Produces):** Tauri command `pty_list() -> Vec<PtyInfo>` with
`PtyInfo { id: String, session_id: String, exited: Option<i32> }` (camelCase).

**Behaviour:** Each terminal has one writer thread fed by a channel, so writes keep their order.
An exited terminal stays listed with its code until closed. After a UI reload the app reattaches
to terminals listed by `pty_list` (their buffered output is not replayed).

**Tests:** (blind) `app/src-tauri/tests/pty_hub.rs`: `writes_keep_order_under_concurrency`
(100 concurrent writes of numbered lines to the `pty_echo` helper arrive in order),
`list_shows_exited_code`; UI `app/ui/tests/TerminalReattach.test.tsx`: `reattaches_listed_terminals`.

### P2-T06: Sidecar protocol and backend interface

**Files:** `sidecar/{package.json,tsconfig.json}`, `sidecar/src/{protocol.ts,backend.ts,server.ts,main.ts,mock-backend.ts}`;
Tests: `sidecar/tests/{protocol.test.ts,server.test.ts}`.

**Interfaces (Produces):**

```ts
// protocol.ts — JSON-RPC 2.0, one JSON object per line
type Request = { jsonrpc: "2.0"; id: number; method: Method; params: unknown };
type Method = "initialize" | "session/start" | "session/prompt" | "session/interrupt"
  | "session/setMode" | "session/respond" | "session/close";
type StartParams = { sessionKey: string; cwd: string; claudePath: string;
  resumeId?: string; permissionMode?: PermissionMode; settings?: object; env?: Record<string,string> };
type PromptParams = { sessionKey: string; text: string };
type RespondParams = { sessionKey: string; requestId: string; response: AgentResponse };
type AgentResponse =
  | { kind: "permission"; decision: "allowOnce" | "allowAlways" | "deny"; message?: string }
  | { kind: "question"; answers: Record<string, string> }
  | { kind: "plan"; approve: boolean; feedback?: string };
// notification from the sidecar
type EventNotification = { jsonrpc: "2.0"; method: "session/event"; params: { sessionKey: string; event: AgentEvent } };
type AgentEvent =
  | { kind: "ready"; agentSessionId: string; model: string; permissionMode: string; cwd: string;
      mcpServers: { name: string; status: string }[]; slashCommands: string[] }
  | { kind: "userMessage"; text: string }
  | { kind: "textDelta"; messageId: string; text: string }
  | { kind: "assistantMessage"; messageId: string; blocks: Block[] }
  | { kind: "toolResult"; toolUseId: string; text: string; isError: boolean }
  | { kind: "permissionRequest"; requestId: string; toolName: string; input: unknown;
      canAllowAlways: boolean; reason?: string }
  | { kind: "questionRequest"; requestId: string; questions: Question[] }
  | { kind: "planRequest"; requestId: string; plan: string }
  | { kind: "requestCancelled"; requestId: string }
  | { kind: "promptBlocked"; reason: string }
  | { kind: "notice"; text: string }
  | { kind: "modeChanged"; mode: string }
  | { kind: "turnEnd"; isError: boolean; durationMs: number; costUsd?: number; text?: string }
  | { kind: "error"; message: string }
  | { kind: "closed"; reason: string }
  | { kind: "other"; type: string };
type Block = { type: "text"; text: string } | { type: "thinking"; text: string }
  | { type: "toolUse"; id: string; name: string; input: unknown };
type Question = { question: string; header: string; multiSelect: boolean;
  options: { label: string; description: string }[] };
// backend.ts
interface AgentBackend {
  start(p: StartParams, emit: (e: AgentEvent) => void): Promise<AgentSession>;
}
interface AgentSession {
  prompt(text: string): Promise<void>;   // returns once queued
  interrupt(): Promise<void>;
  setMode(mode: PermissionMode): Promise<void>;
  respond(requestId: string, r: AgentResponse): void;
  close(): Promise<void>;
}
export function encode(msg: object): string;                       // JSON + "\n"
export function createLineDecoder(onMessage: (m: unknown) => void, onError: (line: string) => void): (chunk: string) => void;
export function createServer(backend: AgentBackend, write: (line: string) => void): { handle(line: string): Promise<void> };
```

**Behaviour:** The server answers every request with a result or a JSON-RPC error (`-32601`
unknown method, `-32602` bad params, `-32000` backend error with its message); `initialize`
returns `{ protocolVersion: 1, backends: ["claude"] }`. Unknown `sessionKey` → `-32602`.
`session/close` ends the session and the server emits `closed`. Lines that are not JSON are
reported through `onError` and do not stop the decoder; a message split across chunks is joined.
`main.ts` wires stdin/stdout to the server with the Claude backend; stdout carries protocol lines
only (logs go to stderr). `mock-backend.ts` is a scriptable backend for tests.

**Tests:** `encode_appends_newline`, `decoder_joins_split_chunks`, `decoder_reports_bad_line_and_continues`,
`initialize_reports_protocol`, `unknown_method_error`, `bad_params_error`, `start_prompt_events_flow`,
`respond_routes_to_session`, `close_emits_closed`, `unknown_session_key_error`.

### P2-T07: Claude backend

**Files:** `sidecar/src/claude/{backend.ts,map.ts,requests.ts}`; Tests:
`sidecar/tests/claude-map.test.ts`, `sidecar/tests/claude-backend.test.ts`.

**Interfaces (Produces):** `createClaudeBackend(queryFn = query): AgentBackend`;
`mapMessage(m: SDKMessage): AgentEvent[]`.

**Behaviour:**

- `query()` runs in streaming-input mode with `pathToClaudeCodeExecutable: claudePath`,
  `settingSources: ["user","project","local"]`, `cwd`, `includePartialMessages: true`,
  `resume` when given, `permissionMode` only when given, `settings` only when given, and `env` =
  the sidecar's environment without `CLAUDECODE`/`CLAUDE_CODE_*` (keeping `CLAUDE_CONFIG_DIR`),
  merged with `StartParams.env`.
- Mapping: `system/init` → `ready`; `stream_event` text deltas → `textDelta` (messageId = the
  stream's message id); `assistant` → `assistantMessage` (text, thinking, tool_use blocks in
  order); `user` tool_result blocks → one `toolResult` each (text joined, `is_error`); `result`
  with `num_turns: 0` and `result` starting `"UserPromptSubmit operation blocked by hook:"` →
  `promptBlocked` (reason = the rest, trimmed) and then `turnEnd`; other `result` → `turnEnd`;
  `system/informational` and hook messages with text → `notice`; permission-mode changes →
  `modeChanged`; anything else → `other` with its `type`/`subtype`.
- `canUseTool`: `AskUserQuestion` → `questionRequest`, answered as `{ behavior: "allow",
  updatedInput: { ...input, answers } }`; `ExitPlanMode` → `planRequest` (plan = `input.plan`),
  approve → allow, reject → deny with the feedback as message; any other tool →
  `permissionRequest` (`canAllowAlways` = suggestions present), `allowAlways` → allow with
  `updatedPermissions: suggestions`, `deny` → deny with message (default "Denied by the user").
  Request ids are unique per session. If the SDK aborts the request (`signal`), or the session is
  interrupted or closed while a request is pending, the request resolves as deny/cancel and the
  backend emits `requestCancelled`.
- `prompt` pushes a user message stamped `origin: { kind: "human" }`; `interrupt` calls
  `query.interrupt()`; `setMode` calls `query.setPermissionMode()` then emits `modeChanged`;
  `close` calls `query.close()` and emits `closed` with reason `"closed by user"`. An exception
  from the SDK iterator emits `error` then `closed` with the error message.

**Tests (fake `queryFn` yielding scripted SDK messages and recording options):**
`options_use_installed_claude_and_all_setting_sources`, `permission_mode_only_when_given`,
`env_strips_nested_session_vars`, `init_maps_to_ready`, `text_deltas_and_assistant_blocks`,
`tool_results_map_per_block`, `blocked_prompt_maps_to_prompt_blocked`, `unknown_message_maps_to_other`,
`permission_allow_once_and_always_and_deny`, `question_answers_are_passed_back`,
`plan_approve_and_reject_with_feedback`, `pending_request_cancelled_on_interrupt`,
`pending_request_cancelled_on_abort_signal`, `sdk_error_emits_error_then_closed`.

### P2-T08: Sidecar host in the app

**Files:** `app/src-tauri/src/agent/{mod.rs,host.rs,rpc.rs,commands.rs}`, `app/src-tauri/src/ipc.rs`,
`app/ui/src/api.ts`; Tests: `app/src-tauri/tests/agent_host.rs`, fixture `app/src-tauri/tests/fake-sidecar.mjs`.

**Interfaces (Produces):**

```rust
pub struct SidecarSpec { pub node: PathBuf, pub script: PathBuf, pub env: Vec<(String, String)> }
pub struct StartRequest { pub cwd: String, pub resume_id: Option<String>,
    pub permission_mode: Option<String>, pub profile_id: Option<String> }
pub struct LiveSession { pub key: String, pub cwd: String, pub resume_id: Option<String>,
    pub agent_session_id: Option<String>, pub profile_id: Option<String>, pub state: String }
pub struct AgentHost;
impl AgentHost {
    pub fn new(spec: SidecarSpec, emit: impl Fn(&str, serde_json::Value) + Send + Sync + 'static) -> AgentHost;
    pub fn start(&self, req: StartRequest, claude: &Path, settings: Option<serde_json::Value>) -> Result<String, String>;
    pub fn prompt(&self, key: &str, text: &str) -> Result<(), String>;
    pub fn interrupt(&self, key: &str) -> Result<(), String>;
    pub fn set_mode(&self, key: &str, mode: &str) -> Result<(), String>;
    pub fn respond(&self, key: &str, request_id: &str, response: serde_json::Value) -> Result<(), String>;
    pub fn close(&self, key: &str) -> Result<(), String>;
    pub fn list(&self) -> Vec<LiveSession>;
}
```

Tauri commands `agent_start`, `agent_prompt`, `agent_interrupt`, `agent_set_mode`, `agent_respond`,
`agent_close`, `agent_list`; event `agent-event` with payload `{ sessionKey, event }` (event as
received). UI `api.ts` gains the matching named functions and `onAgentEvent(cb) => unlisten`.

**Behaviour:** The host starts the sidecar lazily on the first `start`, using `find_node` on the
login-merged `Env` and the script `sidecar/dist/main.js` (dev) or the bundled path (Plan 7). Session
keys are `s-<n>`. Each request waits at most 30 s for its response. The host tracks
`agent_session_id` from `ready` and `state` (`starting`, `ready`, `running` between `prompt` and
`turnEnd`, `waiting` while a request is pending, `closed`). If the sidecar exits, every live
session gets an `agent-event` `closed` with reason `"agent process exited"` and the next `start`
spawns a new sidecar. Node missing → `start` fails with "Node.js not found" and where it looked.

**Tests (with `fake-sidecar.mjs`, a script that speaks the protocol and can be told to crash):**
`start_returns_key_and_forwards_events`, `prompt_sets_running_until_turn_end`,
`respond_is_forwarded`, `request_timeout_errors`, `sidecar_crash_closes_sessions_and_restarts`,
`events_never_cross_sessions`, `node_missing_error_names_locations`.

### P2-T09: Chat view

**Files:** `app/ui/src/chat/{ChatView.tsx,MessageList.tsx,ToolCard.tsx,DiffView.tsx,Composer.tsx,reducer.ts}`;
Tests: `app/ui/tests/chat/{reducer.test.ts,ChatView.test.tsx}`.

**Interfaces (Produces):** `reduce(state: ChatState, event: AgentEvent): ChatState` (pure);
`<ChatView sessionKey title />`.

**Behaviour:** The reducer builds the transcript from events: `textDelta` appends to a streaming
message until `assistantMessage` with the same id replaces it; `toolUse` blocks become tool cards
that `toolResult` completes by id; requests become pending cards until answered or
`requestCancelled`; `promptBlocked` becomes a blocked-prompt item; `turnEnd` stops the running
state. Markdown rendering reuses the transcript's inert renderer. `Edit`, `MultiEdit` and `Write`
tool cards show a line diff (old_string/new_string; Write as all-added). The composer sends on
Enter, inserts a newline on Shift+Enter, is disabled while `closed`, suggests slash commands from
`ready.slashCommands` after `/`. An Interrupt button shows while running. The header shows the
permission mode (select: default, acceptEdits, plan; others shown read-only), the profile name and
the cwd.

**Tests:** reducer — `streaming_then_final_message`, `tool_result_completes_card_by_id`,
`parallel_tool_calls_complete_independently`, `blocked_prompt_item`, `request_lifecycle`,
`turn_end_clears_running`; view — `enter_sends_shift_enter_newline`, `interrupt_visible_while_running`,
`slash_suggestions`, `edit_tool_shows_diff`, `mode_select_calls_set_mode`, `composer_disabled_when_closed`.

### P2-T10: Interaction cards

**Files:** `app/ui/src/chat/{PermissionCard.tsx,QuestionCard.tsx,PlanCard.tsx,BlockedPrompt.tsx}`;
Tests: `app/ui/tests/chat/cards.test.tsx`.

**Behaviour:** Permission card: tool name, a readable summary of the input (Bash command, file path,
or JSON), buttons "Allow once", "Always allow" (only when `canAllowAlways`), "Deny" with an optional
message box; Enter = Allow once, Escape = focus Deny. Question card: one group per question
(header, question, options as radio or checkboxes for `multiSelect`, plus "Other" with a text box);
"Submit" sends `{ question: label or other text (multi: labels joined with ", ") }`. Plan card: the
plan as inert Markdown, "Approve" and "Keep planning" with a feedback box. Answered cards collapse
to one line with the choice; cancelled cards say "Cancelled". Blocked prompt: the prompt text, the
hook's reason, and "Edit and resend".

**Tests:** `permission_buttons_send_responses`, `always_allow_hidden_without_suggestions`,
`question_single_multi_and_other`, `plan_approve_and_reject_with_feedback`, `answered_card_collapses`,
`cancelled_card_shows_cancelled`, `blocked_prompt_edit_and_resend`.

### P2-T11: Sessions in the workspace

**Files:**
`app/ui/src/{App.tsx,workspace/{Workspace.tsx,NewSessionDialog.tsx,LiveSessions.tsx,store.ts}}`,
`app/src-tauri/src/commands.rs` (`known_repos`); Tests: `app/ui/tests/workspace/*.test.tsx`.

**Behaviour:** The sidebar gains a "Live" section above the history: one row per live session with
a status dot (starting, ready, running, waiting = needs you, closed) and its title. "New session"
opens a dialog: repository (from `known_repos`: distinct `project_cwd`s of indexed sessions,
newest first, plus "Choose folder…"), permission mode (default = "Use my settings"), profile,
worktree toggle (P2-T12). Transcript view gains "Continue in chat" (resume). Each live session is a
tab; the workspace shows 1–4 panes side by side ("Split" adds a pane, each pane shows one tab).
Closing a tab with a live session asks to close the session. Errors from any command show in an
inline alert in the pane that caused them (no silently swallowed errors). Tabs and panes survive a UI reload
(restored from `agent_list` and `pty_list`).

**Tests:** `live_section_lists_sessions_with_status`, `new_session_dialog_starts_session`,
`continue_in_chat_resumes`, `split_up_to_four_panes`, `close_tab_confirms_live_session`,
`restore_after_reload`, `command_error_shows_alert`.

### P2-T12: Worktrees

**Files:** `crates/peroun-git/src/{lib.rs,rules.rs,worktree.rs}`, `app/src-tauri/src/settings.rs`;
Tests: `crates/peroun-git/tests/{rules.rs,worktree.rs}`.

**Interfaces (Produces):**

```rust
pub struct WorktreeRule { pub path_prefix: PathBuf, pub branch_template: String,
    pub base_command: Option<Vec<String>>, pub fetch_command: Option<Vec<String>>, pub requires_ticket: bool }
pub struct WorktreeRequest { pub repo: PathBuf, pub slug: String, pub ticket: Option<String> }
pub struct Worktree { pub path: PathBuf, pub branch: String, pub base: String }
pub fn default_rule() -> WorktreeRule;               // branch "peroun/{slug}", base = HEAD
pub fn rule_for(repo: &Path, rules: &[WorktreeRule]) -> WorktreeRule; // longest matching prefix
pub fn slugify(text: &str) -> String;                // lowercase ascii, '-', ≤ 40 chars
pub fn branch_name(rule: &WorktreeRule, req: &WorktreeRequest) -> Result<String, String>;
pub fn create(req: &WorktreeRequest, rule: &WorktreeRule) -> Result<Worktree, String>;
pub fn list(repo: &Path) -> Result<Vec<Worktree>, String>;
pub fn remove(path: &Path, force: bool) -> Result<(), String>;
```

**Behaviour:** `create` runs the rule's fetch command if any, takes the base from the base command
(its trimmed stdout) or `HEAD`, creates `<repo>/.claude/worktrees/<slug>` on a new branch from the
template (`{slug}`, `{ticket}`), and adds `.claude/worktrees/` to `.git/info/exclude`. Commands run
without a shell, in the repo. A missing ticket when required, an existing branch or path, or a
failing command → error naming it. `remove` refuses a dirty worktree unless `force`. Rules come
from the user settings file `settings.json` in the app data directory (`worktreeRules`); none ship
by default. The New Session dialog shows ticket and description fields when the rule needs them.

**Tests (temporary git repositories):** `slugify_rules`, `rule_for_longest_prefix`,
`branch_template_with_ticket`, `missing_ticket_rejected`, `create_from_head_default_rule`,
`create_uses_base_and_fetch_commands`, `excludes_worktrees_dir`, `existing_branch_rejected`,
`remove_refuses_dirty_unless_forced`, `list_shows_created`.

### P2-T13: Connection profiles

**Files:** `crates/peroun-secrets/src/{lib.rs,bin/peroun-key.rs}`, `app/src-tauri/src/profiles.rs`,
`app/ui/src/profiles/{ProfilesPanel.tsx,ProfileForm.tsx}`; Tests:
`crates/peroun-secrets/tests/secrets.rs`, `app/src-tauri/tests/profiles.rs`, `app/ui/tests/profiles/*.test.tsx`.

**Interfaces (Produces):**

```rust
pub enum ProfileKind { Inherit, AnthropicApiKey, Bedrock { region: String, aws_profile: Option<String> },
    Vertex { project_id: String, region: String }, Gateway { base_url: String } }
pub struct Profile { pub id: String, pub name: String, pub kind: ProfileKind,
    pub models: Option<Models>, pub has_secret: bool }
pub struct Models { pub opus: Option<String>, pub sonnet: Option<String>, pub haiku: Option<String> }
pub fn settings_for(profile: &Profile, key_helper: &Path) -> Option<serde_json::Value>;
pub trait SecretStore { fn get(&self, id: &str) -> Result<Option<String>, String>;
    fn set(&self, id: &str, secret: &str) -> Result<(), String>; fn delete(&self, id: &str) -> Result<(), String>; }
pub struct KeyringStore;   // service "dev.peroun.desktop", account = profile id
pub struct MemoryStore;    // for tests
```

**Behaviour:** Profiles are stored in `profiles.json` (app data, `0600`) without secrets; `Inherit`
(id `inherit`, always present, not deletable) is the default. `settings_for`: Inherit → `None`;
AnthropicApiKey → `{ env: { ANTHROPIC_BASE_URL: "https://api.anthropic.com" }, apiKeyHelper }`;
Gateway → `{ env: { ANTHROPIC_BASE_URL: base_url }, apiKeyHelper }`; Bedrock →
`{ env: { CLAUDE_CODE_USE_BEDROCK: "1", AWS_REGION, AWS_PROFILE? } }`; Vertex →
`{ env: { CLAUDE_CODE_USE_VERTEX: "1", CLOUD_ML_REGION, ANTHROPIC_VERTEX_PROJECT_ID } }`; `models`
set `ANTHROPIC_DEFAULT_OPUS_MODEL`/`_SONNET_`/`_HAIKU_`. `apiKeyHelper` is the quoted path of
`peroun-key` followed by the profile id. `peroun-key <id>` prints the secret and exits 0, or
prints nothing to stdout, a message to stderr, and exits 1 when missing. Starting a session whose
profile needs a secret that is missing fails with "Profile <name> has no key saved". The profile is
shown on every chat header. Commands: `profiles_list`, `profile_save(profile, secret?)`,
`profile_delete(id)`.

**Tests:** `settings_inherit_is_none`, `settings_api_key_and_gateway_use_helper`, `settings_bedrock_env`,
`settings_vertex_env`, `models_set_default_model_env`, `helper_path_is_quoted`, `profiles_file_has_no_secrets`,
`profiles_file_mode_0600` (unix), `inherit_cannot_be_deleted`, `missing_secret_start_error_names_profile`,
`peroun_key_prints_secret_or_fails` (with `MemoryStore` injected through an env var pointing at a
test file store in test builds only); UI `profile_form_never_echoes_secret`, `profile_shown_in_chat_header`.

### P2-S1: End-to-end probe (real agent, throwaway checks, `#[ignore]`)

`app/src-tauri/tests/e2e_agent.rs`, run with `cargo nextest run -p peroun --run-ignored only`, model
`haiku`, scratch directories under the temp dir: start → `ready`; prompt → `textDelta` and `turnEnd`;
a Write → `permissionRequest` → allow once → file exists; AskUserQuestion → answer → reply contains
it; plan mode → `planRequest` → approve; interrupt during `sleep 30` → `turnEnd` within 3 s; a
project hook blocking `BLOCKME` → `promptBlocked`; close → `closed`; resume by `agentSessionId`
remembers the file. Results go to `docs/spikes/s3-e2e-agent.md`.

### P2-T14: Verification

- [ ] `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check` pass.
- [ ] P2-S1 passes on this machine.
- [ ] Manual: two live sessions side by side in different repos; one in a new worktree; a
  permission card, a question card and a plan card answered from the UI; the user's own prompt hook
  blocks a prompt and the UI shows it; interrupt; quit and relaunch restores tabs.
- [ ] `docs/verification/plan-2.md`; final whole-branch review; changelog fragments; version 0.2.0.

## Calls made without the user

ACP-shaped events defined by us (not the ACP wire format yet) · JSON-RPC over stdio with the system
Node.js (bundled Node is Plan 7) · Rust forwards events untyped · "Claude account login" profile
deferred (forcing the CLI's own login over user `env` is not expressible through `--settings`
reliably) · organisation workflow rules are user settings, none shipped · split view up to 4 panes ·
permission-mode select limited to default, acceptEdits, plan (others display only).
