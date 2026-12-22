---
id: P2-T16
title: "Manual checks on a real desktop"
plan: plan-2-chat-and-agents
status: todo
depends_on: [P2-T14]
test_commit: null
feat_commit: null
---

# P2-T16: Manual checks on a real desktop

Run with `npm run dev` from the repository root (it builds the sidecar and the key helper first).

- [ ] Two live sessions side by side in different repositories; one in a new worktree.
- [ ] A permission card, a question card and a plan card answered from the UI.
- [ ] The user's own prompt hook blocks a prompt and the chat shows the blocked prompt.
- [ ] Interrupt a running turn.
- [ ] A UI reload (Cmd+R) restores tabs, panes and pending cards.
- [ ] After quit and relaunch, past sessions are listed and "Continue in chat" resumes them.
- [ ] A profile with a saved key: the first start reads the key through the real keychain
  (`peroun-key`); note whether macOS asks for keychain access on each start and choose "Always
  Allow" once.
- [ ] Release build: chat, cards and diffs render under the content security policy.
