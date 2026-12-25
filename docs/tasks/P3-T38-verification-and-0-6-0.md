---
id: P3-T38
title: "Verification and 0.6.0"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T20, P3-T21, P3-T22, P3-T23, P3-T24, P3-T25, P3-T26, P3-T27, P3-T28, P3-T29, P3-T30, P3-T31, P3-T32, P3-T33, P3-T34, P3-T35, P3-T36, P3-T37]
test_commit: 4473b04d44b5397dbd3dca5ef16372c55b9aa07a
feat_commit: f0b1c986dff648dab4899a0e56310f023853abf4
---

# P3-T38: Verification and 0.6.0

Runs on `main` after every lane of Plan 3c has merged. The browser demo with Playwright is used for
the visual check, as for 0.5.1 (spec decision 28). Tag and push without asking, as the owner said
for each release.

## Files

- Create: `docs/verification/plan-3c.md`, `app/src-tauri/tests/e2e_composer.rs`
- Modify: `app/ui/src/demo/**` (new scenes), `app/ui/tests/demo/**` (their keys),
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`,
  `README.md` (features, and the version in the Linux commands), `CHANGELOG.md`, `changelog.d/**`
  (fragments removed), `docs/tasks/*.md` front matter
- Version 0.6.0 in the files the 0.5.1 release changed: `app/src-tauri/Cargo.toml`,
  `crates/peroun-{cli,git,index,paths,pty,secrets}/Cargo.toml`, `Cargo.lock`,
  `app/src-tauri/tauri.conf.json`, `app/ui/package.json`, `sidecar/package.json`,
  `package-lock.json`
- Screenshots stay outside the repository (for example `/tmp/peroun-3c-shots/`).

## Behaviour

### End to end (`e2e_composer.rs`, every test ignored)

With the built sidecar, the installed agent CLI found by `peroun_paths`, a temporary config folder,
home and scratch repository, and the probe's fake model service
(`app/src-tauri/tests/e2e/fake-model-service.mjs`) reached through a gateway profile, as
`e2e_agent.rs` does; behind a refusing proxy; with `CLAUDE_CODE_TMPDIR` in the scratch too, since
the agent writes image copies and task output there (default `/tmp`); no model is called:

- `image_reaches_the_model_request`: a prompt with one synthetic PNG under 400 KB and 2000 px
  (larger ones the agent re-encodes) through `prompt_with` → the fake service's recorded request
  holds the image block, with the same length and SHA-256, before the prompt's text block; the
  agent's own text blocks around them are skipped by content.
- `mention_text_reaches_the_request`: a prompt with a file attachment → the request text holds
  `@<path>`, and a reminder block holds the file's content (the agent expands mentions).
- `rewind_restores_a_scripted_edit`: the fake service scripts a Write of `alpha.txt`; after the
  turn, `rewind_files` with a granting fake consent → `alpha.txt` is gone again and the consent
  request listed it.
- `fork_resumes_before_the_message`: two turns, then `fork` at the second message → the new
  session's first request ends before the second message's text.
- `background_task_is_stopped`: a scripted Bash with `run_in_background` → a `task` event with
  `running`, then `stop_task` → a `task` event with `stopped` (a `killed` one may come between).

Run with `npm run --workspace sidecar build && cargo build -p peroun-secrets && cargo nextest run
-p peroun --run-ignored only --test e2e_composer`; record each result.

### Demo scenes

New states in `app/ui/src/demo/scenes.ts` (and its helpers), synthetic names only, each reachable
as `demo.html?state=<id>`:

| State | Shows |
| --- | --- |
| `attachments` | A message box with two image chips, a folder chip and a file chip with a long name, a refusal line, and the drop outline |
| `image-preview` | The preview dialog of a 1600×900 image |
| `mention-picker` | The mention picker with folders and files and the "More match" line |
| `queue` | Three queued messages, one being edited, while the agent works; and a paused queue |
| `message-actions` | A user message with chips and its actions menu open; a running session's disabled items |
| `tasks` | The strip and the open panel: a running shell command, a running subagent, a finished and a failed task with a long summary |
| `changes` | The Changes tab: modified, added, renamed, binary, ignored and outside files, a diff with word marks and a visible U+202E mark |
| `session-marks` | Pinned group, an unread row, the row menu open, and the filter menu open |
| `rename-dialog` | The rename dialog |

### Browser checks

On the demo build with Playwright: every new scene plus `chat`, `live`, `attention` and
`settings`, in light and dark, at 1280×800, 900×700 and 1280×1200; the page-scroll assertions of
P3-T18 at each size; in `attachments`, `queue` and `changes` no element sticks out of its box; the
network log of a fresh load shows none of the chunks `ChangesView`, `TasksPanel`, `ImagePreview`
and `SessionMenu`. Findings are fixed in one wave and shot again.

### Manual checks added to P2-T16

A "Composer and sessions (0.6.0)" list, on macOS, Windows and Linux: drop a file and an image from
the system's file manager onto a message box (and onto the second pane's); paste a screenshot;
rewind a real edit (the dialog lists the files, Cancel is the default, Escape cancels); fork and
send the edited message; a queued message goes after the turn; the shell terminal in a session's
folder and its environment; ⌃Tab or Ctrl+Tab, ⌘⇧T or Ctrl+Shift+T, ⌘L or Ctrl+L and ⌃\` or
Ctrl+\` with focus in a chat and in a terminal; Shift+Tab with the setting on and off and with
VoiceOver, Narrator or Orca; the Changes view in a real repository; rename and pin, then restart
Peroun.

### Release

- Gates on merged `main`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`,
  each with its result and duration.
- Bundle table: initial JS and CSS and the five lazy chunks (gzip -9), with the change from 0.5.1;
  initial JS growth within 4.2 KiB.
- Product-name sweep, as in P3-T18.
- `docs/verification/plan-3c.md`, in the shape of `plan-3b.md`: date, machine, commit range, plan
  link; gates, bundle, end to end, browser checks and findings; P3-S2's rulings in short; the
  manual checks added; known limits (at least: the queue and image previews do not survive a
  reload; rewind needs an open, idle session and checkpoints on; diffs compare with the last
  commit, not with the session's start; marks live in this machine's webview storage).
- `CONTEXT.md` gains Attachment, Mention, Queued message, Checkpoint, Rewind, Fork, Changes view,
  Task (background) and Session marks; `docs/architecture.md` the attachment store, the rewind
  consent and the git readers; `README.md`'s features the four groups.
- `cargo xtask changelog 0.6.0`; delete the fragments it lists; version 0.6.0; `cargo xtask
  tasks`; P3-S2 and P3-T19 to P3-T38 done.
- Commits: `docs(P3-T38): Plan 3c verification and manual checks`, then `chore(P3-T38): release
  0.6.0`.
- Push `main`, then `git tag v0.6.0 && git push origin v0.6.0`; watch the release workflow until it
  publishes "Peroun 0.6.0"; then the tap and bucket as `docs/publishing.md` says, and the README's
  download links in a `docs:` commit, pushed.

## Tests

The end-to-end tests and the demo scene keys above; the rest is the checklist.

## Steps

- [ ] Gates on merged `main`; bundle numbers.
- [ ] `e2e_composer.rs` and its run.
- [ ] Demo scenes and their keys.
- [ ] Browser checks at the three sizes, both themes; findings fixed in one wave and shot again.
- [ ] Product-name sweep.
- [ ] `docs/verification/plan-3c.md`; P2-T16 manual checks; `CONTEXT.md`, `docs/architecture.md`,
  `README.md`.
- [ ] Changelog assembled; version 0.6.0; task board updated; the two commits.
- [ ] Push `main`, tag `v0.6.0`, push the tag; release workflow green; tap, bucket and README links.
