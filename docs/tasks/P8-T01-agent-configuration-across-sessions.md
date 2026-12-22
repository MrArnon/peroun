---
id: P8-T01
title: "Agent configuration across sessions"
plan: plan-8-agent-configuration
status: planned
depends_on: [P3-T01, P5-T01]
test_commit: null
feat_commit: null
---

# P8-T01: Agent configuration across sessions

Requested by the user on 2026-12-22 for a late stage. One place to view and change the
configuration that applies to every session: the user-level `CLAUDE.md` and memory files in the
agent's config directory, `settings.json` (permissions, environment, model, status line), hooks
(list, add, edit, enable or disable, test-run with sample input), agents, commands, skills and
output styles; and the same for a project's `.claude/` directory, with the precedence of each level
shown (managed, user, project, local, command line). Edits are validated before saving, shown as a
diff, and backed up; a running session is told which changes need a restart. To be detailed with
superpowers:writing-plans when Plans 3 and 5 have shipped.
