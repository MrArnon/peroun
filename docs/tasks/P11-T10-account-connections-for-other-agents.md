---
id: P11-T10
title: "Account connections for other agents"
plan: plan-14-release-1-3-1
status: todo
depends_on: [P14-S1, P14-T07]
test_commit: null
feat_commit: null
---

# P11-T10: Account connections for other agents

Brought back into Plan 14 (1.3.1) by the owner's ruling R1 of 2027-01-02, which approved the
installs the probe needed. P14-S1 ran the seven rows at run time
([spike S17](../spikes/s17-release-1-3-1-probe.md)): `codex-acp` (with its companion `codex`)
and `kimi` pass every rule on Linux and macOS; the other five do not. The design is the 1.3.1
spec's A1 to A8 (`docs/specs/2027-01-02-release-1-3-1.md`), re-derived from 1.3.0's A1 to A5 at
`b9bd4e05` with its review rules (DR-S-C1 to C3, Plan 13's R5, DR-RR-S-I-N1 with m-4,
DR-RR-F-N-C1, DR-RR-S-I-N4) and Plan 14's R5 (`program`, `fixed_config`). P14-T03 (core) and
P14-T04 (UI) carry it; this task is done when P14-T07 is (the 1.3.1 release).

The documentation findings below are kept as the record of 1.3.0's reading; where S17 differs,
S17 holds.

## Findings kept from P13-S1 (documentation only, not verified at run time)

From the probe's report (spike S16, spec 1.3.0 amendment PR1). No row passed A1 in 1.3.0.

| Row | Folder variable | Credential with the store available | Forcing variable |
| --- | --- | --- | --- |
| `codex-acp` | `CODEX_HOME` | `cli_auth_credentials_store` in its config: file, keyring or auto | none; a config key |
| `gemini` | `GEMINI_CLI_HOME` | the OS keychain | `GEMINI_FORCE_FILE_STORAGE=true` (source only) |
| `copilot` | `COPILOT_HOME` or `--config-dir` | the OS keychain, not keyed by folder | none; a config key |
| `opencode` | none (XDG folders; `OPENCODE_DB` moves the database only) | a file | not needed |
| `qwen` | `QWEN_HOME` | a file in the folder | `QWEN_CODE_FORCE_FILE_STORAGE=true` for MCP tokens |
| `vibe-acp` | `VIBE_HOME` | the OS keychain, else `.env` in the folder | none documented |
| `kimi` | `KIMI_CODE_HOME` | files in `credentials/` (0700, files 0600) | not needed |

- Order of fit: `kimi`, `qwen`, then `gemini` and `codex-acp` (each needs its forcing confirmed
  at run time), then `copilot` and `vibe-acp`; `opencode` needs a second variable.
- The `clear_env` candidates, the sign-in, status and sign-out commands per row: the report's
  tables, to be copied into that plan's spec.
- Row corrections for `rows.rs` (that plan's): `codex-acp`'s repository moved to a new home
  (Apache-2.0) with a new npm package name; `kimi`'s row matches its successor command-line tool
  (npm, MIT); `copilot` has no public source.

## Scope (as first written)

From Plan 11's spec ([Not in this plan](../specs/2027-01-12-release-1-1-1.md#not-in-this-plan)):
the owner's item 2 asked that adding a subscription account work for any provider, not only the
default agent: a probe per agent under isolation, then a connection kind per agent that passes,
the form choosing the agent first.
