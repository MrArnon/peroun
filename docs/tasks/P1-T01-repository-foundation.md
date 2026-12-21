---
id: P1-T01
title: "Repository foundation"
plan: plan-1-foundation
status: in-progress
depends_on: []
test_commit: null
feat_commit: null
---

# P1-T01: Repository foundation

**Files:** everything in Part A "Repository organisation" except code, tooling configs and CI:
`README.md`, `LICENSE` (Apache-2.0 text), `NOTICE`, `THIRD_PARTY_NOTICES.md` (placeholder header),
`CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `GOVERNANCE.md`, `AGENTS.md`, `CLAUDE.md`,
`CONTEXT.md`, `CHANGELOG.md`, `changelog.d/README.md`, `docs/{README.md,architecture.md,values.md}`,
`docs/specs/2026-12-21-design.md`, `docs/plans/plan-1-foundation.md`, `docs/tasks/*.md` (all tasks
of this plan + one `planned` stub per later plan), `docs/adr/0001…0006`,
`.github/{ISSUE_TEMPLATE/*,PULL_REQUEST_TEMPLATE.md,CODEOWNERS}`, `.editorconfig`,
`.gitattributes`, `.gitignore`, `brand/README.md`.

**Content rules:**

- `README.md`: one-paragraph pitch, status "pre-alpha, local only", platforms, prerequisites
  (`cargo xtask prereqs`), build/run, docs map, license.
- `CONTRIBUTING.md`: dev setup per OS, `cargo xtask` commands, the blind-test TDD protocol for
  humans and agents, Conventional Commits + DCO, PR checklist, changelog fragments, "never paste
  session transcripts, PHI/PII or secrets into issues, tests or fixtures", license allowlist.
- `SECURITY.md`: private reporting via GitHub Security Advisories once published (until then, the
  maintainer), supported versions (latest 0.x), scope (keychain, agent sidecar, file viewers).
- `GOVERNANCE.md`: single maintainer for now; decisions recorded as ADRs.
- `AGENTS.md`: commands, rules from Global Constraints, blind-test protocol, task-file update rules,
  where things live.
- `CONTEXT.md`: session, subagent transcript, provider, agent backend, connection profile, worktree,
  viewer, task file.
- `docs/values.md`: fast, local-first, never surprising about where data goes, license-clean,
  tests before code.
- ADRs (MADR format): 0001 record decisions; 0002 Tauri 2 + Rust; 0003 Claude via Agent SDK, ACP
  later; 0004 Apache-2.0 and the dependency allowlist; 0005 blind-test TDD; 0006 cargo xtask as
  the single entry point.
- Issue templates warn about sensitive data; PR template has the checklist.
- `.gitattributes`: `* text=auto eol=lf`, binaries marked.

- [ ] `git init -b main ~/Projects/simargl`; write the files; `git commit -s`.
- [ ] Confirm no user hook blocks commits in this repository.
- [ ] Commit `docs/spikes/s1-toolchain.md`.
