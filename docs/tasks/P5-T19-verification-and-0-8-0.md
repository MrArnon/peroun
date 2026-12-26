---
id: P5-T19
title: "Verification and 0.8.0"
plan: plan-5-editor
status: done
depends_on: [P5-T03, P5-T04, P5-T05, P5-T06, P5-T07, P5-T08, P5-T09, P5-T10, P5-T11, P5-T12, P5-T13, P5-T14, P5-T15, P5-T16, P5-T17, P5-T18]
test_commit: 8fc887729f72ea161a64c88541aa53bc43fbd6fe
feat_commit: 9f5d1538d48826cee6e0fdb27976b87a006fc00e
---

# P5-T19: Verification and 0.8.0

Runs on `main` after every lane of Plan 5 has merged (a language task the cheap rule stopped
counts as merged with its record). The browser demo with the test browser driver, headless, is
used for the visual check, as for 0.7.0 (spec Decision 37). Tag and push without asking, as the
owner said for each release.

## Files

- Create: `docs/verification/plan-5.md`
- Modify: `app/ui/src/demo/**` (new scenes and a mocked core for the editor, file, search, git and
  language commands and events), `app/ui/tests/demo/**` (their keys),
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`,
  `README.md` (features, and the version in the Linux commands), `CHANGELOG.md`, `changelog.d/**`
  (fragments removed), `docs/tasks/*.md` front matter
- Version 0.8.0 in the files the 0.7.0 release changed, plus `crates/peroun-edit/Cargo.toml` and
  `crates/peroun-lsp/Cargo.toml`
- Screenshots stay outside the repository (for example `/tmp/peroun-5-shots/`).

## Behaviour

### Demo scenes

New states in `app/ui/src/demo/scenes.ts`, synthetic names and the `fixtures/editor/**` texts
served by the demo's mocked core, each reachable as `demo.html?state=<id>`:

| State | Shows |
| --- | --- |
| `editor` | `src/beta.ts` in edit mode with syntax colours, a selection, the status strip, and two unsaved lines with the "not saved" mark beside git's added and changed marks |
| `editor-conflict` | The conflict bar over unsaved text, and the compare dialog open |
| `editor-read-only` | A lossy file and a file outside every known folder, each with its line |
| `editor-language` | Diagnostics (an error and a warning), a hover with Markdown, and the completion list open |
| `editor-consent` | The consent bar, and the server item "Indexing 40%" |
| `editor-unsaved` | The close dialog for two files |
| `files` | The Files view with folders, git marks, a dimmed ignored folder and a "not saved" file |
| `quick-open` | The dialog with `bet` typed and five matches |
| `search` | The Search view with toggles, two files of results and the cap line |
| `changes-staged` | The Changes view on "Staged", with counts and a staged diff |
| `language-settings` | Settings → Language servers with one program found, one not found, and two folders |

### Browser checks

On the demo build with the test browser driver, headless: every new scene plus `chat`, `live`,
`settings` and `viewer-code`, in light and dark, at 1280×800, 900×700 and 1280×1200; the page-scroll
assertions of P3-T18 at each size; in `editor`, `files` and `search` no element sticks out of its
box; the network log of a fresh load shows none of `editorLibrary`, `EditorView`, `editorLanguage`,
`ExplorerPanel`, `SearchPanel`, `QuickOpen`, `LanguageSettings`, `UnsavedDialog`, `QueueList`,
`QuestionCard` or `DiffView`; with each new scene open the log shows no request outside the app's
origin; typing in the `editor` scene, a search and a quick open make none either. Findings are fixed
in one wave and shot again.

### Manual checks added to P2-T16

An "Editor (0.8.0)" list, on macOS, Windows and Linux: edit and save a file while an agent edits
another in the same folder; let the agent change the file being edited, with and without unsaved
text; ⌘S, Save All, ⌘W on a dirty tab, closing the window and ⌘Q (Alt+F4) with unsaved text;
composition input (a Japanese input method) and dead keys; menu Undo and Redo; the screen reader
on the editor, the tree and quick open; a save over a file another program holds open (Windows);
a file with CRLF and one with mixed line ends; each installed language server's consent, its
diagnostics, hover, definition into a library file (read-only) and completion; Settings →
Language servers' "Choose program…"; P5-S1's rows.

### Release

- Gates on merged `main`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check` and
  `cargo xtask lsp all` (after `--install all`), each with its result and duration; the CI `lsp`
  job's result.
- Bundle table: initial JS and CSS, the three moved chat parts and `wordDiff`, `EditorView`,
  `editorLibrary`, `editorLanguage`, `editorShared` (all its files), `ExplorerPanel`,
  `UnsavedDialog`, `QuickOpen`, `SearchPanel`, `LanguageSettings` and `ChangesView` (gzip -9), with
  the change from 0.7.0; initial JS at least 1.75 KiB below 0.7.0 after P5-T02's moves and within
  1.5 KiB over the moves' result; the gate reports no lazy chunk without a budget.
- Binary table: the release app binary on macOS arm64 against 0.7.0, with the share of the two
  new crates; the installer sizes on the three systems from the release workflow.
- Languages table: per language row, the pinned server version, the install command, the time to
  the first diagnostic on its sample (macOS and Linux), or the cheap rule's stop and its reason.
- Product-name sweep, as in P3-T18; program names only as commands in code style.
- `docs/verification/plan-5.md`, in the shape of `plan-4.md`: date, machine, commit range, plan
  link; features, tasks, probe facts, gates, bundle, binary, languages, browser checks and
  findings; the manual checks added; known limits (at least: the race of a few system calls
  between a save's last hash check and its rename; files with several hard links not saved on Unix,
  and split by a save on Windows; extended attributes and access lists dropped by a save, and on
  Windows the hidden and system attributes; files with a line over 100,000 characters viewed, not
  edited; a completion's extra edits (auto-imports) not applied; search patterns over bytes with
  ASCII-only case folding; no backups of unsaved text
  and no editor tabs across a restart; undo cleared when a clean editor reloads; a session rewind
  restores files over the owner's saved edits; files in legacy encodings read-only; changes appear
  in the file tree on focus, turn end, save or Refresh; search patterns in git's extended syntax;
  no staging; only diagnostics, hover, definition and completion; language features only for
  editors in known folders; servers' children per P5-S1's E6; Java, Kotlin and Scala, and any
  stopped language, in Plan 5b).
- `CONTEXT.md` gains Edit mode, Base hash, Write rule, Conflict, Unsaved editor, Language row,
  Language server, Consent (language features) and Read-only grant; `docs/architecture.md` the
  write rule, the language client and the new chunks; `README.md`'s features the editor.
- `cargo xtask changelog 0.8.0`; delete the fragments it lists; version 0.8.0; `cargo xtask
  tasks`; P5-S1, P5-T02 to P5-T19 and the umbrella P5-T01 done (or a stopped language task left
  `planned` in Plan 5b, as P5-T14 says).
- Commits: `docs(P5-T19): Plan 5 verification and manual checks`, then `chore(P5-T19): release
  0.8.0`.
- Push `main`, then `git tag v0.8.0 && git push origin v0.8.0`; watch the release workflow until
  it publishes "Peroun 0.8.0"; then the tap and bucket as `docs/publishing.md` says, and the
  README's download links in a `docs:` commit, pushed.

## Tests

The demo scene keys above; the rest is the checklist.

## Steps

- [ ] Gates on merged `main`; bundle, binary and languages tables.
- [ ] Demo scenes and keys; browser checks; one wave of fixes; shots again.
- [ ] Verification document, P2-T16 list, `CONTEXT.md`, architecture, README.
- [ ] Changelog and version; task statuses; the two commits.
- [ ] Push, tag, release workflow, tap, bucket, README links.
