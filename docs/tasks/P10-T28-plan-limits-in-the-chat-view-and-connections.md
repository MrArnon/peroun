---
id: P10-T28
title: "Plan limits in the chat view and Connections"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T27]
test_commit: 2bf4b25bdef62ec1c09cc90314f0b579c261a6b7
feat_commit: f7cc4b92f0e4dcbcedbbd7f175d0a1ca71deaeb3
---

# P10-T28: Plan limits in the chat view and Connections

Lane O, after P10-T27. Spec: Goal 23; Plan limits, A74 to A77, and its Amendments from P10-S2
(Q2, Q3, Q6). The tests mock the events.

## Files

- Modify: `app/ui/src/chat/planLimits/PlanLimits.tsx`, new `app/ui/src/chat/planLimits/
  {lastKnown.ts,planLimits.css}`
- Tests: new `app/ui/tests/p10-plan-limits/**`; deletes `app/ui/tests/interfaces-10/lane-o.test.ts`
- Changelog: `changelog.d/plan-limits.added.md`

## Behaviour

- **The compact line** (`place: "line"`, from `planSeen(sessionKey)`): for `usage`, "Usage-based:
  no plan limit"; for `plan` or a session with limits, the limit with the least left: "5-hour: 38%
  left · resets 21:40" (the day added when not today; the owner's time zone and 24- or 12-hour
  clock as the system shows it); no limit yet: "Plan limits: not reported yet"; `unknown` with no
  limit: nothing. A button whose accessible name lists every limit it summarises.
- **The popover**: every window seen, in the order five-hour, weekly, weekly per model, extra
  usage, other; each with its share left (or "Not reported yet"), its reset time and "seen 12:04"
  (when the value last changed: the agent reports changes only, Q3); an `overage` limit with a
  label reads "Extra usage, weekly", without one "Extra usage"; the heading "Plan limits", never
  the plan's type (it holds a product name, Q6).
- **A passed reset** (Q3): a limit whose `resetsAt` is past reads "Not reported yet" (line,
  popover and row) until the next event; the line then summarises the others.
- **Warnings** (A75): under `PLAN_LIMIT_LOW` (10) percent left or `warning`, the needs-you colour
  and the words "nearly used"; `reached`, "`<window>` limit reached · resets `<time>`". No
  notification.
- **The Connections row** (`place: "row"`): for a connection of kind key, gateway, Bedrock or
  Vertex, "Usage-based: no plan limit"; otherwise the last values seen for it (`lastKnown.ts`,
  the page's storage under `peroun.planLimits.<connection>`, at most 16 limits, written when a
  session of that connection reports, read in a try so a refused storage shows "Not reported
  yet") with "seen `<time>`".
- Light and dark tokens from the theme; text contrast as the app's other status text; no brand
  or product name in Peroun's own words.
- Budget: `PlanLimits` within 3 KiB; nothing in the first chunk beyond P10-T26.

## Interfaces

```ts
export const PLAN_LIMIT_LOW = 10;                                 // planLimits/PlanLimits.tsx
export function tightest(limits: PlanLimit[]): PlanLimit | null;  // the least left; reached first
export function readLastKnown(connection: string): { limits: PlanLimit[]; seenAt: number } | null;
export function writeLastKnown(connection: string, limits: PlanLimit[]): void;
```

## Tests

UI, `app/ui/tests/p10-plan-limits/`: `usage_based_says_no_plan_limit`,
`the_line_shows_the_tightest_limit`, `the_popover_lists_every_window`,
`unknown_fields_say_not_reported_yet` (a missing share, a per-model weekly, a passed reset),
`nearly_used_warns_in_words_and_colour` (9.9 and 10),
`a_reached_limit_names_its_reset`, `reset_times_carry_the_day_when_not_today`,
`the_row_shows_last_known_values`, `refused_storage_shows_not_reported_yet`,
`last_known_is_capped` (16 and 17), `the_line_is_accessible`, `both_themes_have_tokens`.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T28)`.
- [ ] Implementer until green; the budget; `cargo xtask check`; `feat(P10-T28)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
