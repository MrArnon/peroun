---
id: P2-T11
title: "Sessions in the workspace"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: [P2-T10, P2-T05, P2-T03, P2-T12]
test_commit: 79b9069
feat_commit: null
---

# P2-T11: Sessions in the workspace

**Files:**
`app/ui/src/{App.tsx,workspace/{Workspace.tsx,NewSessionDialog.tsx,LiveSessions.tsx,store.ts}}`,
`app/src-tauri/src/commands.rs` (`known_repos`); Tests: `app/ui/tests/workspace/*.test.tsx`.

**Behaviour:** The sidebar gains a "Live" section above the history: one row per live session with
a status dot (starting, ready, running, waiting = needs you, closed) and its title. "New session"
opens a dialog: repository (from `known_repos`: distinct `project_cwd`s of indexed sessions,
newest first, plus "Choose folder…"), permission mode (default = "Use my settings"), profile,
worktree toggle (P2-T12). Transcript view gains "Continue in chat" (resume). Each live session is a
tab; the workspace shows 1–4 panes side by side ("Split" adds a pane, each pane shows one tab).
Closing a tab with a live session asks to close the session. Errors from any command show in an
inline alert in the pane that caused them (no silently swallowed errors). Tabs and panes
survive a UI reload
(restored from `agent_list` and `pty_list`).

**Tests:** `live_section_lists_sessions_with_status`, `new_session_dialog_starts_session`,
`continue_in_chat_resumes`, `split_up_to_four_panes`, `close_tab_confirms_live_session`,
`restore_after_reload`, `command_error_shows_alert`.
