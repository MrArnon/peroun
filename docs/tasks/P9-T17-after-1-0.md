---
id: P9-T17
title: "After 1.0.0"
plan: plan-9b-after-1-0
status: planned
depends_on: [P9-T16]
test_commit: null
feat_commit: null
---

# P9-T17: After 1.0.0

Placeholder for what Plan 9 moves out or leaves. It is detailed into a spec, a plan and tasks with
the writing-plans skill after 1.0.0 ships, when a condition below holds or from what the owner asks
for after using 1.0.0. Plans 5b (`P5-T20`) and 6b (`P6-T14`) come first, as the owner decided.

## Scope

Moved out of Plan 9, from its spec's
[Not in this plan](../specs/2027-01-04-release-1-0.md#not-in-this-plan), each with the condition
that brings it back:

- A system banner on macOS while Peroun is in front: when the notification library lets the app
  present in front, or when Peroun moves to the system's newer notification service, which needs a
  signed app.
- "Open with…" on Linux: when the owner uses Peroun on a Linux desktop and asks; the desktop
  portal's chooser needs a file descriptor passed over the session bus.
- Declared types on Linux (a `MimeType` line): when desktops honour a "not default" mark, or the
  owner asks for Peroun in the short "Open with" list.
- Folders opened from outside as known folders: when the owner asks, with Plan 1's known-folder
  rules reviewed.
- A tasks count for all sessions in the status bar: when the owner asks after using the bar.

Left by Plan 9, from its spec's
[What is left](../specs/2027-01-04-release-1-0.md#what-is-left):

- One action to unfold every tool detail of a turn.
- Task chips that stop a task without opening the panel.
- Dragging several tree rows at once, and dragging into the editor's text.

Still with their own placeholders, unchanged by Plan 9: `P4-T38` (Plan 4c) and `P8-T27`.
