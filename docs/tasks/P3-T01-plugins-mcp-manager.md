---
id: P3-T01
title: "Plugins & MCP manager"
plan: plan-3-plugins-and-mcp
status: done
depends_on: [P2-T14, P3-T12]
test_commit: c959b5084b96b1aae479221db08fd9b66dd805e4
feat_commit: 981f20798f561f38b89900d1f98675212a5fdc9b
---

# P3-T01: Plugins & MCP manager

The umbrella for Plan 3. It is done when P3-T12 is.

- Spec (draft for the owner's review): `docs/specs/2026-12-24-plugins-and-mcp.md`
- Plan, lanes and owner decisions: `docs/plans/plan-3-plugins-and-mcp.md`
- Tasks, all `planned` until the owner approves:
  - [P3-S1](P3-S1-agent-cli-output-shapes.md) Agent CLI output shapes
  - [P3-T02](P3-T02-the-peroun-cli-crate-and-runner.md) The peroun-cli crate and runner
  - [P3-T03](P3-T03-plugin-and-marketplace-parsing.md) Plugin and marketplace parsing
  - [P3-T04](P3-T04-mcp-parsing-and-redaction.md) MCP parsing and redaction
  - [P3-T05](P3-T05-mcp-secrets-in-the-keychain.md) MCP secrets in the keychain
  - [P3-T06](P3-T06-live-mcp-status-and-plugin-reload.md) Live MCP status and plugin reload in
    open sessions
  - [P3-T07](P3-T07-host-commands-for-plugins-and-marketplaces.md) Host commands for plugins and
    marketplaces
  - [P3-T08](P3-T08-host-commands-for-mcp-health-and-sign-in.md) Host commands for MCP, health and
    sign-in
  - [P3-T09](P3-T09-manager-entry-lazy-chunk-and-shared-parts.md) Manager entry, lazy chunk and
    shared parts
  - [P3-T10](P3-T10-plugins-and-marketplaces-panels.md) Plugins and marketplaces panels
  - [P3-T11](P3-T11-mcp-servers-panel.md) MCP servers panel
  - [P3-T12](P3-T12-verification-and-0-5-0.md) Verification and 0.5.0

## Scope

Plan 2d note: the plugins, marketplaces and MCP panels follow the layout of the agent's editor
extension (list with status dot, switch and actions; details view; short add form), with Peroun's
own code and look.

`peroun-cli` crate; marketplaces; installed/available plugins with details and token cost;
install/enable/disable/update/uninstall; MCP list per scope with health badges and refresh interval,
add (JSON form), remove, login in a terminal tab; custom health command; live MCP status from
running sessions.
