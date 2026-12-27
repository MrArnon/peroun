---
id: P8-T13
title: "Agent configuration follow-up (Plan 8b)"
plan: plan-8b-agent-configuration-follow-up
status: planned
depends_on: [P8-T12]
test_commit: null
feat_commit: null
---

# P8-T13: Agent configuration follow-up (Plan 8b)

Placeholder for Plan 8b. It is detailed into a spec, a plan and tasks with the writing-plans skill
after 0.11.0 ships, from what the owner asks for after using the configuration view.

## Scope

What Plan 8 leaves, from its spec's [Plan 8b](../specs/2026-12-30-agent-configuration.md#plan-8b)
section:

- Other agents' configuration files (the agents Plan 6 added), read-only first, where their makers
  document the format; the protocol carries none of it (spec Decision 24).
- Items that plugins bring (hooks, agents, commands, skills), shown read-only with their plugin.
- A skill's other files (scripts and resources), and imports inside instruction files followed and
  listed.
- Rules folders, if P8-S1 found that the installed agent does not read them yet.
- Moving secret-looking environment values into a connection profile's keychain entry.
- Announcing changes made outside Peroun to open sessions.
- Test-running a hook with a real session's last input.
