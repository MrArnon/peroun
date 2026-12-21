# 0006: `cargo xtask` as the single tooling entry point

- Status: accepted
- Date: 2026-12-21

## Context and problem

The quality gate spans Rust, TypeScript, Markdown, TOML and CI files, and must run the same way on
macOS, Windows and Linux, locally and in CI. `make` and shell scripts are not available or
consistent on Windows.

## Decision

All repository tooling runs through `cargo xtask <command>`, a Rust program in `xtask/`: `check`,
`tasks`, `prereqs`, `hooks`, `changelog`, `linux`, `windows-check`. CI runs exactly
`cargo xtask check`. Git hooks call it too; no hook manager is added.

## Consequences

- One place to change what "passing" means.
- Tooling is itself Rust code with tests.
