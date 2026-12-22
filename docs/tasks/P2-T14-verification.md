---
id: P2-T14
title: "Verification"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: [P2-T11, P2-T12, P2-T13, P2-S1, P2-T04]
test_commit: null
feat_commit: null
---

# P2-T14: Verification

- [ ] `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check` pass.
- [ ] P2-S1 passes on this machine.
- [ ] Manual: two live sessions side by side in different repos; one in a new worktree; a
  permission card, a question card and a plan card answered from the UI; the user's own prompt hook
  blocks a prompt and the UI shows it; interrupt; a UI reload restores tabs; after quit and
  relaunch, past sessions are listed and can be continued in chat.
- [ ] `docs/verification/plan-2.md`; final whole-branch review; changelog fragments; version 0.2.0.
