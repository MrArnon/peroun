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
- Moving secret-looking environment values into a connection profile's keychain entry.
- Announcing changes made outside Peroun to open sessions.
- Test-running a hook with a real session's last input.

From the final review of Plan 8:

- Test-running a hook on Windows, through Git Bash or PowerShell as the agent finds them. 0.11.0
  refuses it with `TEXT_NO_WINDOWS_RUN`. The Windows runner test
  (`docs/spikes/s9-config-probe.md`, Hooks) found the agent runs a command hook with
  Git Bash (`/usr/bin/bash` 5.3) by default, also with Git's folders taken off `PATH` (the agent
  finds it elsewhere); `shell: "bash"` runs Git Bash and `shell: "powershell"` runs `pwsh` 7.6;
  the hook sees `CLAUDE_PROJECT_DIR`. A machine without Git could not be observed on the runner,
  so the fallback to PowerShell stays as documented. The test-run would find the shell the way
  the agent does and keep the run's other rules (scratch folder, clean environment, limits).
- Widening `peroun-cli`'s `is_invisible_format` to the tag characters (U+E0000 to U+E007F) that
  the native confirmations already show as codes on their own, so one list serves every place
  that shows hidden characters.
- One rule for which hooks can be test-run: the crate's `Hook::run_refusal` refuses any `shell`
  member, while the host's (which decides in 0.11.0) allows `shell: "bash"`; wire the overview and
  the run to one of them, refusing only a shell Peroun does not run.
- The in-process line diff that previews use without git writes hunk headers without git's
  function context (the text after the second `@@`).
- Writes to a level the view shows as read-only: when the agent reads its user settings from
  another folder, the forms and hook switches still write the user file Peroun knows; refuse them
  as the view does.
