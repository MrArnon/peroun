# Changelog

All notable changes to Peroun are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Entries are assembled from
[changelog.d/](changelog.d/) fragments at release.

## [Unreleased]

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
