---
id: P10-T27
title: "Plan limits from the agent's reports"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T26]
test_commit: 409550c978d15a0db5d20bcd334622f2a2fd71e8
feat_commit: d28055362856cab6f35fa2decfee66ee1c20c260
---

# P10-T27: Plan limits from the agent's reports

Lane O, first. Spec: Goal 23; Plan limits, A72 to A75 and A78, and its Amendments from P10-S2 (Q1 to
Q5). The decoder in the sidecar: what the agent already sends, turned into `planAccess` and
`planLimits`, never a request of its own.

## Files

- Modify: `sidecar/src/claude/planLimits.ts`
- Tests: new `sidecar/tests/plan-limits.test.ts` over `fixtures/release-1-1/limits/`, new
  `app/src-tauri/tests/plan_limits_end_to_end.rs`; `app/src-tauri/tests/e2e/fake-model-service.mjs`
  gains `FAKE_MODEL_HEADERS` (Q1: a JSON file holding one set of `limits/headers.json`, its
  headers added to every `/v1/messages` answer, a set with `http: 429` answering 429 with its
  `body`); deletes `sidecar/tests/stubs-10-o.test.ts`
- Changelog: `changelog.d/plan-limits-core.added.md`

## Behaviour

- **`planLimitEvents(m)`** (Q2 to Q4): a `rate_limit_event` gives one `planLimits` with one
  `PlanLimit` per entry of `rate_limit_info.unifiedWindows` (`five_hour` → `fiveHour`,
  `seven_day` → `sevenDay`, `seven_day_<model>` → `sevenDayModel` with the model's word as
  `label`, `seven_day_overage_included` → `overage` with that word as `label`, any other →
  `other` with the agent's word), plus the top level's window (`rateLimitType`, `status`,
  `resetsAt`, `utilization` when sent) when `unifiedWindows` lacks it or is absent, plus the
  account's extra usage (`overage`, `label` null, from `overageStatus` and `overageResetsAt`,
  `usedPercent` null) only while `isUsingOverage` or `overageInUse` is true or `overageStatus` is
  `allowed_warning`. `usedPercent` = round(`utilization` × 100), the scale a share of 1, clamped
  to 0..100, null when absent; `status` from `status` (`allowed_warning` → `warning`, `rejected`
  → `reached`); `resetsAt` from `resetsAt` (seconds); `seenAt` the sidecar's clock. An `api_retry`
  with a `usage_limit` gives its `rate_limit_type`'s window (none: `other`, label null) `reached`
  with `resets_at`. A malformed event or entry gives nothing for it (no `other` either) and never
  throws.
- **`accessEvent(info, profileKind)`** (Q5, in this order): `usage` for a connection of kind
  key, gateway, Bedrock or Vertex, an `apiProvider` other than `firstParty`, an `apiKeySource`
  other than `none`, or a `tokenSource` of `apiKeyHelper` or `ANTHROPIC_AUTH_TOKEN`; `plan`, with
  `plan` the `subscriptionType` as reported (null when absent), for a `subscriptionType` or a
  `tokenSource` of `CLAUDE_CODE_OAUTH_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR`,
  `claude.ai` or `CCR_OAUTH_TOKEN_FILE`; `unknown` otherwise; null when `info` is not an object.
- Nothing else is read; no request, no timer; the `utilization` text is never shown raw.

## Interfaces

From P10-T26: `planLimitEvents(m)`, `accessEvent(info, profileKind)`, `PlanLimit`.

## Tests

Sidecar, `sidecar/tests/plan-limits.test.ts`: `each_window_is_decoded` (every fixture shape),
`the_scale_is_p10_s2_s` (a share of 1: 0, 0.92 → 92, 1 → 100, 1.2 → 100),
`per_model_windows_keep_the_agent_s_word` (the claimed `seven_day_sonnet` with no share),
`a_retry_on_a_limit_reads_reached` (`retry.json`; a `rejected` event too), `malformed_events_give_nothing`,
`access_is_plan_usage_or_unknown` (each connection kind and every case of
`limits/account-info.json`), `nothing_is_requested` (the session's query object records no call
but `accountInfo`).

Rust, `app/src-tauri/tests/plan_limits_end_to_end.rs`: under a temporary home, a made-up
`CLAUDE_CODE_OAUTH_TOKEN` on the inherited connection (never a key: a key gets no events, Q1)
and the fake model service
sending `limits/headers.json`'s `first` set, a session's events carry `planLimits` after its
first reply, and the fake service sees exactly the session's own requests.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T27)`.
- [ ] Implementer until green; `cargo xtask check`; `feat(P10-T27)`.
- [ ] Reviewer: spec compliance, the test diff empty, no request added, the gate.
