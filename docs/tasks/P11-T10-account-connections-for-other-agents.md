---
id: P11-T10
title: "Account connections for other agents"
plan: plan-13-account-connections
status: planned
depends_on: [P11-T09]
test_commit: null
feat_commit: null
---

# P11-T10: Account connections for other agents

Placeholder for Plan 13, release 1.3.0: the owner named a later release on 2026-12-30 and moved it
from 1.2.0 to 1.3.0 on 2026-12-31. It is detailed into a spec, a plan and tasks with the
writing-plans skill after 1.2.0 ships.

## Scope

From Plan 11's spec ([Not in this plan](../specs/2027-01-12-release-1-1-1.md#not-in-this-plan)):
the owner's item 2 asked that adding a subscription account work for any provider, not only the
default agent. Each other agent Peroun runs signs in its own way, keeps its credentials in its own
place and has its own idea of a configuration folder, so:

- a probe per agent, under Plan 11's isolation (temporary homes and configuration folders, the
  keychain and credential store denied, a recording browser opener, never a real sign-in): its
  sign-in commands or protocol methods, where it keeps a sign-in, whether a folder of its own
  isolates it, its status answer;
- then a connection kind per agent that passes the probe, with the same rules as the default
  agent's (its own folder, nothing of the owner's configuration copied, delete signs out first,
  the native sign-in of Plan 11 with its guide where a code is needed);
- the connection form choosing the agent first, then its kinds.

Brought back after 1.2.0 ships, or sooner on the owner's word.
