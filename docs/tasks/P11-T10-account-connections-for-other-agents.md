---
id: P11-T10
title: "Account connections for other agents"
plan: plan-14-account-connections
status: planned
depends_on: [P13-S1]
test_commit: null
feat_commit: null
---

# P11-T10: Account connections for other agents

Placeholder for a later plan. Plan 13 (1.3.0) designed it, then moved it out by ruling R8: a
kind needs runtime evidence from a probe that installs and runs each agent's program, and no
program may be installed until the owner names the ones allowed. **Brought back when the owner
names the agent programs that may be installed for the probe.**

Kept for that plan: P13-S1's documentation findings per agent (the folder variable, where the
credential is stored, the `clear_env` candidates, the sign-in, status and sign-out commands), and
the design-review rules recorded in the 1.3.0 spec's amendments (DR-S-C1 to C3 and R5: A1's
five rules, `clear_env`, `fixed_env`, `systems`, one `connection_env` for every call, delete
keeping today's flow with the disposal per row).

## Scope (as first written)

From Plan 11's spec ([Not in this plan](../specs/2027-01-12-release-1-1-1.md#not-in-this-plan)):
the owner's item 2 asked that adding a subscription account work for any provider, not only the
default agent: a probe per agent under isolation, then a connection kind per agent that passes,
the form choosing the agent first.
