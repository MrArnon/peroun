# 0008: Production license exception for the Agent SDK

- Status: accepted
- Date: 2026-12-22

## Context and problem

[ADR 0004](0004-apache-2-and-license-allowlist.md) limits dependencies to an allowlist, and
[ADR 0007](0007-dev-tooling-license-exceptions.md) allows exceptions only for development tooling.
The chat view drives the user's installed `claude` through the Claude Agent SDK
([ADR 0003](0003-agents-via-sdk-then-acp.md)). The SDK's `package.json` declares the license
`SEE LICENSE IN README.md`: Anthropic's commercial terms, the same terms as Claude Code itself. It
is not an open source license, so it is not on the allowlist.

## Options considered

- **Reimplement the SDK.** Large, and drifts from the agent's protocol; rejected in ADR 0003.
- **Spawn `claude` directly with its stream-JSON protocol.** Possible, but gives up the SDK's
  permission, hook and session handling.
- **Accept one named production exception.** Chosen.

## Decision

- The package `@anthropic-ai/claude-agent-sdk` may be a production dependency of the sidecar. It
  is matched by exact package name, major version `0` and the exact license string
  `SEE LICENSE IN README.md`. A new major version or a changed license string fails the gate until
  this record is updated.
- The list lives in `production_exceptions()` in `xtask/src/licenses.rs` and holds exactly this
  one entry. Any other production dependency stays strictly on the allowlist.
- The SDK's own per-platform optional packages, `@anthropic-ai/claude-agent-sdk-<platform>` at the
  main package's major version, fall under the same exception and may carry either
  `SEE LICENSE IN README.md` or `SEE LICENSE IN LICENSE.md`. The app runs the user's installed
  `claude` through `pathToClaudeCodeExecutable` and does not use the bundled binaries; packaging
  (Plan 7) must exclude them from the app bundle.
- When the app bundles the sidecar's dependencies, the SDK ships under Anthropic's terms. Those
  terms are listed in `THIRD_PARTY_NOTICES.md` at packaging time.
- `cargo xtask check` also fails when the allowlist in xtask, `deny.toml` and CONTRIBUTING.md differ.

## Consequences

- The sidecar can use the SDK without weakening the allowlist for anything else.
- Each use of the exception is listed in the `npm licenses` step output.
- Any further production exception needs a new ADR.
