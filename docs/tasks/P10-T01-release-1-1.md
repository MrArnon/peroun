---
id: P10-T01
title: "Release 1.1 (Plan 10)"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T19]
test_commit: null
feat_commit: 3691b7a4d43a122769bb97a0dce2f696e12bd4bc
---

# P10-T01: Release 1.1 (Plan 10)

The umbrella for Plan 10. It is done when P10-T19 is.

- Spec (decided under the owner's delegation): `docs/specs/2027-01-05-release-1-1.md`
- Plan, lanes, frozen files and review focus: `docs/plans/plan-10-release-1-1.md`
- Tasks:
  - [P10-S1](P10-S1-release-1-1-probe.md) Release 1.1 probe
  - [P10-T21](P10-T21-housekeeping.md) Housekeeping (the controller; local part after P10-S1)
  - [P10-T02](P10-T02-interfaces-and-room.md) Interfaces and room
  - [P10-T03](P10-T03-staging-and-discarding-in-the-core.md) Staging and discarding in the core
  - [P10-T04](P10-T04-commit-branches-push-and-pull-in-the-core.md) Commit, branches, push and
    pull in the core
  - [P10-T05](P10-T05-diff-lines-and-scroll-in-changes.md) Diff lines and scroll in Changes
  - [P10-T06](P10-T06-stage-unstage-and-discard-in-the-changes-view.md) Stage, unstage and
    discard in the Changes view
  - [P10-T07](P10-T07-the-commit-box-branches-push-and-pull-in-the-changes-view.md) The commit
    box, branches, push and pull in the Changes view
  - [P10-T08](P10-T08-file-operations-and-save-as-in-the-core.md) File operations and Save As in
    the core
  - [P10-T09](P10-T09-file-operations-in-the-tree-and-save-as-in-the-editor.md) File operations
    in the tree and Save As in the editor
  - [P10-T10](P10-T10-terminals-that-keep-their-screen-when-moved.md) Terminals that keep their
    screen when moved
  - [P10-T11](P10-T11-dropping-files-on-a-terminal.md) Dropping files on a terminal
  - [P10-T12](P10-T12-sign-in-state-sign-in-and-sign-out-in-the-sidecar-and-the-core.md) Sign-in
    state, sign-in and sign-out in the sidecar and the core
  - [P10-T13](P10-T13-sign-in-and-sign-out-in-settings-and-the-start-card.md) Sign-in and
    sign-out in Settings and the start card
  - [P10-T14](P10-T14-plan-feedback-tool-details-and-task-chips.md) Plan feedback, tool details
    and task chips
  - [P10-T15](P10-T15-the-message-box-and-the-model-list.md) The message box and the model list
  - [P10-T16](P10-T16-the-plugins-marker-explains-itself.md) The plugins marker explains itself
  - [P10-T17](P10-T17-file-links-in-replies.md) File links in replies
  - [P10-T18](P10-T18-sessions-from-other-folders.md) Sessions from other folders
  - [P10-T22](P10-T22-the-notify-helper-its-channel-and-the-hook-entries.md) The notify helper,
    its channel and the hook entries
  - [P10-T23](P10-T23-terminal-attention-and-the-settings-switches.md) Terminal attention and the
    settings switches
  - [P10-T24](P10-T24-the-default-agent-s-sign-in-in-the-core.md) The default agent's sign-in in
    the core
  - [P10-T25](P10-T25-the-default-agent-s-sign-in-in-settings-and-the-start-card.md) The default
    agent's sign-in in Settings and the start card
  - [P10-S2](P10-S2-plan-limits-probe.md) Plan limits probe, then
    [P10-T26](P10-T26-plan-limits-interface-addendum.md) Plan limits interface addendum
  - [P10-T27](P10-T27-plan-limits-from-the-agent-s-reports.md) Plan limits from the agent's
    reports
  - [P10-T28](P10-T28-plan-limits-in-the-chat-view-and-connections.md) Plan limits in the chat
    view and Connections
  - [P10-T19](P10-T19-verification-and-1-1-0.md) Verification and 1.1.0
- Follow-up: [P10-T20](P10-T20-after-1-1.md) what Plan 10 leaves, planned.

## Scope

The owner's approved list for 1.1.0 (2026-12-29), with the items they added the same day:

| Item | Spec goal | Task |
| --- | --- | --- |
| Bug 1: plan feedback has no send | 1 | P10-T14 |
| Bug 2: the plugins marker explains nothing and stays | 2 | P10-T16 |
| Bug 3: a moved terminal is blank and lags | 3 | P10-T10 |
| Bug 4: diff line colours stop short after a resize | 4 | P10-T05 |
| Feature: source control in Changes | 5 | P10-T03, P10-T04, P10-T06, P10-T07 |
| Feature: drop files on a terminal | 6 | P10-T11 |
| Plan 5b: files and folders from the tree, Save As | 7 | P10-T08, P10-T09 |
| Plan 6b: sign-in state, sign in and out | 8 | P10-T12, P10-T13 |
| Small: tool details unfolded, per turn | 9 | P10-T14 |
| Small: the model list sooner | 10 | P10-T15 |
| Small: slash commands by descriptions | 11 | P10-T15 |
| Small: pills in four panes, a box measured when shown | 12 | P10-T15 |
| Small: paste with text and an image | 13 | P10-T15 |
| Small: stop a task from its chip | 14 | P10-T14 |
| Added: file links in replies | 17 | P10-T17 |
| Added: the release badge follows the tag | 18 | P10-T19 |
| Added: session groups the owner can read | 19 | P10-T18 |
| Added: clean-up of leftovers | 20 | P10-T21, P10-T19 |
| Added: agents in terminals notify | 21 | P10-T22, P10-T23 |
| Added: the default agent's sign-in, account connections | 22 | P10-T24, P10-T25 |
| Added: plan limits | 23 | P10-S2, P10-T26, P10-T27, P10-T28 |
| 1.1.0 with one test round | 15 | P10-T19 |

Plan 5b's and Plan 6b's tasks taken over are listed in the spec's
[Plan 5b and Plan 6b tasks taken
over](../specs/2027-01-05-release-1-1.md#plan-5b-and-plan-6b-tasks-taken-over).
