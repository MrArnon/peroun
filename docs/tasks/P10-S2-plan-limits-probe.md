---
id: P10-S2
title: "Plan limits probe"
plan: plan-10-release-1-1
status: done
depends_on: [P10-S1]
test_commit: e164b95e3aaccde8e3ae32f23cb6cb4e78ae6ff4
feat_commit: 2f0f596e149157978d9ec03f4a1afac9f4d64633
---

# P10-S2: Plan limits probe

Lane 0, after P10-S1, on `lane/p10-design`, while P10-T02 is built; P10-T26 waits for its rulings.
Spec: Goal 23, Plan limits (A72 to A79). It finds what the installed agent program and the agent
library already report about plan limits, so lane O reads only that.

**Files:** `docs/spikes/s14-plan-limits-probe.md`; `fixtures/release-1-1/limits/**` (each file
described in `fixtures/release-1-1/README.md` with the script that made it): the limit events, the
retry messages and the account answers, made synthetic; scratch under `spike/p10/limits/` (ignored)
or `/tmp/peroun-p10/limits/`; with the rulings, the spec's Plan limits section, the plan and the
task files they touch.

## Rules

P10-S1's Rules 1 to 5 hold unchanged: every agent run under P10-S1's isolation (a temporary home
and `CLAUDE_CONFIG_DIR`, the sandbox allowing `localhost` only, the fake model service on
`127.0.0.1`, a made-up key or token), the owner's agent folder unchanged before and after, no
account, keychain or browser reached, nothing installed globally. A made-up subscription token
(`CLAUDE_CODE_OAUTH_TOKEN`) is used only with `ANTHROPIC_BASE_URL` on the fake service and the
sandbox; any request the program tries elsewhere is recorded as refused, never let through.

## Checklist

### L1: the limit events in the stream

The fake model service answers each request with the plan-limit headers the program reads (their
names from the shipped code, values synthetic: a five-hour and a weekly window, a per-model weekly
one, a warning, a rejection). Through the agent library, record: whether a `rate_limit_event`
reaches the stream, under a key and under the made-up token; its fields as sent; the scale of
`utilization` (a share of 1 or a percentage); whether it comes with every reply or only on a
change; one event per window or one for the tightest; and the `api_retry` system message while a
rejected window waits (`rate_limit_type`, `resets_at`).

### L2: the kind of access

`accountInfo()` under a key, a key helper, the made-up token, a gateway address and the Bedrock and
Vertex switches (with made-up regions; no cloud reached): its fields each time, whether it makes a
request (the fake service's log and the sandbox's refusals), and how long it takes. The `init`
message's `apiKeySource` in the same cases.

### L3: anything else that is free and local

`claude auth status --json` signed out and with the made-up token (`subscriptionType`, no
request); whether any command or field gives the windows without a request. The library's
experimental usage method: whether it makes a request (it is not used in 1.1.0, A72; record only).

## Steps

- [x] L1 to L3 under the rules; the fixtures.
- [x] The spike document; the rulings into the spec's Plan limits section, the plan and P10-T26,
  P10-T27 and P10-T28.
- [x] `cargo xtask tasks`, `cargo xtask check --fast`; commit `test(P10-S2): fixtures …` and
  `docs(P10-S2): …`.
