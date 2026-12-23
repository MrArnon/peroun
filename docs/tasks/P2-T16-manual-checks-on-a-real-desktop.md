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

Design pass (0.3.0):

- [ ] Windows and Linux: in a terminal tab, Ctrl+C interrupts the program, Ctrl+W/K/B reach the
  shell, and Ctrl+1–4 move focus to a pane; pressing it again moves to the pane's tabs.
- [ ] Windows and Linux: menu labels show their shortcuts, Alt plus the underlined letter opens a
  menu, and the window has no Edit menu on Windows.
- [ ] Bundled app on each system: the first notification asks for permission once; a session that
  finishes or needs input while Peroun is in the background posts one notification with only its
  title and state; the dock or taskbar badge counts sessions that need you (macOS, Linux).
- [ ] Window focus: switching to another app and back sets and clears the attention marks.
- [ ] macOS: About Peroun shows the version; Services is present.
- [ ] Forced colours (Windows high contrast): focus is visible on the sidebar resize handle.
- [ ] A screen reader announces "N need you" when a session starts waiting.
