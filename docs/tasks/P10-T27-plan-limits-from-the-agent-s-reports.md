---
id: P10-T27
title: "Plan limits from the agent's reports"
plan: plan-10-release-1-1
status: todo
depends_on: [P10-T26]
test_commit: null
feat_commit: null
---

# P10-T27: Plan limits from the agent's reports

Lane O, first. Spec: Goal 23; Plan limits, A72 to A75 and A78; P10-S2's rulings. The decoder in
the sidecar: what the agent already sends, turned into `planAccess` and `planLimits`, never a
request of its own.

## Files

- Modify: `sidecar/src/claude/planLimits.ts`
- Tests: new `sidecar/tests/plan-limits.test.ts` over `fixtures/release-1-1/limits/`, new
  `app/src-tauri/tests/plan_limits_end_to_end.rs`; deletes `sidecar/tests/stubs-10-o.test.ts`
- Changelog: `changelog.d/plan-limits-core.added.md`

## Behaviour

- **`planLimitEvents(m)`**: a `rate_limit_event` gives one `planLimits` with one `PlanLimit` per
  window it names (`rateLimitType`: `five_hour` → `fiveHour`, `seven_day` → `sevenDay`,
  `seven_day_<model>` → `sevenDayModel` with the model's word as `label`, `overage` and
  `seven_day_overage_included` → `overage`, any other → `other` with the agent's word);
  `usedPercent` from `utilization` by P10-S2's scale, clamped to 0..100, null when absent;
  `status` from `status` (`allowed_warning` → `warning`, `rejected` → `reached`); `resetsAt` from
  `resetsAt` (seconds); `seenAt` the sidecar's clock. An `api_retry` with `rate_limit_type` gives
  that window `reached` with `resets_at`. A malformed event gives nothing (no `other` either) and
  never throws.
- **`accessEvent(info, profileKind)`** (A73): `usage` for a connection of kind key, gateway,
  Bedrock or Vertex, or an `apiProvider` other than the first party, or an `apiKeySource` of a
  key or a key helper; `plan` with `plan` the `subscriptionType` when one is reported; `unknown`
  otherwise; null when `info` is not an object.
- Nothing else is read; no request, no timer; the `utilization` text is never shown raw.

## Interfaces

From P10-T26: `planLimitEvents(m)`, `accessEvent(info, profileKind)`, `PlanLimit`.

## Tests

Sidecar, `sidecar/tests/plan-limits.test.ts`: `each_window_is_decoded` (every fixture shape),
`the_scale_is_p10_s2_s` (the ruled scale; 0, the warning share and 100),
`per_model_windows_keep_the_agent_s_word`, `a_retry_on_a_limit_reads_reached`, `malformed_events_give_nothing`,
`access_is_plan_usage_or_unknown` (each connection kind, each provider, each key source, a
subscription type, nothing), `nothing_is_requested` (the session's query object records no call
but `accountInfo`).

Rust, `app/src-tauri/tests/plan_limits_end_to_end.rs`: under a temporary home and the fake model
service sending P10-S2's limit headers, a session's events carry `planLimits` after its first
reply, and the fake service sees exactly the session's own requests.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T27)`.
- [ ] Implementer until green; `cargo xtask check`; `feat(P10-T27)`.
- [ ] Reviewer: spec compliance, the test diff empty, no request added, the gate.
