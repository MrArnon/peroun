---
id: P8-T13
title: "Agent configuration follow-up (Plan 8b)"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T12, P8-T26]
test_commit: null
feat_commit: 41acff05aaf1ba5d6ad3f62b1050253798c833bf
---

# P8-T13: Agent configuration follow-up (Plan 8b)

The umbrella for Plan 8b. It is done when P8-T26 is.

- Spec (decided under the owner's delegation):
  `docs/specs/2027-01-03-agent-configuration-follow-up.md`
- Plan, lanes, shared files and review focus: `docs/plans/plan-8b-agent-configuration-follow-up.md`
- Tasks:
  - [P8-S2](P8-S2-agent-configuration-follow-up-probe.md) Agent configuration follow-up probe
  - [P8-T14](P8-T14-follow-up-interfaces-and-room.md) Follow-up interfaces and room
  - [P8-T15](P8-T15-hidden-characters-run-rule-and-hunk-headers.md) Hidden characters, one run
    rule and hunk headers
  - [P8-T16](P8-T16-read-only-levels-and-deleted-files.md) Read-only levels and deleted files
  - [P8-T17](P8-T17-test-runs-on-every-system.md) Test-runs on every system
  - [P8-T18](P8-T18-samples-from-a-session.md) Samples from a session
  - [P8-T19](P8-T19-plugin-items.md) Plugin items
  - [P8-T20](P8-T20-skill-files-imports-and-keyboard-settings.md) Skill files, imports and keyboard
    settings
  - [P8-T21](P8-T21-moving-a-key-into-a-connection-profile.md) Moving a key into a connection
    profile
  - [P8-T22](P8-T22-changes-made-outside-peroun.md) Changes made outside Peroun
  - [P8-T23](P8-T23-other-agents-files.md) Other agents' files
  - [P8-T24](P8-T24-the-views-new-rows-and-the-other-agents-tab.md) The view's new rows and the
    other agents tab
  - [P8-T25](P8-T25-session-samples-key-moves-and-the-shell-in-the-ui.md) Session samples, key moves
    and the shell in the UI
  - [P8-T26](P8-T26-verification-and-0-15-0.md) Verification and 0.15.0
- Follow-up: [P8-T27](P8-T27-agent-configuration-later.md) what Plan 8b moves out or leaves,
  planned.

## Scope

What Plan 8 leaves, from its spec's [Plan 8b](../specs/2026-12-30-agent-configuration.md#plan-8b)
section and the final review of Plan 8, as Plan 8b's spec takes each item in (its Goals) or moves
it out with its reason (its Not in this plan):

- Other agents' configuration files, read-only, where their makers document them: Goal 4.
- Items that plugins bring, read-only with their plugin: Goal 1.
- A skill's other files and imports inside instruction files: Goal 2; keyboard settings: Goal 3.
- Moving secret-looking environment values into a connection profile: Goal 10 for the agent's key;
  other values moved out to P8-T27.
- Announcing changes made outside Peroun: Goal 11.
- Test-running a hook with a real session's last input: Goal 7.
- Test-running a hook on Windows: Goal 6.
- The tag characters in `is_invisible_format`: Goal 5.
- One rule for which hooks can be test-run: Goal 6.
- `git`'s function context in the in-process diff's hunk headers: Goal 8.
- No write to a level the view shows read-only: Goal 9.
- Backups of deleted files (Plan 8's Section 8 known limit): Goal 12.
