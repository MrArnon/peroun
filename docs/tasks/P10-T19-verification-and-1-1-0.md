---
id: P10-T19
title: "Verification and 1.1.0"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T04, P10-T07, P10-T08, P10-T09, P10-T11, P10-T12, P10-T13, P10-T14, P10-T15, P10-T16, P10-T17, P10-T18, P10-T21, P10-T23, P10-T25, P10-T28]
test_commit: 115391567d37984eab6053ed62e635df530c4e8a
feat_commit: f4ba596fbe4a3d3f46f3c71f87b24967acf94a53
---

# P10-T19: Verification and 1.1.0

Runs on `lane/p10-int` after every lane of Plan 10 has merged and P10-T21's local part is done. It
verifies everything since 1.0.0 in **one** round and releases it as **1.1.0**. The browser demo
with the test browser driver, headless, is used for the visual checks, as for 1.0.0. Tag and push
without asking, as the owner said for each release, within the release rule.

**The release rule (the owner's, binding).** v1.1.0 is tagged on a remote branch `release/1.1.0`
and the release workflow runs there; it publishes a tag off `main` as a pre-release. The remote
`main`, the tap, the bucket and the README's download links stay on 1.0.0 until the owner merges;
this task does not push `main` or update them. Every `release/*` branch is kept: the ruleset
"Protect main and release branches" covers `refs/heads/release/**/*` (no deletion, no force push,
a pull request rule), so `release/1.1.0` is pushed once, never forced, and never deleted. The owner
is asked to look once it is all on `release/1.1.0`.

## Files

- Create: `docs/verification/plan-10.md`, `app/src-tauri/tests/release_1_1_end_to_end.rs`,
  `app/ui/tests/p10-release/**`, `.github/workflows/latest.yml`, `xtask/src/mark_latest.rs`,
  `xtask/tests/mark_latest.rs`
- Modify: `xtask/tests/release_workflow.rs` (the `latest.yml` test), `xtask/src/main.rs` (the
  `mark-latest` command), `.github/workflows/release.yml` (the dispatch step),
  `app/ui/src/demo/**` (Plan 10's scenes and the mocked core's answers for the new commands), `app/ui/tests/demo/**`,
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`,
  `docs/publishing.md` (P10-T21's CI branch step; the "mark latest" hand step gone),
  `README.md` (features, screenshots and their alt texts; not the download links or the versions
  in the install commands), `docs/images/**`, `CHANGELOG.md`, `changelog.d/**` (fragments removed),
  `docs/tasks/*.md` front matter
- Version 1.1.0 in the files the previous release changed
- Screenshots for review stay outside the repository (`/tmp/peroun-1-1-shots/`); only the README's
  images enter `docs/images/`.

## Demo scenes

New states in `app/ui/src/demo/scenes.ts`, synthetic names served by the demo's mocked core, each
reachable as `demo.html?state=<id>`:

| State | Shows |
| --- | --- |
| `p10-plan-card` | A plan card with typed feedback and "Send and keep planning" |
| `p10-plugins-marker` | The marker's tooltip naming a server, the MCP tab's problem rows with a plugin's server |
| `p10-terminal-moved` | A terminal tab just moved to the second pane, its prompt and colours shown |
| `p10-diff-wide` | Changes with an untracked file whose longest line is wider than the pane |
| `p10-stage` | Changes, "Not staged", row and hunk actions, a running step's "Stop" |
| `p10-commit` | The commit box, the branch menu open, "↑2 ↓1", a hook failure with its output |
| `p10-terminal-drop` | A terminal after a drop of two quoted paths |
| `p10-file-actions` | The tree's menu with the new items, a name field with its error line |
| `p10-sign-in` | Settings → Agents with each state, and a start card with "Sign in in a terminal" |
| `p10-tools-unfolded` | A turn with "Fold all tool details" and its rows open |
| `p10-four-panes` | Four panes at 900×700, each message box's row in one line |
| `p10-links` | A reply with a labelled link, a bare `file://` URL and a name with `..` |
| `p10-other-folders` | The session list with known folders and a collapsed "Other folders" |
| `p10-plan-limits` | A chat with a nearly used limit beside one with its weekly limit reached, the popover open; `&view=connections`: Settings → Connections with the last values and "Usage-based: no plan limit" |
| `p10-account-sign-in` | Settings → Connections: the routed line with "Add a subscription account", an account marked "Default", "Make default", a sign-in panel waiting with "Copy" and "Open again"; `&view=first-run`: the first-run card with its choices |
| `p10-terminal-notify` | A terminal tab marked "Needs you" and the status bar's count; `&view=settings`: Settings → Notifications with the switch's review of the two hook entries |

## Browser checks

On the demo build with the test browser driver, headless, served with the framework's served page
policy as a response header (`target/served-policy.txt`, as Plan 9 did): every Plan 10 scene, plus
`chat`, `settings` and `editor`, in light and dark, at 1280×800, 900×700 and 1280×1200; the page
scroll and no-overflow checks of the earlier rounds; no control in the browser's own look; in
`p10-diff-wide` every line box as wide as the widest, at each size, and the figure at the left; in
`p10-terminal-moved` the moved terminal's first row holds the prompt and its first cell the theme's
background (P10-S1 E6's method); in `p10-four-panes` each message box's toolbar one row, and at chat
widths of 180, 240 and 300 px; the marker's tooltip names the server; a fresh load of the `chat`
scene fetches none of `SourceControl`, `FileActions`, `mcpRecheck`; with each scene open, and while
the checks press the new buttons (a stage, a commit, a branch switch, Stop, a drop, a sign-in, an
unfold, a link click; for the last three scenes, in both views, the popover, "Sign in…" and the
switch), the log shows no request outside the app's origin. Findings are fixed in one wave and shot
again.

## Cross-lane tests

In `app/src-tauri/tests/release_1_1_end_to_end.rs`, with temporary folders, repositories and homes:

- `a_discard_uses_the_system_trash_end_to_end` (gated by `PEROUN_SYSTEM_TRASH_TESTS=1`, so on the
  hosted runners and in the Linux container): lane A's discard through lane C's `SystemTrash` and
  P10-T02's consent with a fake answer; the file is in the system's Trash and the work tree is
  restored.
- `commit_and_push_with_a_failing_hook_end_to_end`: a commit, a failing `pre-push` named in the
  answer, then a passing push to a local bare remote; the counts read 0 and 0.
- `a_link_outside_the_session_in_a_known_folder_opens_end_to_end`: lane K's resolver over a second
  known folder, then `open_path` through the remembered path.
- `sign_out_through_the_sidecar_end_to_end` and `stage_a_hunk_by_its_shown_id_end_to_end` (A48).
- On the hosted Windows runner, `windows_commit_with_a_hook_end_to_end`.

In `app/ui/tests/p10-release/`: `a_move_retargets_an_open_editor_end_to_end` (lane D's rename with
lane C's answer shape, the store's retarget, an unsaved editor keeping its text);
`a_tree_drag_onto_a_terminal_inserts_end_to_end` (lane D's drag over lane E's registered terminal).

## Manual checks added to P2-T16

A "Release 1.1" list, on macOS, Windows and Linux, from P10-S1 E9 and the lanes' reports.

## The latest-release job (Goal 18)

`.github/workflows/latest.yml` (spec, Amendments from the design review, A42, A43, A53): triggers
`push` to `main` and to `release/**`, and `workflow_dispatch`; no permission at the top and
`contents: write` on its one job `mark-latest`; actions pinned by commit, checkout with
`fetch-depth: 0`, `persist-credentials: false`, then `git fetch --no-tags origin main` and the tags;
a `concurrency` group. Because a release published with the workflow's own token starts no other
workflow, `release.yml`'s publish job ends with `gh workflow run latest.yml --ref main`
(`actions: write` on that job only), which covers a merge that landed while the release was a draft.

The choice lives in a unit the tests run: `cargo xtask mark-latest --releases <file> --latest
<tag|none> --ancestors <file> --changelog-version <v>` reads the releases list (`gh release list
--json tagName,isPrerelease,isDraft`), the current latest's tag and the tags that are ancestors of
`origin/main`, and prints the tag to mark (the newest published pre-release on `main` matching
`^v[0-9]+\.[0-9]+\.[0-9]+$`, compared as numbers, only when newer than the latest) or nothing, and
a warning line for a pre-release whose version equals the changelog's head but is not an ancestor.
The workflow runs it and, when it printed a tag, `gh release edit "<tag>" --prerelease=false
--latest` with the token on that step only.

Tests, in `xtask/tests/mark_latest.rs`: `an_older_merged_prerelease_is_not_marked_over_a_newer_latest`,
`an_equal_version_is_not_marked`, `the_first_latest_is_marked_with_none_yet`,
`versions_compare_as_numbers` (v1.9.0 against v1.10.0), `drafts_are_skipped`,
`tags_off_main_are_skipped`, `a_squash_merged_tag_gets_the_warning`; and in
`xtask/tests/release_workflow.rs`, `latest_job_shape`: the triggers, the permissions, the pinned
actions, the unit's call before the edit, one edit at most, no other `gh` subcommand writing, and
`release.yml`'s dispatch step with `actions: write` on its job only. Pushing `release/1.1.0` marks
v1.0.0 latest; the owner's merge marks v1.1.0; the record says what each run marked.

## Final review (before the dry run)

Five reviewers (security, core, UI, spec, platform) read `lane/p10-int` against the spec and the
plan's Review Focus; one wave of fixes; a re-review of what changed (A45).

## Release

- Gates on `lane/p10-int`: `cargo xtask check`, `cargo xtask linux` (its builds keep line tables
  only, Plan 9's R17, and the 40 GB volume cap from P10-T02) and `cargo xtask windows-check`, each
  with its result and duration; the hosted runners' results for the Windows-only and the
  real-Trash tests.
- Bundle table: initial JS and CSS and every new and grown chunk (gzip -9), with the change from
  1.0.0; initial JS within 173,610 B; no lazy chunk without a budget. Binary table as Plan 9's
  (file sizes only; nothing run).
- Product-name sweep over every line added since 1.0.0.
- README: every feature line checked against the demo (source control, file actions, terminal
  drops and moves, sign-in, the plugins marker, unfolded tool details, file links, other folders);
  stale screenshots taken again headless at 1280×800, each under 300 KB, alt texts updated;
  download links and install versions left on 1.0.0.
- `docs/verification/plan-10.md` in the shape of `plan-9.md`: features, tasks, probe facts, gates,
  bundle and binary, browser checks and findings, cross-lane tests, the manual checks added, the
  bugs with their causes and fixes, known limits (at least: pull fast-forward only;
  hunks the smallest part; a terminal after a page reload starts empty; sign-in state
  "Not checked" for agents that declare no status until a session opens; links outside every known
  folder stay text; hidden sessions are hidden, not deleted), the housekeeping inventory before and
  after (P10-T21), "Final review", "Rulings", "Release" and "Open: maintainer" as in `plan-9.md`,
  and **the owner's steps after the merge**: merge `release/1.1.0` into `main` by a fast-forward or
  a merge commit, never a squash or a rebase (A44), and the `mark-latest` job marks v1.1.0 latest;
  then, on the owner's word, the controller applies the ready commit on `post/1.1.0` (the tap, the
  bucket, the README's download links and install commands at 1.1.0; A46); close or merge the
  dependency pull requests listed.
- `CONTEXT.md` gains Source control step, Hunk id, Parked terminal, Other folders, Sign-in state;
  `docs/architecture.md` the step runner, the Trash, the consent module and the latest-release job.
- `cargo xtask changelog 1.1.0`; the fragments it lists deleted; version 1.1.0; `cargo xtask tasks`;
  P10-S1 to P10-T19, P10-T21 and the umbrella P10-T01 done.
- Commits on `lane/p10-int`: `test(P10-T19): cross-lane release tests and the latest job`,
  `docs(P10-T19): Plan 10 verification, manual checks and README`, `chore(P10-T19): release 1.1.0`.
- Push: `git push origin lane/p10-int:refs/heads/release-dry/1.1.0` and watch the dry run, then
  delete that branch; then P10-T21's remote part; `git push origin
  lane/p10-int:refs/heads/release/1.1.0`; tag `v1.1.0` on that commit and push the tag; watch the
  release workflow until it publishes "Peroun 1.1.0" as a pre-release, not the latest
  (`releases/latest` still answers v1.0.0). Every run is watched through the hosting service's REST
  API with
  `curl`, unauthenticated, **at most one request every 2 minutes** (30 an hour, under the limit of
  60); no step uses `gh` on this machine.
- **No macOS runner** (Plan 9's lesson): if a run's macOS rows are "not acquired by Runner of type
  hosted", wait until `SHA256SUMS` on the release's download URL answers 404 (no release was made),
  then delete the tag and push it again on the same commit; never move the tag to another commit,
  never touch `release/1.1.0`.
- **A fix after the push** (A47): a new commit fast-forwarded to `release/1.1.0`, never forced; the
  tag made again on it only while no release is published (after `SHA256SUMS` answers 404); after
  a published release, the fix is 1.1.1.
- No push of `main` (local or remote), no tap or bucket update, no README link change.

## Tests

The demo scene keys, the cross-lane tests, `xtask/tests/mark_latest.rs` and `latest_job_shape`; the
rest is the checklist.

## Steps

- [ ] Gates; bundle and binary tables.
- [ ] Demo scenes and keys; browser checks with the served policy; one wave of fixes; shots again.
- [ ] The cross-lane tests, green, the gated ones on the hosted runners.
- [ ] The latest-release job and its test.
- [ ] README with its screenshots (links untouched); `plan-10.md` with the housekeeping inventory
  and the owner's steps; P2-T16 list; `CONTEXT.md`, architecture, publishing.
- [ ] Changelog and version; task statuses; the three commits.
- [ ] Final review, one wave of fixes, re-review.
- [ ] Dry run; P10-T21's remote part; `release/1.1.0`; tag; release workflow; pre-release read
  back. Report the branch, the tag, the release page and the installers to the owner.
