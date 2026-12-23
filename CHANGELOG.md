# Changelog

All notable changes to Peroun are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Entries are assembled from
[changelog.d/](changelog.d/) fragments at release.

## [Unreleased]

## [0.3.0] - 2026-12-23

### Added

- Each session shows when it needs you, has finished or has failed: a marker with an icon and a
  label on its tab and in Live sessions, "N need you" in the status bar (click it to show the
  first), and the count of sessions that need you on the dock or taskbar icon where the system
  has a badge.
- While Peroun is in the background, a system notification names the session and says whether it
  needs your input, finished or failed; it never shows what was said. Turn it off in Settings →
  Notifications.
- Keyboard shortcuts: ⌘N / Ctrl+N new session, ⌘K / Ctrl+K search, ⌘\ / Ctrl+\ split,
  ⌘W / Ctrl+W close tab, ⌘1–⌘4 / Ctrl+1–4 focus a pane and ⌘B / Ctrl+B toggle the sidebar.
  They work while you type, and the app menu lists them; ⌘W closes the tab, never the window.
  On Windows and Linux a terminal keeps the other Ctrl keys for its programs, so only Ctrl+1–4
  work there: press the pane's shortcut again to move to its tabs, where the rest work.
- On Windows and Linux, Alt with a menu's underlined letter opens it; on macOS the app menu has
  About Peroun and Services.
- The message box grows with what you type, up to 40 % of the pane, and its toolbar holds a
  permission mode menu and a send button that turns into Stop while the agent works.

### Changed

- The window has an activity bar with Sessions and Settings, a resizable sidebar that
  remembers its width, and a status bar with the focused session's mode and profile.
- Profiles and the theme switch moved to Settings, under Connections and Appearance.
- Live sessions show each session's state as a word beside its dot, and history rows show how
  long ago each session changed and its branch on a second line.
- The chat reads as a centred column: your messages sit in bubbles, the agent's replies use
  Markdown typography, and its reasoning stays behind a collapsed "Thinking" button.
- Tool calls show as compact rows with an icon, a one-line summary and a running, done or failed
  mark, expanding to their input and output; runs of file reads and searches fold into one row
  such as "Read 3 files".
- Diffs show the file path, with line numbers when a whole file is written; permission, question
  and plan cards have a coloured edge and one highlighted main button.
- The chat header shows the repository and leaves out the profile when it uses your own settings.
- The interface uses shared design tokens and built-in icons, and honours reduced motion.
- The New session dialog and the profile form group their fields under headings, explain each
  field, and point out a missing required field next to it when you try to continue.
- Transcripts open as ordinary tabs, several at a time; picking one that is already open
  focuses it.
- Tabs show an icon for their kind, truncate long titles, and mark chats with new activity
  with a dot until you look at them.
- Splitting adds an empty pane next to the focused one that offers to start a session, open a
  recent one or move the current tab in; closing a pane's last tab closes the pane.
- With no sessions open, the window offers to start one or reopen one of the five most recent.

### Fixed

- Hook output no longer shows as raw JSON in the chat: hooks that ran fold into one line you
  can expand, a hook's message for you stays visible, and a failed hook shows a warning.

## [0.2.0] - 2026-12-22

### Added

- Chat with live agent sessions: streaming replies, collapsible tool calls, inline diffs for edits,
  slash command suggestions and an Interrupt button.
- Permission, question and plan cards answered from the chat; prompts blocked by your hooks are
  shown with the hook's reason and can be edited and resent.
- Live sessions in the sidebar with their status, a New session dialog, and "Continue in chat" from
  any past session.
- Up to four panes side by side; tabs, panes and pending cards come back after a window reload.
- Optional git worktree per session, with branch naming rules from your own settings file.
- Connection profiles: use your Claude settings as they are (the default), or an Anthropic API key,
  a gateway, Amazon Bedrock or Google Vertex AI. Keys stay in the system keychain.
- Light and dark themes: the app follows your system theme by default, and a Theme switch in
  the status bar picks System, Light or Dark.

### Changed

- The app opens its session index in the background, so the window is usable at once; a second
  launch focuses the running window.
- Terminals keep keystroke order under load and reattach after a window reload.
- `npm run dev` also builds the agent sidecar and the key helper.

### Security

- A session using a connection profile never sends credentials or provider settings from your own
  environment or settings files to the profile's endpoint, and skips the agent's non-essential
  network traffic (see ADR 0009).
- Tool permissions are never granted unless you choose an allow option; anything unrecognised is
  denied.
- The agent process tree is stopped when a session closes or the app quits.

## [0.1.0] - 2026-12-21

### Added

- One window listing every Claude Code session from every repository, with subagent sessions nested.
- Full-text search across session titles, prompts and file names.
- Readable transcripts with collapsible tool calls; links and images stay inert.
- Resume any session in a built-in terminal.
- Live updates while agents write to their sessions.
