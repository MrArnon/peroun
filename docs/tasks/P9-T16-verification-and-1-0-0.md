---
id: P9-T16
title: "Verification and 1.0.0"
plan: plan-9-release-1-0
status: todo
depends_on: [P9-T04, P9-T06, P9-T09, P9-T12, P9-T14, P9-T15]
test_commit: null
feat_commit: null
---

# P9-T16: Verification and 1.0.0

Runs on the integration branch after every lane of Plan 9 has merged; Plan 4b is already there
(`lane/p4b-int`, built and verified, not tagged). It verifies everything since 0.12.0 in **one**
round and releases it as **1.0.0**: it supersedes Plan 4b's release task P4-T37, whose checks it
runs unchanged beside Plan 9's. The browser demo with the test browser driver, headless, is used for
the visual checks, as for 0.11.0. Tag and push without asking, as the owner said for each release.

## Files

- Create: `docs/verification/plan-9.md`, `app/src-tauri/tests/release_end_to_end.rs` (below)
- Modify: `docs/verification/plan-4b.md` (every **TBD** filled from this round; its version line
  says 1.0.0), `app/ui/src/demo/**` (Plan 9's scenes and the mocked core's answers for the new
  commands), `app/ui/tests/demo/**` (their keys),
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`,
  `README.md`, `docs/images/**`, `CHANGELOG.md`, `changelog.d/**` (fragments removed),
  `docs/tasks/*.md` front matter, `docs/tasks/P4-T37-…` and `P4-T20-…` (done, with this task's
  commits)
- Version 1.0.0 in the files the previous release changed, plus
  `crates/{peroun-reader,peroun-reader-protocol,peroun-test-tools}/Cargo.toml` (Plan 4b's crates)
- Screenshots for review stay outside the repository (`/tmp/peroun-1-0-shots/`); only the README's
  images enter `docs/images/`.

## Behaviour

### Demo scenes

Plan 4b's scenes (P4-T37's table: `review-comments`, `review-diff`, `table-filters`, `table-sql`,
`table-isolated`, `html-files`, `slides-layout`, `notebook-widgets`, `pdf-outline`,
`system-preview`, `pane-drop`) stay as they are. New states in `app/ui/src/demo/scenes.ts`,
synthetic names served by the demo's mocked core, each reachable as `demo.html?state=<id>`:

| State | Shows |
| --- | --- |
| `p9-new-session` | A new session before the agent answered: "Default" mode, the last known models and effort, a pick pending, "Starting the agent…" |
| `p9-slash` | `/dra` typed, the plugin command `demo-tools:draft-notes` listed first |
| `p9-two-widths` | Two panes of different widths, the same message box height, pills cut in the narrow one |
| `p9-context` | The context line at 23 % and a second session at 85 % |
| `p9-tools-folded` | A turn with an edit ("+12 −3"), a write ("40 lines") and a shell call, all folded |
| `p9-tasks-bar` | The tasks bar with a subagent, a shell command and a workflow running and two finished, the panel open |
| `p9-find` | The editor with the find and replace bar open, "2 of 5" |
| `p9-search` | The Search panel with an empty include field |
| `p9-transcript` | A past session's transcript with its two header buttons |
| `p9-new-file` | A new file in a nested repository shown as itself, "Not committed yet" |
| `p9-panes` | Three panes with resized widths, a divider focused |
| `p9-tree-drag` | A tree drag over a message box with "Insert as @mention" (Shift held) |
| `p9-nested` | The tree with two nested repositories, their own marks, one "Not checked" |
| `p9-link-menu` | A chat link's menu with "Open with…" |
| `p9-notify` | Settings → Notifications with the in-front switch, the test counting down, and an in-window notice |

### Browser checks

On the demo build with the test browser driver, headless, **served with the app's page policy as a
response header** (the policy `page_policy_keeps_inline_styles` pins): every Plan 4b scene, every
Plan 9 scene, plus `chat`, `settings` and `editor`, in light and dark, at 1280×800, 900×700 and
1280×1200; the page-scroll assertions of P3-T18 at each size; P4-T37's no-overflow checks; in every
scene `bareControls` (P9-T08's helper) finds no control in the browser's own look; in
`p9-two-widths` the two message boxes have equal heights and each toolbar is one row, also at 320
and 480 px pane widths; in `p9-find` the editor's text is visible (its first line's box lies right
of the gutter) and the panel's computed styles use the app's tokens; the network log of a fresh load
shows none of P4-T37's lazy chunks nor `treeDrag`, `NoticeSlot`, `openWith`, `TasksPanel`; with each
scene open the log shows no request outside the app's origin, and neither while the check interacts:
P4-T37's interactions, then typing `/dra`, picking a mode in `p9-new-session`, opening a folded
edit, a chip in `p9-tasks-bar`, next and previous in `p9-find`, a divider's keys, the link menu, the
test countdown's Cancel. Findings are fixed in one wave and shot again.

### Cross-lane tests

Plan 4b's `app/src-tauri/tests/follow_up_end_to_end.rs` (on the branch) runs as it is. New, in
`app/src-tauri/tests/release_end_to_end.rs`, with temporary folders and a test repository made with
git:

- `outside_file_opens_end_to_end`: `paths_from_args` of a temporary file, `OutsideLog::record`,
  `take`, then `open_outside_with` and `viewer_text` on the answered id; a second open is refused.
- `nested_repository_diff_end_to_end`: an outer repository holding a nested one; the nested file's
  `file_facts` (lane C) and `files_list_with`'s `repo` flag (lane D) agree on the nested folder, and
  `git_file_diff_full` there counts the change.
- `tree_drop_attaches_end_to_end` (Vitest, `app/ui/tests/p9-release/`): lane D's drag over lane A's
  composer attaches through `attachmentAddPaths`, and with Shift inserts the mention at the caret.
- `windows_outside_args_end_to_end` (`#[cfg(windows)]`, hosted runner): an argument list as the
  installer's "Open with" passes it opens the file through the log.

### Manual checks added to P2-T16

A "Release 1.0" list, on macOS, Windows and Linux, from P9-S1 E9: a new session in a folder whose
start hooks take seconds (pills at once, a pick applied when the agent answers); slash commands of
the owner's plugins; two panes of different widths; the editor's text and find bar in the real app;
the tasks bar with a real subagent and a background shell command; files from the system's file
manager ("Open with" → Peroun) and from `open -a Peroun <file>` and a second launch; "Open with…"
from a link; notifications with Peroun behind, in front with the switch on and off, and the test
with the countdown; dividers and tree drags; nested repositories' marks. Plus P4-T37's "Viewers
follow-up" list and its carried rows, unchanged.

### Release

- Gates on the merged branch: `cargo xtask check`, `cargo xtask linux` and `cargo xtask
  windows-check`, each with its result and duration; the hosted Windows runner's result for the
  Windows-only tests (P4-T37's list, then `windows_args_with_drive_and_unc_paths`,
  `open_with_dialog_gets_the_plain_path` and `windows_outside_args_end_to_end`); the gate's two test
  invocations each with their marker test, as P4-T37 says.
- Bundle table: initial JS and CSS and every new and grown chunk (gzip -9), with the change from
  0.12.0; initial JS within Plan 9's cap (no net growth over P9-S1 M1's measure, at most 173,824 B);
  the gate reports no lazy chunk without a budget.
- Binary table as P4-T37 says (the release app binary on macOS arm64 against 0.12.0, file size only,
  never run; `peroun-reader` per target; installers; `app_tree_has_no_parquet` per target).
- Product-name sweep, as in P3-T18, over every line added since 0.12.0.
- README: every feature line checked against the app as the demo shows it (the Plan 4b features and
  Plan 9's: options before the first turn, the tasks bar, folded tool rows, Open with, files from
  outside, resizable panes, tree drags, nested repositories, notifications in front); the version in
  the Linux commands; the screenshots that no longer match the app taken again from the demo,
  headless, at 1280×800: `chat-light.png` and `chat-dark.png` (the `chat` scene with the file tree
  open and the tasks bar), `model-menu-light.png` (the `model-menu` scene), and a new
  `viewer-light.png` (a table or the PDF outline), each under 300 KB; their alt texts updated.
- `docs/verification/plan-4b.md` completed in this round (its version line: released in 1.0.0, not
  0.13.0); `docs/verification/plan-9.md` in the shape of `plan-8.md`: date, machine, commit range,
  plan link; features, tasks, probe facts, gates, bundle, binary, browser checks and findings,
  cross-lane tests, the manual checks added; the bugs with their causes and fixes; known limits (at
  least: a pick before the agent answers applies a few seconds later and a refused one arrives as a
  notice; the last known models can be a release old; slash matching ignores descriptions; tool rows
  start folded with no setting; ambient tasks show only in the panel; nested repositories past 16
  per tree show no marks; files from outside are their own root, at most 20 at once, folders
  refused; "Open with…" is macOS and Windows only, the macOS picker lists applications as files; on
  macOS no banner shows while Peroun is in front, the in-window notice does; the page allows inline
  styles, as its policy always said).
- `CONTEXT.md` gains Pending option, Tasks bar, Nested repository, File from outside, In-window
  notice; `docs/architecture.md` the outside log, the page policy and the pending options.
- Carried from Plan 4b's merge (P4-T37's Steps), each named in `plan-4b.md`: the owner's
  `real_query_tool_lockdown` run and the early tab drag (P2-T16 rows), the coverage floor's
  exemptions of `peroun-test-tools` and `peroun-reader`, the `windows` feature
  `Win32_System_SystemServices` in `peroun-winproc`, the reader's standard error kept as the final
  review ruled.
- `cargo xtask changelog 1.0.0`: one `[1.0.0]` section from Plan 4b's and Plan 9's fragments; delete
  the fragments it lists; the version 1.0.0; `cargo xtask tasks`; P4-S2, P4-T21 to P4-T37, P4-T20,
  P9-S1 and P9-T02 to P9-T16 and the umbrella P9-T01 done.
- Commits: `test(P9-T16): cross-lane release tests`, `docs(P9-T16): Plan 4b and Plan 9 verification,
  manual checks and README`, then `chore(P9-T16): release 1.0.0`.
- Push `main`, then `git tag v1.0.0 && git push origin v1.0.0`; watch the release workflow until it
  publishes "Peroun 1.0.0" with `peroun-reader` inside each installer (and as `peroun-reader.exe` in
  the portable Windows archive) and the document types in each bundle; then the tap and bucket as
  `docs/publishing.md` says, and the README's download links in a `docs:` commit, pushed.

## Tests

The demo scene keys and the cross-lane tests above; the rest is the checklist.

## Steps

- [ ] Gates on the merged branch; bundle and binary tables.
- [ ] Demo scenes and keys; browser checks with the page policy and the interactions; one wave of
  fixes; shots again.
- [ ] The cross-lane tests, green, the Windows one on the hosted runner.
- [ ] README with its screenshots; verification documents; P2-T16 lists; `CONTEXT.md`, architecture.
- [ ] Changelog and version; task statuses; the three commits.
- [ ] Push, tag, release workflow, tap, bucket, README links.
