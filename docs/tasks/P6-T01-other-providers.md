---
id: P6-T01
title: "Other providers"
plan: plan-6-other-providers
status: done
depends_on: [P2-T14, P6-T13]
test_commit: null
feat_commit: fe30c3288f28515454e584cf2ecb38f930bd66b5
---

# P6-T01: Other providers

The umbrella for Plan 6. It is done when P6-T13 is.

- Spec (decided under the owner's delegation): `docs/specs/2026-12-28-other-providers.md`
- Plan, lanes and review focus: `docs/plans/plan-6-other-providers.md`
- Tasks:
  - [P6-S1](P6-S1-other-providers-probe.md) Other providers probe
  - [P6-T02](P6-T02-interfaces-and-room.md) Interfaces and room
  - [P6-T03](P6-T03-agent-connection.md) Agent connection
  - [P6-T04](P6-T04-sessions-and-prompt-turns.md) Sessions and prompt turns
  - [P6-T05](P6-T05-permissions-modes-options-and-sign-in.md) Permissions, modes, options and
    sign-in
  - [P6-T06](P6-T06-listing-and-describing.md) Listing and describing
  - [P6-T07](P6-T07-agent-table-settings-and-consent.md) Agent table, settings and consent
  - [P6-T08](P6-T08-agents-in-the-host.md) Agents in the host
  - [P6-T09](P6-T09-history-from-agents.md) History from agents
  - [P6-T10](P6-T10-choosing-an-agent.md) Choosing an agent
  - [P6-T11](P6-T11-agent-sessions-in-the-chat.md) Agent sessions in the chat
  - [P6-T12](P6-T12-settings-agents.md) Settings → Agents
  - [P6-T13](P6-T13-verification-and-0-9-0.md) Verification and 0.9.0
- Follow-up: [P6-T14](P6-T14-other-providers-follow-up.md) Plan 6b, planned.

## Scope

As the owner set it: a generic ACP backend; per provider, ACP support and its licence and terms
verified first; a `SessionSource` for their history where readable. The spec records how each part
was decided: the client is a bounded second backend in the sidecar (Decisions 1 and 2), agent
programs come from a table on the `PATH`, the core's dialog or a confirmed custom agent and run
only after consent per program (Decisions 6, 9 and 10), history comes through the protocol's own
listing (Decision 27), and a chat with a model through no agent program is not planned
(Decision 7). The fixes from the design review of 2026-12-26 are Decisions 38 to 55 and
the changed Decisions 4, 10, 12, 13, 17 and 19.
