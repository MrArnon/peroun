---
id: P14-S1
title: "The probe: other agents' sign-ins at run time"
plan: plan-14-release-1-3-1
status: done
depends_on: []
test_commit: null
feat_commit: aee86e5866d3b1cb086ca0062ed971e996916409
---

# P14-S1: The probe

From `lane/p14-s1` at `e41ed119` (1.3.0 and its record). It ran the seven rows of
`crates/peroun-agents/src/rows.rs` at run time under the isolation rules and recorded, per row,
the five rules of spec A1 on each system. Rulings R1, R2, R4 and (round 2) R5 of Plan 14; Plan
13's R5 and R18. Result: [spike S17](../spikes/s17-release-1-3-1-probe.md) with synthetic
fixtures in `docs/spikes/s17-fixtures/`; report `/tmp/peroun-briefs/P14-S1-report.md`.

## Rules (binding, R1 and R4)

- Installs only into a temporary prefix under `/tmp` or inside the `peroun-linux` image, each
  run with a throwaway HOME, XDG folders and config folders; never a global install, never the
  owner's home, config, keychain or accounts.
- No sign-in completed, no code typed, no browser opened (recording openers first on PATH,
  `BROWSER` a failing program, no `DISPLAY`), no prompt sent, no Peroun binary run.
- Linux: three modes per row (no store, a Secret Service in the container, the row's forcing).
  macOS: only rows with a file-storage forcing, sandboxed; round 2 (R5) allows the security
  server for TLS and records the keychain files' times and sizes only, never opening them.

## Results

| Row | Linux | macOS | Failing rules |
| --- | --- | --- | --- |
| `codex-acp` (with `codex`) | pass | pass (round 2) | — |
| `kimi` | pass (rule 2's signed-in side from its source) | pass (round 2) | — |
| `gemini` | no pass | no pass | 2, 3 (and 5 on macOS) |
| `copilot` | no pass | not run in round 2 | 1, 2, 4 |
| `opencode` | no pass | not run | 1 |
| `qwen` | no pass | no pass | 2, 3 |
| `vibe-acp` | no pass | not run | 2, 3 |

The final specs (S17 section 6) are the spec's A2 table. Deviations 1 to 8 are mapped in the
spec's "From the probe" amendment.

## Steps

- [x] Installs per row; the Linux runs in three modes; the macOS runs.
- [x] Round 2 under R5 on macOS; `kimi`'s source read for its credential file and signed-in line.
- [x] S17 committed (`625c9e18`, `aee86e58`); the report to the controller.
