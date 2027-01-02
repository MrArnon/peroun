---
id: P13-T01
title: "Release 1.3.0 (Plan 13)"
plan: plan-13-release-1-3-0
status: done
depends_on: [P13-T11]
test_commit: null
feat_commit: 6abf3bbfcc5e60a1da7340850c15d5a6a3c860ab
---

# P13-T01: Release 1.3.0 (Plan 13)

The umbrella for Plan 13. It is done when P13-T11 is.

- Spec (decided under the owner's delegation): `docs/specs/2027-01-01-release-1-3-0.md`
- Plan, lanes, file ownership, review focus and the estimate: `docs/plans/plan-13-release-1-3-0.md`
- Tasks:
  - [P13-S1](P13-S1-the-probe.md) The probe: keep-awake, Node paths, other agents' documentation
  - [P13-T02](P13-T02-interfaces.md) Interfaces and frozen files
  - [P13-T03](P13-T03-keep-awake-and-node-in-the-core.md) Keep-awake and Node, core (A)
  - [P13-T04](P13-T04-settings-node-panel-and-status.md) Settings, Node panel, status bar (B)
  - [P13-T05](P13-T05-the-printed-address-for-a-late-window.md) The address for a late window (C)
  - [P13-T06](P13-T06-the-parquet-guard-for-60.md) The Parquet guard for 60.x (lane D)
  - [P13-T07](P13-T07-jsdom-31-typescript-7-and-the-pdf-view.md) jsdom 31, TypeScript 7, PDF (E)
  - [P13-T08](P13-T08-quit-guard-and-interrupted-sessions.md) Quit guard, interrupted sessions (F)
  - [P13-T09](P13-T09-limit-continue-drafts-and-sounds.md) Limit continue, drafts and sounds (G)
  - [P13-T10](P13-T10-known-limits-and-drifts.md) Known limits and drifts (lane H)
  - [P13-T11](P13-T11-verification-and-1-3-0.md) Verification and 1.3.0
- [P11-T10](P11-T10-account-connections-for-other-agents.md) (account connections for other
  agents) moved out by ruling R8; it stays planned for a later plan.

## Scope

The owner's list for 1.3.0 (2027-01-01), every item in:

| Item | Spec | Task |
| --- | --- | --- |
| 1. Keep the computer awake while sessions work | K1–K5 | P13-T03, P13-T04 |
| 2. Settings categories folded at the start | S1 | P13-T04 |
| 3. Node guided (discovery, package dependencies, panel, end-of-support table) | N1–N5 | P13-T03, P13-T04 |
| 4. The cask's `depends_on macos: :sonoma` | N4 | P13-T03 |
| 5. Account connections for other agents | moved out (R8) | P11-T10, later |
| 6. Chat header: the path's last segment, the name's tooltip | H1 | P13-T04 |
| 7. parquet 60.x, the guard re-derived | P1–P3 | P13-T06 |
| 8. jsdom 31 | D1 | P13-T02, P13-T07 |
| 9. TypeScript 7 | D2 | P13-T07 |
| 10. The PDF view's 20 px | D3 | P13-T07 |
| 11. The printed address for a second window | A6 | P13-T05 |
| 12. The pty hub's code copies | L1 | P13-T02, P13-T10 |
| 13. One login-shell read; a step's wait cancels | L2 | P13-T03 |
| 14. Group toggles without the chevron in the name | L3 | P13-T04 |
| 15. Doc drifts, 11 B, narrow tool names, a P2-T16 row | L4 | P13-T10 |
| 16. Every open bot pull request, closed at the end | — | P13-T11 |
| R1. Ask before quitting | Q1 | P13-T08 |
| R2. Interrupted sessions | Q2 | P13-T08 |
| R3. Continue when the limit resets | C1 | P13-T09 |
| R4. Drafts survive a restart | C2 | P13-T09 |
| R5. The next session that needs you | C3 | P13-T04 |
| R6. Notification sounds by kind | C4 | P13-T09 |
| 1.3.0, released as 1.2.0 was | — | P13-T11 |

Moved out: item 5 by ruling R8, and the research's later candidates (spec, Not in this plan).
