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
