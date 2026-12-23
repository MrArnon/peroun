---
id: P1-T15
title: "Cross-platform and real-data verification"
plan: plan-1-foundation
status: done
depends_on: [P1-T14, P1-S2]
test_commit: null
feat_commit: 86ff66d
---

# P1-T15: Cross-platform and real-data verification

- [x] `cargo xtask check` on macOS; `cargo xtask linux`; `cargo xtask windows-check` → PASS.
- [ ] Windows/macOS/Linux runtime: CI matrix once the repo is published (user's choice); until then
  this item stays open in the task file.
- [x] Perf: `cargo nextest run -p peroun-index --release --run-ignored only` → PASS; cold launch to
  interactive sidebar < 1 s (10 runs, release build) on macOS.
- [x] Real data: sidebar shows the current count of `*.jsonl` outside `*/subagents/` (156 today)
  with subagents nested; searching a known file name finds its session; appending in a live CLI
  session updates the list < 1 s.
- [ ] Resume in a repository with user hooks: `claude --resume` starts, the user's SessionStart
  message appears and the user's prompt hook runs on the first prompt.
- [x] `docs/verification/plan-1.md`; final whole-branch review (superpowers:requesting-code-review);
  changelog fragment; `cargo xtask changelog` for `0.1.0`.

## Outcome

See `docs/verification/plan-1.md`. Checks that need a person at the desktop or a CI runner
moved to P1-T16.
