---
id: P12-T01
title: "Release 1.2.0 (Plan 12)"
plan: plan-12-release-1-2-0
status: done
depends_on: [P12-T05]
test_commit: null
feat_commit: cf454485f5541cc012bd62a3140e954f106ff6fd
---

# P12-T01: Release 1.2.0 (Plan 12)

The umbrella for Plan 12. It is done when P12-T05 is.

- Spec (decided under the owner's delegation): `docs/specs/2026-12-31-release-1-2-0.md`
- Plan, lanes, file ownership, review focus and the estimate: `docs/plans/plan-12-release-1-2-0.md`
- Tasks:
  - [P12-T02](P12-T02-the-sign-in-in-the-core.md) The sign-in in the core (lane A)
  - [P12-T03](P12-T03-the-sign-in-page.md) The sign-in page (lane B)
  - [P12-T04](P12-T04-ticks-and-settings-categories.md) Ticks and Settings categories (lane C)
  - [P12-T05](P12-T05-verification-and-1-2-0.md) Verification and 1.2.0
- Follow-up: [P11-T10](P11-T10-account-connections-for-other-agents.md) account connections for
  other agents, re-pointed to Plan 13 (1.3.0).

## Scope

The owner's approved list for 1.2.0 (2026-12-31), every item in:

| Item | Spec | Task |
| --- | --- | --- |
| 1. A code's echo dropped from the tab's buffer (security M1) | A1 | P12-T02 |
| 2. The tab's Ctrl+C after the drain (security M2) | A2 | P12-T02 |
| 3. One login tab per connection and per MCP server (security M3, UI M7) | A3 | P12-T02 |
| 4. One status run at a time (core M1) | A4 | P12-T02 |
| 5. Drain and spacing from the answer (core M2) | A5 | P12-T02 |
| 6. The base64 copy zeroed (core M4) | A6 | P12-T02 |
| 7. `a_failed_help_is_asked_again` (core M5) | A7 | P12-T02 |
| 8. The ended line announced (re-review UI M1) | B1 | P12-T03 |
| 9. A refused "Show all" cleared (re-review UI M2) | B2 | P12-T03 |
| 10. Focus after a failed send (re-review UI M3) | B3 | P12-T03 |
| 11. A late prompt still ended (re-review platform 1) | B4 | P12-T03 |
| 13. Two endings in order (spec N1) | B5 (V5 written) | P12-T03 |
| 14. A tick on each shown activity bar button | C1 | P12-T04 |
| 15. Settings in folded categories, demo scene, README shot | C2, C3 | P12-T04, P12-T05 |
| 1.2.0, released as 1.1.1 was | Goal 4 | P12-T05 |

Moved out: UI M5 (spec, Not in this plan); account connections for other agents (P11-T10, 1.3.0).
