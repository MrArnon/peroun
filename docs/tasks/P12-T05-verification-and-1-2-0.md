---
id: P12-T05
title: "Verification and 1.2.0"
plan: plan-12-release-1-2-0
status: done
depends_on: [P12-T02, P12-T03, P12-T04]
test_commit: 54fa72f3db360dbaa5643cb065b3294a8814d202
feat_commit: aa0b13976824b49ca490dacbac950f9d54d4dd2f
---

# P12-T05: Verification and 1.2.0

Runs on `lane/p12-int` after lanes A, B and C have merged. It verifies everything since 1.1.1 in
**one** round and releases it as **1.2.0**, published by 18:00 EET on 2026-12-31. The browser
demo with the test browser driver, headless, is used for the visual checks. Tag and push without
asking, within the release rule.

**The release rule (the owner's, binding).** v1.2.0 is tagged on a remote branch `release/1.2.0`
and the release workflow runs there; it publishes a pre-release. The remote `main`, the tap, the
bucket and the README's download links stay on 1.1.1 until the owner checks and merges; this task
does not push `main` or update them, and never touches another `release/*` branch or tag.
`release/1.2.0` is pushed once, never forced, never deleted. The owner is asked to look once it is
all on `release/1.2.0`.

## Files

- Create: `docs/verification/plan-12.md`, `app/ui/tests/p12-release/**`
- Modify: `app/ui/src/demo/**` and `app/ui/tests/demo/**` (fixes only), `README.md` (a feature
  line for the Settings folds and the shot; not the download links or install versions),
  `docs/images/settings-folds-light.png` (new),
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`,
  `CONTEXT.md` (Settings categories), `CHANGELOG.md`, `changelog.d/**` (fragments removed),
  `docs/tasks/*.md` front matter
- Version 1.2.0 in the files 1.1.1 changed (the Rust manifests, `tauri.conf.json` and the page
  policy control's copy, the UI's and the sidecar's `package.json`, both lock files)
- Review shots stay in `/tmp/peroun-1-2-0-shots/`; only the README's image enters `docs/images/`.

## Browser checks

On the demo build, headless, with the served page policy as a response header: `p12-settings-folds`,
`p12-activity-ticks`, `settings`, `chat` and the 1.1.1 sign-in scenes, in light and dark, at
1280×800, 900×700 and 1280×1200: no page scroll or overflow; the tick visible on the focused and
unfocused items in both themes; the fold chevrons and "Fold all" in the app's look; a fresh `chat`
load fetches no `SettingsView` or `activityMenu`; no request outside the app's origin while the
checks fold, unfold, "Fold all" and tick. Findings fixed in one wave and shot again. The README
shot: `p12-settings-folds`, light, 1280×800, under 300 KB.

## Cross-lane tests

`app/ui/tests/p12-release/`:

- `a_sign_in_in_settings_survives_a_fold_end_to_end`: Settings → Connections → "Sign in…" waiting;
  fold Connections and unfold it: the panel still waits, no cancel was sent (lanes B and C).
- `the_activity_ticks_in_settings_end_to_end`: hide a button from the checklist; Settings and the
  bar agree; the tick follows (lane C over 1.1.1's prefs).

The account and MCP tests of lane A run on the hosted runners of all three systems.

## Manual checks added to P2-T16

A "Release 1.2.0" list on macOS, Windows and Linux: a terminal sign-in signed in elsewhere first
(the tab's program exits within a minute); a code sent in a tab, then "Close" (no echo kept is
the test's matter; the row closes cleanly); two windows pressing "Sign in" on one MCP row (one
tab); the tick in the activity bar's checklist; folding Settings categories and a restart keeping
them; a screen reader announcing a fold toggle's state and the guide's ended line.

## Final review (before the dry run)

Three reviewers, fresh: **UI** (lanes B and C against the spec, accessibility, the budgets),
**core** (lane A, the Review Focus's first three items, clippy, the Windows build), **spec** (the
spec, the plan, the tasks, the record and the README against what was built; product-name sweep).
One wave of fixes; a re-review of what changed.

## Release

- Gates on `lane/p12-int`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`,
  each with result and duration; the hosted runners' results.
- Bundle table: initial JS within 173,610 B and +0 B over 1.1.1's 170,007 B (or the measured
  delta, named); every grown chunk against its budget; no lazy chunk without one. Binary table from
  the published installers (file sizes only; nothing run).
- Product-name sweep over every line added since `8af320bc`.
- `docs/verification/plan-12.md` in `plan-11.md`'s shape: features, tasks, gates, bundle and
  binary, browser checks, cross-lane tests, manual checks, known limits (at least: UI M5; folds
  start unfolded; the hub's queued code copy, its backlog until the tab view attaches, and a
  Windows console repaint of the echoed line), "Final review", "Rulings", "Release", and **the
  owner's steps after the check**: merge `release/1.2.0` into `main` by a fast-forward or a merge
  commit, never a squash or rebase; `mark-latest` then marks v1.2.0; on the owner's word the
  controller applies the ready commit on `post/1.2.0` (tap, bucket, README links at 1.2.0).
- `cargo xtask changelog 1.2.0`; fragments deleted; version 1.2.0; `cargo xtask tasks`; P12-T02 to
  P12-T05 and P12-T01 done.
- Commits on `lane/p12-int`: `test(P12-T05): cross-lane release tests`, `docs(P12-T05): Plan 12
  verification, manual checks and README`, `chore(P12-T05): release 1.2.0`.
- Push: `lane/p12-int:refs/heads/release-dry/1.2.0`, watch the dry run, delete that branch and the
  finished `ci/p12-*` branches by full ref; then `lane/p12-int:refs/heads/release/1.2.0`, tag
  `v1.2.0` ("Peroun 1.2.0"), push the tag; watch until "Peroun 1.2.0" is published as a
  pre-release and `releases/latest` still answers v1.1.1. Watch through the REST API with `curl`,
  unauthenticated, at most one request every 2 minutes; no `gh` on this machine.
- **No macOS runner**: wait until `SHA256SUMS` answers 404, delete the tag and push it again on the
  same commit; never move it, never touch `release/1.2.0`'s history.
- **A fix after the push**: a new commit fast-forwarded, never forced; the tag made again only
  while nothing is published; after publishing, the fix is 1.2.1.

## The latest-release job (as built)

No change to `.github/workflows/latest.yml`. Pushing `release/1.2.0` marks the newest published
release that is an ancestor of `main`: v1.1.1 stays the latest. The owner's merge makes v1.2.0 an
ancestor and the job marks it. The record says what each run marked.

## Steps

- [ ] Gates; bundle and binary tables.
- [ ] Browser checks; one wave of fixes; shots again; the README shot.
- [ ] Cross-lane tests, green, on the hosted runners too.
- [ ] README line and image; `plan-12.md`; P2-T16 list; `CONTEXT.md`.
- [ ] Final review (UI, core, spec), one wave of fixes, re-review.
- [ ] Changelog and version; task statuses; the three commits.
- [ ] Dry run; `release/1.2.0`; tag; workflow; pre-release read back. Report the branch, the tag,
  the release page and the installers to the owner for the check.
