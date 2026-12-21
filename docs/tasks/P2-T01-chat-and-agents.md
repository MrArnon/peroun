---
id: P2-T01
title: "Chat and agents"
plan: plan-2-chat-agents
status: planned
depends_on: [P1-T15]
test_commit: null
feat_commit: null
---

# P2-T01: Chat and agents

Placeholder for Plan 2. It is detailed into tasks with the writing-plans skill when Plan 1 ships.

## Scope

Node sidecar with `AgentBackend` (ACP-shaped) and the Claude SDK backend; streaming chat; cards per
spike findings; interrupt; multiple sessions, split view; worktree sessions with configurable branch naming;
connection profiles via `--settings` + keychain `apiKeyHelper`; profile shown per session.

## Carried from Plan 1

- Pair tool calls with their results by `tool_use_id` (transcript items carry no id yet, so
  parallel tool calls can show the wrong output).
- Windows: kill terminal process trees with a Job Object (needs an ADR for the FFI crate).
- Rename `SessionMeta.provider` ("claude-code") to `agent` (CONTEXT.md: Claude Code is the agent).
- Resume a session from its project cwd, not the latest cwd (worktree sessions).
- Gate `app/src-tauri` coverage (excluding `ipc.rs` and `run()`).
- Production license exception mechanism (ADR) for the Agent SDK, plus an allowlist sync test.
- Resolve the login-shell PATH in `Env` (GUI launches on macOS); a UI error-surfacing pattern;
  PTY reattach after a UI reload.
- Move the index integrity check and rebuild off the main thread (they delay the first window);
  rebuild only on corruption or a schema mismatch, not on transient errors; add a single-instance guard.
- Per-terminal writer queue so keystrokes keep their order (async commands can interleave).
