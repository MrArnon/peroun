---
id: P14-T01
title: "Release 1.3.1 (Plan 14)"
plan: plan-14-release-1-3-1
status: todo
depends_on: [P14-T07]
test_commit: null
feat_commit: null
---

# P14-T01: Release 1.3.1 (Plan 14)

The umbrella for Plan 14. It is done when P14-T07 is.

- Spec (decided under the owner's delegation): `docs/specs/2027-01-02-release-1-3-1.md`
- Plan, lanes, file ownership, review focus and the estimate: `docs/plans/plan-14-release-1-3-1.md`
- Tasks:
  - [P14-S1](P14-S1-the-probe.md) The probe: the other agents at run time (done, spike S17)
  - [P14-T02](P14-T02-interfaces.md) Interfaces and frozen files
  - [P14-T03](P14-T03-agent-connections-in-the-core.md) Agent connections, core (A)
  - [P14-T04](P14-T04-agent-connections-in-the-ui.md) Agent connections, form, list, dialog (B)
  - [P14-T05](P14-T05-core-leftovers.md) Core leftovers: the hold, the echo, the Parquet guard (C)
  - [P14-T06](P14-T06-ui-leftovers.md) UI leftovers: Node, interrupted, keep-awake note (D)
  - [P14-T08](P14-T08-sign-in-chooser.md) Where to sign in: the chooser and every sign-in's UI (E)
  - [P14-T09](P14-T09-agents-own-sign-in.md) The agents' own sign-in, core (F)
  - [P14-T10](P14-T10-chat-runs-on-a-connection.md) Chat runs on a connection, side by side (A2)
  - [P14-T07](P14-T07-verification-and-1-3-1.md) Verification and 1.3.1
- [P11-T10](P11-T10-account-connections-for-other-agents.md) (account connections for other
  agents) is brought back into this plan; P14-T03 and P14-T04 carry it, and it is done when
  P14-T07 is.

## Scope

Ruling R3 of Plan 14 (2027-01-02), every item in:

| Item | Spec | Task |
| --- | --- | --- |
| 1. The four subscriptions side by side (owner's R6, first priority): a folder of its own for `codex-acp` and `kimi` (Linux, macOS, P11-T10), the agent's own sign-in for the five other rows, the chooser (R7) | A1–A8, O1–O9, DR1–DR30 | P14-S1, P14-T02, P14-T03, P14-T04, P14-T08, P14-T09, P14-T10 |
| 2. UI M1: the start area follows the newest Node answer | L1 | P14-T06 |
| 3. UI M2: an interrupted line stays until its resume starts | L2 | P14-T02, P14-T06 |
| 4. UI M3: Settings follows the keep-awake note | L3 | P14-T06 |
| 5. UI M5: a history row names only marks it shows | L4 | P14-T06 |
| 6. Core M1: no stale hold from the chat count | L5 | P14-T02, P14-T05 |
| 7. Core M2: an echo on an open line is cut | L6 | P14-T05 |
| 8. Core M4: Ctrl+Q leaves Q1 off macOS | L7 | P14-T07 |
| 9. Core N1: a Windows repaint split across two reads is cut | L8 | P14-T05 |
| 10. Security M2: a dictionary's decoded size bounded | L9 | P14-T05 |
| 11. Security M3: the echo's matching copies zeroed | L10 | P14-T05 |
| 12. Security re-review: the Linux hold finds its `cat` | L11 | P14-T05 |
| 13. Every open bot pull request, closed at the end | B1 | P14-T07 |
| 1.3.1, released as 1.3.0 was | — | P14-T07 |

Moved out: a folder of its own for the five rows that fail the probe (they get the agent's own
sign-in), Windows for the folder kind (there `codex-acp` and `kimi` sign in their own way, DR1), a
connection's past sessions in the list and a default per agent (spec, Not in this plan).
