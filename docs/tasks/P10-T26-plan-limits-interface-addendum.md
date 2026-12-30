---
id: P10-T26
title: "Plan limits interface addendum"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02, P10-S2]
test_commit: 6e42d731823e110118ed88595741d56d45bdcbe5
feat_commit: a8f3b809ee20be47bf64d85da546d698c98ac7c8
---

# P10-T26: Plan limits interface addendum

Lane 0, on `lane/p10-int` right after P10-T02 merges there, by the controller's ruling; the running
lanes rebase onto it. Spec: Plan limits (A72 to A79) and its Amendments from P10-S2 (Q1 to Q7). It
is the only change to the files frozen after P10-T02, and it changes them only as listed here.
Behaviour does not change: every stub answers what the app does today.

## Files

Exactly these, and nothing else:

- `sidecar/src/protocol.ts` and `app/ui/src/agent-types.ts` (frozen): `AgentEvent` gains
  `planAccess` and `planLimits`, and the type `PlanLimit`, as the spec's Interfaces give them.
- `sidecar/src/claude/map.ts` (no lane owns it): `mapMessage` sends a `rate_limit_event`, and
  `mapSystem` an `api_retry` that holds a `usage_limit` object (Q4; the agent's retry carries
  `usage_limit: { rate_limit_type?, resets_at }`, never a top-level `rate_limit_type`), to
  `planLimitEvents(m)`; every other message, the agent's `rate_limit` error message and result
  included, maps as today.
- `sidecar/src/claude/backend.ts` (lane I's; one call): in `onReady`'s path, once per session, it
  calls `q.accountInfo()` without awaiting it and emits `accessEvent(info, profileKind)` when that
  answers non-null, ignoring a rejection; nothing waits on it before the first prompt (it
  makes no request and answers once the agent has started, Q5).
  `profileKind` is the session's connection kind from its start parameters (beside P10-T02's
  `configDir`).
- New `sidecar/src/claude/planLimits.ts` (lane O's afterwards), stubs: `planLimitEvents(m)`
  answers `[{ kind: "other", type }]` exactly as `otherEvent` does today; `accessEvent` answers
  `null`.
- New `app/ui/src/chat/planSeen.ts` (real, frozen after this task, first chunk):
  `notePlan(sessionKey, event)` keeps the latest `planAccess` and the latest value of each window
  from `planLimits` per session (at most 16 windows, replaced by window and label);
  `planSeen(sessionKey)`;
  `onPlanSeen(sessionKey, cb)`; `forgetPlan(sessionKey)` when a session closes.
- `app/ui/src/workspace/Workspace.tsx` (frozen): its `onAgentEvent` listener calls `notePlan` for
  the two kinds, beside `noteAuth`.
- `app/ui/src/chat/ChatView.tsx` (frozen): renders `<PlanLimitsSlot sessionKey connection
  place="line" />` in the composer row, just before `<Composer`.
- `app/ui/src/profiles/ProfilesPanel.tsx` (lane N's; one line per row): renders `<PlanLimitsSlot
  connection kind place="row" />` on each connection's row.
- New `app/ui/src/chat/planLimits/PlanLimitsSlot.tsx` (frozen) loading the lazy
  `app/ui/src/chat/planLimits/PlanLimits.tsx` (lane O's; stub renders nothing); the `PlanLimits`
  budget file (3 KiB).
- Tests: new `sidecar/tests/plan-events.test.ts`, `app/ui/tests/interfaces-10/plan-seen.test.ts`;
  lane O's stub tests `sidecar/tests/stubs-10-o.test.ts` and
  `app/ui/tests/interfaces-10/lane-o.test.ts`.

The first chunk grows by at most 320 B (250 B before the controller's ruling R15; `planSeen.ts`,
the listener's call and the slot's import), spent from the reserve P10-S1's P1 made; P10-T26
records its measure here.

## Interfaces

```ts
// sidecar/src/claude/planLimits.ts (stubs)
export function planLimitEvents(m: Record<string, unknown>): AgentEvent[];
export function accessEvent(info: unknown, profileKind: string | null): AgentEvent | null;
// app/ui/src/chat/planSeen.ts
export type PlanState = { access: "plan" | "usage" | "unknown" | null; plan: string | null;
  limits: PlanLimit[] };
export function notePlan(sessionKey: string, event: AgentEvent): void;
export function planSeen(sessionKey: string): PlanState;
export function onPlanSeen(sessionKey: string, cb: () => void): () => void;
export function forgetPlan(sessionKey: string): void;
// app/ui/src/chat/planLimits/PlanLimitsSlot.tsx
export function PlanLimitsSlot(props: { sessionKey?: string; connection: string;
  kind?: string; place: "line" | "row" }): JSX.Element | null;
```

## Tests

- `plan_events_are_typed` (both kinds decode in the page's and the sidecar's types).
- `limit_messages_reach_the_decoder` (a `rate_limit_event` and an `api_retry` with a
  `usage_limit`, from `fixtures/release-1-1/limits/events.json` and `retry.json`, go to
  `planLimitEvents`; an `api_retry` without one, `retry.json`'s `connectionRefused`, maps as
  today).
- `account_info_never_holds_the_first_prompt` (an `accountInfo()` that never answers: the first
  prompt is sent and answered).
- `plan_seen_keeps_the_latest_per_session` (per window, capped at 16, forgotten on close).
- `the_plan_slot_is_lazy` (the first chunk imports no `PlanLimits` code).

## Steps

- [ ] Test author: the tests above; they fail; `test(P10-T26)`.
- [ ] Implementer until green; measure the first chunk; `cargo xtask check`; `feat(P10-T26)`.
- [ ] The controller rebases the running lanes onto it; lanes I and N keep the lines it adds.

## Record

- **First chunk.** By the gate's measure (`xtask::budget`'s encoder, `flate2` best): 167,494 B at
  `53ddd4bc`, 167,772 B with this task, so +278 B; 167,805 B (+311 B) once the lazy `PlanLimits`
  reads `planSeen` and `onPlanSeen` (they are tree-shaken while the stub reads nothing). The
  controller's ruling R15 sets this task's allowance to 320 B (was 250 B), from the reserve. After
  the fix round (one event's duplicate windows, empty listener sets removed): 167,773 B, +279 B;
  chunk-name hashes move each figure by a few bytes. The lazy `PlanLimits` chunk holds the stub
  only.
- **Connection kind.** The start parameters carry no connection kind yet, so `profileKind` reads
  an optional `profileKind` start parameter and is `null` without one.
- **Keyless isolation** (controller's ruling R4): `isolated_agent_env_with(root,
  IsolationOptions { key: false })` in `peroun-test-tools` answers `isolated_agent_env(root)`
  without the key variables; `peroun-test-tools` is a dev-dependency of the app crate.
