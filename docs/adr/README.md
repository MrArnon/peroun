# Architecture decision records

Each record follows [MADR](https://adr.github.io/madr/). Records are never deleted; a later record
supersedes an earlier one and both say so.

| No. | Decision | Status |
| --- | --- | --- |
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0002](0002-tauri-2-and-rust.md) | Tauri 2 with a Rust core | Accepted |
| [0003](0003-agents-via-sdk-then-acp.md) | Drive Claude Code through its Agent SDK; other agents through ACP | Accepted |
| [0004](0004-apache-2-and-license-allowlist.md) | Apache-2.0 and a dependency license allowlist | Accepted |
| [0005](0005-blind-test-tdd.md) | Blind-test TDD | Accepted |
| [0006](0006-cargo-xtask-entry-point.md) | `cargo xtask` as the single tooling entry point | Accepted |
| [0007](0007-dev-tooling-license-exceptions.md) | License exceptions for development tooling | Accepted |
| [0008](0008-agent-sdk-production-exception.md) | Production license exception for the Agent SDK | Accepted |
| [0009](0009-profile-isolation.md) | Isolate connection profiles from the user's credentials | Accepted |
| [0010](0010-file-link-security.md) | File links open documents and reveal everything else | Accepted |
| [0011](0011-git-init-guard.md) | Guard the git repository created for a working folder | Accepted |
| [0012](0012-mcp-secrets-and-consent-in-the-core.md) | MCP secrets live in the keychain, and the core asks before code runs | Accepted |
| [0013](0013-viewer-file-access.md) | The viewer reads files by id, inside a root the core chose | Accepted |
| [0014](0014-editor-writes.md) | The core writes the files the editor saves | Accepted |
| [0015](0015-language-servers.md) | Language servers are the owner's programs, run by a bounded client in the core | Accepted |
| [0016](0016-agent-programs.md) | Other agents' programs | Accepted |
| [0017](0017-windows-process-control.md) | Windows process control | Accepted |
| [0018](0018-agent-configuration-writes.md) | Agent configuration writes | Accepted |
| [0019](0019-git-steps.md) | Git steps | Accepted |
| [0019](0019-file-operations-and-the-trash.md) | File operations and the Trash | Accepted |
