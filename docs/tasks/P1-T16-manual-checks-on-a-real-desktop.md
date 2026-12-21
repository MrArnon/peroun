---
id: P1-T16
title: "Manual checks on a real desktop"
plan: plan-1-foundation
status: todo
depends_on: [P1-T15]
test_commit: null
feat_commit: null
---

# P1-T16: Manual checks on a real desktop

Checks from P1-T15 that need a person at the desktop or a CI runner. Record results in
`docs/verification/plan-1.md`.

- [ ] Resume: open a session from a repository with hooks, press "Open in terminal"; `claude --resume`
  starts and the repository's hooks run on the first prompt. Also try a session that moved into a
  worktree (expected to need the Plan 2 fix if it reports "No conversation found").
- [ ] Live updates: with the app open, send a prompt in a terminal session; the sidebar updates
  within about a second.
- [ ] Release build: transcript Markdown, tool calls and the terminal render under the content
  security policy.
- [ ] Cold launch to an interactive sidebar, measured over 10 runs (target < 1 s).
- [ ] Windows and Linux runtime: the GitHub CI matrix passes once the repository is published.
