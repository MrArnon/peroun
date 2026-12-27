---
id: P8-T01
title: "Agent configuration across sessions"
plan: plan-8-agent-configuration
status: done
depends_on: [P3-T01, P5-T01, P8-T12]
test_commit: null
feat_commit: 33c98f4672f5e7312213dda0d2ec4792b1aaecae
---

# P8-T01: Agent configuration across sessions

The umbrella for Plan 8. It is done when P8-T12 is.

- Spec (decided under the owner's delegation): `docs/specs/2026-12-30-agent-configuration.md`
- Plan, lanes and review focus: `docs/plans/plan-8-agent-configuration.md`
- Tasks:
  - [P8-S1](P8-S1-agent-configuration-probe.md) Agent configuration probe
  - [P8-T02](P8-T02-interfaces-and-room.md) Interfaces and room
  - [P8-T03](P8-T03-settings-documents-checks-and-masking.md) Settings documents, checks and masking
  - [P8-T04](P8-T04-scan-and-overview.md) Scan and overview
  - [P8-T05](P8-T05-config-write-rule-files-and-backups.md) Config write rule, files and backups
  - [P8-T06](P8-T06-hooks-and-test-runs.md) Hooks and test-runs
  - [P8-T07](P8-T07-provenance-and-notices.md) Provenance and notices
  - [P8-T08](P8-T08-the-configuration-view.md) The configuration view
  - [P8-T09](P8-T09-forms-and-the-review-dialog.md) Forms and the review dialog
  - [P8-T10](P8-T10-hooks-panel-and-test-runs.md) Hooks panel and test-runs
  - [P8-T11](P8-T11-config-files-in-the-editor-and-restart.md) Config files in the editor and restart
  - [P8-T12](P8-T12-verification-and-0-11-0.md) Verification and 0.11.0
- Follow-up: [P8-T13](P8-T13-agent-configuration-follow-up.md) Plan 8b, in
  `docs/plans/plan-8b-agent-configuration-follow-up.md`.

## Scope

As the owner set it on 2026-12-22: one place to view and change the configuration that applies to
every session: the user-level `CLAUDE.md` and memory files in the agent's config directory,
`settings.json` (permissions, environment, model, status line), hooks (list, add, edit, enable or
disable, test-run with sample input), agents, commands, skills and output styles; and the same for a
project's `.claude/` directory, with the precedence of each level shown (managed, user, project,
local, command line). Edits are validated before saving, shown as a diff, and backed up; a running
session is told which changes need a restart.

The spec records how each part was decided: Peroun writes the files itself through a config write
rule built on Plan 5's (Decisions 1, 10, 11 and 27), which level wins comes from the agent library's
own merge (Decision 2), form edits keep the file's text (Decision 3), every change that makes the
agent run code or skip prompts is confirmed natively on every path (Decision 9), the mode that
skips every prompt is never written (Decision 14), config files are recognised by path however
they are opened (Decision 38), secret values never leave the core (Decision 7), a hook is turned
off through Peroun's own record (Decision 15), test-runs run in a scratch folder (Decision 17),
backups live in Peroun's data folder (Decision 22), open sessions get a notice (Decision 23), and
other agents' configuration is Plan 8b (Decision 24). The design review of 2026-12-27 and the
controller's rulings added Decisions 37 to 49.
