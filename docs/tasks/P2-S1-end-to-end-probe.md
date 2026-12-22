---
id: P2-S1
title: "End-to-end probe"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: [P2-T08, P2-T13]
test_commit: null
feat_commit: null
---

# P2-S1: End-to-end probe

`app/src-tauri/tests/e2e_agent.rs`, run with `cargo nextest run -p peroun --run-ignored only`, model
`haiku`, scratch directories under the temp dir: start → `ready`; prompt → `textDelta` and `turnEnd`;
a Write → `permissionRequest` → allow once → file exists; AskUserQuestion → answer → reply contains
it; plan mode → `planRequest` → approve; interrupt during `sleep 30` → `turnEnd` within 3 s; a
project hook blocking `BLOCKME` → `promptBlocked`; close → `closed`; resume by `agentSessionId`
remembers the file. Results go to `docs/spikes/s3-e2e-agent.md`.
