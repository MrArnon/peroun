---
id: P2-T05
title: "Terminal reliability"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: []
test_commit: 669ed40
feat_commit: null
---

# P2-T05: Terminal reliability

**Files:** `app/src-tauri/src/pty.rs`, `app/ui/src/{TerminalTab.tsx,api.ts}`.

**Interfaces (Produces):** Tauri command `pty_list() -> Vec<PtyInfo>` with
`PtyInfo { id: String, session_id: String, exited: Option<i32> }` (camelCase).

**Behaviour:** Each terminal has one writer thread fed by a channel, so writes keep their order.
An exited terminal stays listed with its code until closed. After a UI reload the app reattaches
to terminals listed by `pty_list` (their buffered output is not replayed).

**Tests:** (blind) `app/src-tauri/tests/pty_hub.rs`: `writes_keep_order_under_concurrency`
(100 concurrent writes of numbered lines to the `pty_echo` helper arrive in order),
`list_shows_exited_code`; UI `app/ui/tests/TerminalReattach.test.tsx`: `reattaches_listed_terminals`.
