---
id: P6-T14
title: "Other providers follow-up (Plan 6b)"
plan: plan-6b-other-providers-follow-up
status: planned
depends_on: [P6-T13]
test_commit: null
feat_commit: null
---

# P6-T14: Other providers follow-up (Plan 6b)

Placeholder for Plan 6b. It is detailed into a spec, a plan and tasks with the writing-plans skill
after 0.9.0 ships, from what the owner asks for after using other agents.

## Scope

What Plan 6 leaves, from its spec's [Plan 6b](../specs/2026-12-28-other-providers.md#plan-6b)
section:

- A `SessionSource` per agent that reads its own history files, where its makers document the
  format, for full-text search and a transcript that does not start the agent.
- The protocol's file system client methods (reading unsaved editor text; writing through the
  editor's write rule) and terminal client methods (commands in Peroun's terminal tabs).
- Questions through elicitation; terminal sign-in methods; logging out.
- Peroun's MCP server list passed to an agent; more folders for a session; a session's title from
  the agent; deleting an agent's sessions.
- Subagent sessions, compaction notices and session messages as their own items.
- Any agent table row that the spec's Section 10 rule stopped in P6-S1, with its reason.

Not in Plan 6b: a chat with a model through no agent program (spec Decision 7).
