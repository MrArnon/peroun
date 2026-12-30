---
id: P11-T01
title: "Release 1.1.1 (Plan 11)"
plan: plan-11-release-1-1-1
status: done
depends_on: [P11-T09]
test_commit: null
feat_commit: 992b0654d23bac78138a9d0142dc447bbb7d9d97
---

# P11-T01: Release 1.1.1 (Plan 11)

The umbrella for Plan 11. It is done when P11-T09 is.

- Spec (decided under the owner's delegation): `docs/specs/2027-01-12-release-1-1-1.md`
- Plan, lanes, frozen files, review focus and the estimate: `docs/plans/plan-11-release-1-1-1.md`
- Tasks:
  - [P11-S1](P11-S1-release-1-1-1-probe.md) Release 1.1.1 probe
  - [P11-T02](P11-T02-interfaces-and-room.md) Interfaces and room
  - [P11-T03](P11-T03-the-sign-in-in-the-core.md) The sign-in in the core
  - [P11-T04](P11-T04-the-sign-in-in-the-page.md) The sign-in in the page
  - [P11-T05](P11-T05-an-mcp-server-s-sign-in-in-the-core.md) An MCP server's sign-in in the core
  - [P11-T06](P11-T06-sign-in-from-the-problem-list-and-a-current-list.md) Sign in from the
    problem list, and a current list
  - [P11-T07](P11-T07-other-folders-back-and-a-calm-first-start.md) Other folders back in one
    step, and a calm first start
  - [P11-T08](P11-T08-hiding-activity-bar-buttons.md) Hiding activity bar buttons
  - [P11-T09](P11-T09-verification-and-1-1-1.md) Verification and 1.1.1
- Follow-up: [P11-T10](P11-T10-account-connections-for-other-agents.md) account connections for
  other agents, planned for 1.2.0.

## Scope

The owner's approved list for 1.1.1 (2026-12-30), every item in:

| Item | Spec goal | Task |
| --- | --- | --- |
| 1. The default agent signs in on any version, out of sight, closing on its own | 1 | P11-S1, P11-T03, P11-T04 |
| 2. A terminal only as a last resort, with a guide: where the code is, how it is given, what happens next | 2 | P11-T03, P11-T04 |
| 3. The stuck sign-in's cause found and fixed | 3 | P11-S1, then P11-T03 or P11-T04 by its ruling |
| 4. "Open again" opens only the automatic page | 4 | P11-T03, P11-T04 |
| 5. A known state instead of "Unknown" | 5 | P11-T03, P11-T04 |
| 6. Account kinds name their agent and start nothing until Sign in | 6 | P11-T03, P11-T04 |
| 7. "Sign in" for an MCP server that needs it, then a reconnect everywhere | 7 | P11-T05, P11-T06 |
| 8. A current problem list; no "Not checked yet" under problems | 8 | P11-T06 |
| 9. A hidden "Other folders" group back in one step, and in Settings | 9 | P11-T07 |
| 10. A calm first start | 10 | P11-T07 |
| 11. Hiding activity bar buttons | 11 | P11-T08 |
| 12. 1.1.1, as 1.1.0 was released | 12 | P11-T09 |

Moved out by the owner: account connections for other agents (spec, Not in this plan), to P11-T10.
