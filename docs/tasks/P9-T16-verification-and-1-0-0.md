---
id: P9-T16
title: "Verification and 1.0.0"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T04, P9-T06, P9-T09, P9-T12, P9-T14, P9-T15]
test_commit: 92b03c3c633b441d97e30dd8da6efb7a696eeaee
feat_commit: 632834b0bcb0fc29d8143fc26923068b5a9f6caa
---

# P9-T16: Verification and 1.0.0

Runs on `lane/p9-int` after every lane of Plan 9 has merged; Plan 4b is already in its base (`main`
at `26bf67d5`, merged at `7f82f3f9`, gates recorded at `0715d3f4`). It verifies everything since
0.12.0 in **one** round and releases it as **1.0.0**: it supersedes Plan 4b's release task P4-T37,
whose checks it runs unchanged beside Plan 9's. The browser demo with the test browser driver,
headless, is used for the visual checks, as for 0.11.0. Tag and push without asking, as the owner
said for each release, within the release rule.

**The release rule (the owner's, binding).** P9-T16 tags v1.0.0 on a remote branch `release/1.0.0`
and runs the release workflow there, so installers are built for the owner's manual test. The
remote main, the tap, the bucket and the README's download links stay on 0.12.0 until the owner
merges; P9-T16 does not push main or update them.

## Files

- Create: `docs/verification/plan-9.md`, `app/src-tauri/tests/release_end_to_end.rs`,
  `app/ui/tests/p9-release/**` (below)
- Modify: `.github/workflows/release.yml` (the publish job's pre-release rule and the Windows
  build job's installer check, below), `xtask/tests/release_workflow.rs` (their tests)
- Modify: `docs/verification/plan-4b.md` (its gates are recorded on `main`; its version line becomes
  "released in 1.0.0, not 0.13.0", and its release rows record this round's tag and workflow),
  `app/ui/src/demo/**` (Plan 9's scenes and the mocked core's answers for the new commands),
  `app/ui/tests/demo/**` (their keys), `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`,
  `CONTEXT.md`, `docs/architecture.md`, `README.md` (features, screenshots and their alt texts; not
  the download links or the versions in the install commands), `docs/images/**`, `CHANGELOG.md`,
  `changelog.d/**` (fragments removed), `docs/tasks/*.md` front matter, P4-T37 and P4-T20 (done,
  with this task's commits)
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
| `p9-two-widths` | Two panes of different widths, the same message box height, pills cut in the narrow one, the model menu open in the narrow one |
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
| `p9-html-styles` | An HTML file with inline styles, an outside stylesheet and a script: the inline styles show, nothing loads or runs |

### Browser checks

On the demo build with the test browser driver, headless, **served with the framework's served page
policy as a response header** (the string `page_policy_keeps_inline_styles` reads from the asset
resolver and writes to `target/served-policy.txt` in its gate run, P9-S1 E4, not the config's
`csp`; the server refuses to start without the file): every Plan 4b scene, every Plan 9 scene,
plus `chat`, `settings`
and `editor`, in light and dark, at 1280×800, 900×700 and 1280×1200; the page-scroll assertions of
P3-T18 at each size; P4-T37's no-overflow checks; in every scene P9-T08's `bareControls` finds no
control in the browser's own look; in `p9-two-widths` the two message boxes have equal heights,
each toolbar is one row, also at 320 and 480 px pane widths, and the open model menu is wholly
visible; in `p9-find` the editor's text is visible (its first line's box lies right of the gutter)
and the panel's computed styles use the app's tokens; in `p9-html-styles` the inline styles apply
and the network log shows no request for the outside stylesheet and no script runs; a fresh load
of the `chat` scene without tasks shows none of P4-T37's lazy chunks nor `PaneDividers`, `treeDrag`,
`NoticeSlot`, `openWith`, `TasksPanel`; with each scene open the log shows no request outside the
app's origin, and neither while the check interacts: P4-T37's interactions, then typing `/dra`,
picking a mode in `p9-new-session`, opening a folded edit, a chip in `p9-tasks-bar`, next and
previous in `p9-find`, a divider's keys, the link menu, the test countdown's Cancel. Findings are
fixed in one wave and shot again.

### Cross-lane tests

Plan 4b's `app/src-tauri/tests/follow_up_end_to_end.rs` (on `main`) runs as it is. New, in
`app/src-tauri/tests/release_end_to_end.rs`, with temporary folders and a test repository made with
git:

- `outside_file_opens_end_to_end`: `paths_from_args` of a temporary file, `OutsideLog::record`,
  `take`, then `open_outside_with` and `viewer_text` on the answered id; a second open is refused.
- `nested_repository_diff_end_to_end`: an outer repository holding a nested one; the nested file's
  `file_facts` (lane C) and `files_list_with`'s `repo` flag (lane D) agree on the nested folder, and
  `git_file_diff_full` there counts the change.
- `tree_drop_attaches_end_to_end`: the real `attachment_add_tree_paths` path (`admit_tree_paths`,
  then the attachment store) attaches a file of a known folder to an open session and refuses one
  outside it; and in `app/ui/tests/p9-release/`, lane D's drag over lane A's composer calls
  `attachmentAddTreePaths` with the path, and with Shift inserts the mention at the caret.
- `windows_outside_args_end_to_end` (`#[cfg(windows)]`, hosted runner): an argument list as the
  installer's "Open with" command line passes it opens the file through the log.

### Manual checks added to P2-T16

A "Release 1.0" list, on macOS, Windows and Linux, from P9-S1 E9: a new session in a folder whose
start hooks take seconds (pills at once, a pick applied when the agent answers, a message sent right
after a mode pick running in that mode); slash commands of the owner's plugins; two panes of
different widths with a pill's menu open; the editor's text and find bar in the real app; the tasks
bar with a real subagent and a background shell command; files from the system's file manager
("Open with" → Peroun), from `open -a Peroun <file>` with Peroun closed and running, and a second
launch; after installing, a `.json` and a `.pdf` file's default app unchanged on Windows and Linux;
"Open with…" from a link (the Windows dialog in front and modal); notifications with Peroun behind,
in front with the switch on and off, and the test with the countdown; dividers in a narrow window;
tree drags; nested repositories' marks. Plan 4b's list is retitled "Viewers follow-up (1.0.0)", its
row "About Peroun shows 0.13.0" becomes "About Peroun shows 1.0.0", and its carried rows stay.

### Release

- Gates on `lane/p9-int`: `cargo xtask check`, `cargo xtask linux` and `cargo xtask windows-check`,
  each with its result and duration; the hosted Windows runner's result for the Windows-only tests
  (P4-T37's list, then `windows_args_with_drive_and_unc_paths`,
  `open_with_refuses_programs_and_aliases`, `open_with_dialog_gets_the_parent_and_plain_path` and
  `windows_outside_args_end_to_end`); the gate's two test invocations each with their marker test,
  as P4-T37 says.
- Bundle table: initial JS and CSS and every new and grown chunk (gzip -9), with the change from
  0.12.0; initial JS within Plan 9's cap (173,610 B, P9-S1 M1); the gate reports no lazy chunk
  without a
  budget.
- Binary table as P4-T37 says (the release app binary on macOS arm64 against 0.12.0, file size only,
  never run; `peroun-reader` per target; installers; `app_tree_has_no_parquet` per target).
- Product-name sweep, as in P3-T18, over every line added since 0.12.0.
- README: every feature line checked against the app as the demo shows it (the Plan 4b features and
  Plan 9's: options before the first turn, the tasks bar, folded tool rows, Open with, files from
  outside, resizable panes, tree drags, nested repositories, notifications in front); the
  screenshots that no longer match the app taken again from the demo, headless, at 1280×800:
  `chat-light.png` and `chat-dark.png` (the `chat` scene with the file tree open and the tasks bar),
  `model-menu-light.png` (the `model-menu` scene), and a new `viewer-light.png` (a table or the PDF
  outline), each under 300 KB; their alt texts updated. The download links and the versions in the
  install commands stay on 0.12.0 (the release rule).
- `docs/verification/plan-4b.md`: its version line says released in 1.0.0, not 0.13.0, and its
  release rows record this round's tag and workflow. `docs/verification/plan-9.md` in the shape of
  `plan-8.md`: date, machine, commit range, plan link; features, tasks, probe facts, gates, bundle,
  binary, browser checks and findings, cross-lane tests, the manual checks added; the bugs with
  their causes and fixes; known limits (at least: a pick before the agent answers applies a few
  seconds later, a message sent meanwhile waits for it, and a refused pick arrives as a notice; a
  message held behind a mode that fails or does not answer comes back unsent, without its images;
  the last known models can be a release old; slash matching ignores descriptions; tool rows start
  folded with no setting; ambient tasks show only in the panel; nested repositories past 16 per tree
  show no marks; files from outside are their own root, at most 20 at once, folders refused; on
  Linux Peroun is listed only under "Open with other application"; "Open with…" is macOS and Windows
  only, the macOS picker lists applications as files, and programs and aliases are refused: on macOS
  and Linux by the executable bit, alias and bundle only, so a script without the executable bit
  opened with a terminal still runs, and on Windows by extension; on macOS no banner shows while
  Peroun is in front, the in-window notice does; the page allows inline styles, as its policy always
  said); and **the owner's steps after the merge**: merge `release/1.0.0` into `main` and push it;
  mark the GitHub release v1.0.0 as the latest and not a pre-release, from the release page's Edit
  (or `gh` on their own machine); update the tap and the bucket as `docs/publishing.md` says; update
  the README's download links and install commands to 1.0.0 in a `docs:` commit.
- `CONTEXT.md` gains Pending option, Tasks bar, Nested repository, File from outside, Tree attach,
  In-window notice; `docs/architecture.md` the outside log, the page policy, the tree attach command
  and the pending options.
- Carried from Plan 4b's merge (P4-T37's Steps), each named in `plan-4b.md`: the owner's
  `real_query_tool_lockdown` run and the early tab drag (P2-T16 rows), the coverage floor's
  exemptions of `peroun-test-tools` and `peroun-reader`, the `windows` feature
  `Win32_System_SystemServices` in `peroun-winproc`, and the reader's standard error read and
  dropped, never copied to the app's (the final review's amendment 6).
- `cargo xtask changelog 1.0.0`: one `[1.0.0]` section from Plan 4b's and Plan 9's fragments; delete
  the fragments it lists; the version 1.0.0; `cargo xtask tasks`; P4-S2, P4-T21 to P4-T37, P4-T20,
  P9-S1 and P9-T02 to P9-T16 and the umbrella P9-T01 done.
- Commits on `lane/p9-int`: `test(P9-T16): cross-lane release tests`, `docs(P9-T16): Plan 4b and
  Plan 9 verification, manual checks and README`, then `chore(P9-T16): release 1.0.0`.
- Push: `git push origin lane/p9-int:refs/heads/release-dry/1.0.0` and watch the dry run as
  `docs/publishing.md` says, then delete that branch; `git push origin
  lane/p9-int:refs/heads/release/1.0.0`; `git tag v1.0.0` on that commit and `git push origin
  v1.0.0`; watch the release workflow until it publishes "Peroun 1.0.0" with `peroun-reader` inside
  each installer (and as `peroun-reader.exe` in the portable Windows archive), the document types in
  the macOS bundle and the "Open with" hook in the Windows installers, published as a pre-release
  and not the latest by the workflow itself (below), so `releases/latest` and the README's links
  stay on 0.12.0. Every run is watched through the GitHub REST API with `curl`, as
  `docs/publishing.md` says (`actions/runs?branch=…`, the run's `jobs_url`, each job's
  annotations); no step uses `gh` on this machine. The release's `prerelease` and the latest
  release (`curl …/releases/latest` still answers v0.12.0) are read the same way. No push of `main`
  (local or remote), no tap or bucket update, no README link change.

### The release workflow

- **Off-main tags publish as a pre-release.** The publish job checks out with `fetch-depth: 0`, runs
  `git fetch --no-tags origin main`, and when
  `git merge-base --is-ancestor "$GITHUB_SHA" origin/main` fails passes
  `--prerelease --latest=false` to `gh release create` (on GitHub's runner); a tag on `main`
  publishes as before. So a tag on `release/1.0.0` is never the latest, not even for a moment.
- **The Windows installer takes no default.** A step in the build job after the build, Windows rows
  only (so the `release-dry/` dry run runs it too), reads every generated `installer.nsi` under
  `target/<target>/release/nsis/` and `windows/open-with.nsh` (which `installer.nsi` includes by
  absolute path) and fails with `::error::` when one holds `!insertmacro APP_ASSOCIATE` (the
  `FileAssociation.nsh` beside it defines the macro, so the folder is not searched as a whole) or
  writes the default value of a `Software\Classes\.<ext>` key (a `WriteRegStr` to such a key with
  an empty value name; the class's `shell\open\command` default is expected); it fails too when it
  finds no `installer.nsi`.
- `release_workflow_marks_off_main_tags_prerelease` (in `xtask/tests/release_workflow.rs`, beside
  `release_workflow_shape`): the publish job's checkout has `fetch-depth: 0`, a step fetches
  `main` before the create step, the create step runs `merge-base --is-ancestor` and passes
  `--prerelease` and `--latest=false` on its failing branch.
- `release_workflow_checks_the_windows_installer`: the build job has the installer step, gated on
  the Windows runner and not on a tag, naming `APP_ASSOCIATE` and `Software\Classes\.`, after the
  build step.

## Tests

The demo scene keys, the cross-lane tests and the two release workflow tests above; the rest is the
checklist.

## Steps

- [ ] Gates on `lane/p9-int`; bundle and binary tables.
- [ ] Demo scenes and keys; browser checks with the served policy and the interactions; one wave of
  fixes; shots again.
- [ ] The cross-lane tests, green, the Windows one on the hosted runner.
- [ ] README with its screenshots (links untouched); verification documents with the owner's steps;
  P2-T16 lists; `CONTEXT.md`, architecture.
- [ ] Changelog and version; task statuses; the three commits.
- [ ] The two workflow tests and the workflow changes, in the `test(P9-T16)` and `chore(P9-T16)`
  commits; the dry run's Windows installer check green.
- [ ] Dry run, `release/1.0.0`, tag, release workflow, pre-release read back. Report the branch, the
  tag, the release page and the installers to the owner.
