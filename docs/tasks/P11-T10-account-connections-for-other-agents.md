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

Kept for that plan: P13-S1's documentation findings per agent (below), and the design as it
stood before R8: A1 to A5 and the `AccountSpec` struct in the 1.3.0 spec at `b9bd4e05`
(`docs/specs/2027-01-01-release-1-3-0.md`, "Account connections for other agents"), with the
review rules of its amendments (DR-S-C1 to C3 and R5: A1's five rules, `clear_env`,
`fixed_env`, `systems`, one `connection_env` for every call; DR-RR-S-I-N1: delete keeping today's
flow with the disposal per row). The plan file named in the front matter is written when the
owner brings the item back.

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
