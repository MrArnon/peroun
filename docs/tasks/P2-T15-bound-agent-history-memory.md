---
id: P2-T15
title: "Bound agent history memory"
plan: plan-2-chat-and-agents
status: todo
depends_on: [P2-T14]
test_commit: null
feat_commit: null
---

# P2-T15: Bound agent history memory

**Behaviour:** The host's per-session event history and the UI session store are freed when a
session's tab is dismissed or a session is replaced by "Restart session" (new command
`agent_forget(key)` and a matching store removal). Each session's history has a byte budget as
well as the 2,000-event cap; tool results are truncated in the history copy (the live event is
unchanged). The login-shell read gives `PATH` its own budget so imported agent variables can never
push it out.

**Tests:** forget frees host and store entries; a closed session's history is freed on dismiss; a
history over the byte budget drops the oldest events first; a large tool result is truncated in
history only; an oversized imported variable set leaves `PATH` intact.
