---
id: P8-T27
title: "Agent configuration, later"
plan: plan-8c-agent-configuration-later
status: planned
depends_on: [P8-T13]
test_commit: null
feat_commit: null
---

# P8-T27: Agent configuration, later

Placeholder for what Plan 8b leaves. It is detailed into a spec, a plan and tasks with the
writing-plans skill after 0.15.0 ships, when a condition below holds or from what the owner asks
for after using the follow-up.

## Scope

Moved out of Plan 8b, from its spec's
[Not in this plan](../specs/2027-01-03-agent-configuration-follow-up.md#not-in-this-plan), each
with the condition that brings it back:

- Secret-looking environment values other than the agent's key moved into a profile: when the
  agent reads other variables from a helper command as it reads its key, or when the core starts
  the agent itself without the sidecar's pipe.
- An agent whose makers do not document its configuration files (P8-S2's E8 names them): when its
  makers document them.

Left by Plan 8b, from its spec's
[What is left](../specs/2027-01-03-agent-configuration-follow-up.md#what-is-left):

- Other agents' files edited, searched and merged into effective values with their precedence,
  where their makers document the merge.
- A plugin's hooks test-run with the plugin's folder and variables.
- Session samples for the events Peroun's history does not hold.
- Notices for changes that apply at once, if the owner wants them.

Left by the 0.12.0 release checks:

- On Windows, the configuration view's item paths and its folder still carry the `\\?\` prefix
  (overview and plugin rows), as in 0.11.0; the deleted list and other agents' files already
  answer plain paths. Fixing it rewrites many Plan 8 expectations, so it waits for a Windows run
  to check them against.
