---
id: P2-T46
title: "Verification and 0.4.2"
plan: plan-2d-feedback
status: done
depends_on: [P2-T38, P2-T39, P2-T40, P2-T41, P2-T42, P2-T43, P2-T44, P2-T45]
test_commit: null
feat_commit: 5f4b1592d423d17115a046a0064e9a4edc28098e
---

# P2-T46: Verification and 0.4.2

Runs on `main` after Lanes A, B and C have merged (plan, merge order). No screenshots and no
browser use in this release, by the user's rule. Spec: `docs/specs/2026-12-24-feedback-pass.md`.

## Files

- Create: `docs/verification/plan-2d.md`
- Modify: `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `docs/tasks/*.md` front matter
  (through the orchestrator's usual updates), `CHANGELOG.md`, `changelog.d/**` (fragments removed),
  `app/ui/src/demo/**` (synthetic model names only)
- Version 0.4.2 in the files the 0.4.1 release changed: `app/src-tauri/Cargo.toml`,
  `crates/peroun-{git,index,paths,pty,secrets}/Cargo.toml`, `Cargo.lock`,
  `app/src-tauri/tauri.conf.json`, `app/ui/package.json`, `sidecar/package.json`,
  `package-lock.json`. README download links change when the release is published
  (`docs/publishing.md`), not here.

## Steps

- [x] Gates on merged `main`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`.
  Record each result and duration.
- [x] Bundle budget: record the initial JavaScript and CSS sizes (gzip -9) and the lazy chunks,
  with the change from 0.4.0 (167.0 KiB and 7.3 KiB); both stay within 170 KiB and 20 KiB.
- [x] End-to-end probes, after building the sidecar and `peroun-secrets`:
  `cargo nextest run -p peroun --run-ignored only --test e2e_agent -E
  'test(/^gateway_/) | test(=no_model_request_before_first_prompt) |
  test(=values_known_before_first_prompt)'` (no tokens), then
  `cargo nextest run -p peroun --run-ignored only --test e2e_agent -E
  'test(=replies_stream_before_they_complete)'` (a few tokens). Both pass.
- [x] Product-name sweep: `rg -n 'Claude|Opus|Sonnet|Haiku' app/ui/src sidecar/src app/src-tauri/src`.
  Every remaining hit is a comment, an identifier, a file or environment-variable name, or the
  agent's binary name, never text a person sees; replace the demo's model names with synthetic ones.
  List the kinds of hit in the verification document.
- [x] Write `docs/verification/plan-2d.md`, short, in the shape of `plan-2c.md`: date, machine,
  commit range, spec and plan links; the gate table; the bundle table; the streaming root cause in
  two sentences (from P2-T40); the probes run; the manual checks added; known limits (at least: the
  open-time guesses until the agent's first report, "Default (recommended)" when the agent gives no
  resolved model, the context bar absent until the first result and hidden after a model change,
  two groups both labelled "Other sessions" when a folder has that name, two repositories of the
  same folder name still sharing a group).
- [x] Add to `P2-T16` a "Feedback pass (0.4.2)" list for a person on a real desktop: values shown
  before the first prompt in a session using the agent's own settings; streaming text and the
  thinking preview in a long reply; dragging tabs within and across panes and onto an edge, in the
  macOS, Windows and Linux webviews; Alt+Shift+Left and Right with a screen reader announcing the
  move; the context bar after the first reply and gold near the limit; groups collapsed at first
  start; "Other sessions" last.
- [x] Sweep `AGENTS.md` and `CONTEXT.md` for brand and product names (owner decision 2026-12-24).
- [x] `cargo xtask changelog 0.4.2`; delete the fragments it lists.
- [x] Bump the version to 0.4.2 in the files above; `cargo xtask tasks`; P2-T38 to P2-T46 done.
- [x] Commits: `docs(P2-T46): Plan 2d verification and manual checks`, then
  `chore(P2-T46): release 0.4.2`. Never push.

Outcome: all three gates, both probes and the bundle budget pass; the record is
`docs/verification/plan-2d.md`. The demo's model names, two code comments, `AGENTS.md` and
`CONTEXT.md` were swept in a separate `docs(P2-T46)` commit.
