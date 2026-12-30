---
id: P11-T09
title: "Verification and 1.1.1"
plan: plan-11-release-1-1-1
status: done
depends_on: [P11-T03, P11-T04, P11-T06, P11-T07, P11-T08]
test_commit: 835e195e8f7fdf96cb961663ab8b67103a6412bc
feat_commit: d6d544e7253c6f46444c04c7d88922a277f0ccf5
---

# P11-T09: Verification and 1.1.1

Runs on `lane/p11-int` after every lane of Plan 11 has merged. It verifies everything since 1.1.0
in **one** round and releases it as **1.1.1**. The browser demo with the test browser driver,
headless, is used for the visual checks, as for 1.1.0. Tag and push without asking, as the owner
said for each release, within the release rule.

**The release rule (the owner's, binding).** v1.1.1 is tagged on a remote branch `release/1.1.1`
and the release workflow runs there; it publishes a tag off `main` as a pre-release. The remote
`main`, the tap, the bucket and the README's download links stay on 1.0.0 until the owner merges;
this task does not push `main` or update them, and never touches `release/1.1.0` or its tag.
Every `release/*` branch is kept: the ruleset "Protect main and release branches" covers
`refs/heads/release/**/*` (no deletion, no force push, a pull request rule), so `release/1.1.1` is
pushed once, never forced, and never deleted. The owner is asked to look once it is all on
`release/1.1.1`.

## Files

- Create: `docs/verification/plan-11.md`, `app/src-tauri/tests/release_1_1_1_end_to_end.rs`,
  `app/ui/tests/p11-release/**`
- Modify: `app/ui/src/demo/**` (Plan 11's scenes and the mocked core's answers for the new
  commands; the `account_sign_in_open` case dropped, spec A4), `app/ui/tests/demo/**`,
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`,
  `CONTEXT.md`, `docs/architecture.md`, `README.md` (features, screenshots and their alt texts; not
  the download links or the versions in the install commands), `docs/images/**`, `CHANGELOG.md`,
  `changelog.d/**` (fragments removed), `docs/tasks/*.md` front matter
- Version 1.1.1 in the files the previous release changed (the 18 Rust manifests, `tauri.conf.json`
  and the page policy control's copy, the UI's and the sidecar's `package.json`, both lock files)
- Screenshots for review stay outside the repository (`/tmp/peroun-1-1-1-shots/`); only the
  README's images enter `docs/images/`.

## Demo scenes

New states in `app/ui/src/demo/scenes.ts`, synthetic names served by the demo's mocked core, each
reachable as `demo.html?state=<id>`:

| State | Shows |
| --- | --- |
| `p11-sign-in-waiting` | The sign-in panel waiting, "Open the page again", the code part folded |
| `p11-sign-in-code` | The code part open: steps, "Paste the code", "Paste", the printed address with "Copy address"; `&view=refused`: the refused-code alert with "Start again" |
| `p11-sign-in-guide` | A sign-in terminal tab with the guide beside it; `&view=no-login`: the `/login` line first |
| `p11-connections` | Settings → Connections: "Use my settings" signed in, a fresh account "Not signed in", the form on "Subscription account (default agent)" with its hint |
| `p11-mcp-sign-in` | The MCP tab's problem rows: "Sign in" on a needs-sign-in server, "Reconnect" on a failed one, no "Not checked yet" |
| `p11-other-folders` | The session list with "Other folders: 3 hidden" and "Show all"; `&view=settings`: the Settings row |
| `p11-first-start` | No agent history: the empty start, the status bar's "0 sessions" alone |
| `p11-activity-menu` | The activity bar's checklist open, two buttons hidden, Settings disabled |

## Browser checks

On the demo build with the test browser driver, headless (its engines as P11-S1 E9 names them,
under `/tmp` or `target/`), served with the framework's served page
policy as a response header (`target/served-policy.txt`): every Plan 11 scene, plus `chat`,
`settings` and the 1.1.0 sign-in scenes, in light and dark, at 1280×800, 900×700 and 1280×1200; the
page scroll and no-overflow checks of the earlier rounds; no control in the browser's own look; the
guide never covers the terminal's input line at 900×700; a fresh load of the `chat` scene fetches
neither `SignInGuide` nor `activityMenu`; with each scene open, and while the checks press the new
buttons (Paste with the clipboard permission granted and refused, Send, Start again, Show all, a
checklist item, Sign in on a row), the log shows no request outside the app's origin. Findings are
fixed in one wave and shot again.

## Cross-lane tests

- `app/src-tauri/tests/release_1_1_1_end_to_end.rs`, with the fake program under the isolation
  helper: `a_sign_in_with_a_pasted_code_end_to_end` (lane A's hidden run waiting at its prompt; the
  code through `account_sign_in_code`; the fake signs in on it; `done` and the status signed in);
  `a_tab_sign_in_with_a_pasted_code_end_to_end` (the same through a sign-in tab's pty);
  on the hosted runners of all three systems.
- `app/ui/tests/p11-release/`: `a_server_sign_in_reconnects_everywhere_end_to_end` (lane C's row,
  login tab and reconnect over the watcher),
  `a_hidden_plugins_button_returns_with_a_problem_end_to_end`
  (lane E's bar over lane C's problem list), `the_guide_starts_the_waiting_session_end_to_end`
  (lane B's guide through the start card's `onSignedIn`).

## Manual checks added to P2-T16

A "Release 1.1.1" list, on macOS, Windows and Linux, from P11-S1 E9 and the lanes' reports: a real
sign-in of the default agent from Settings closing on its own; the code path with a real code; the
guide beside a sign-in terminal; Paste in each system's webview; an MCP server's sign-in from its
row; the activity bar's right click; and, where P11-S1 E3 could not see it, a sign-in whose
credential-store write waits on a system prompt (spec A18).

## The latest-release job (as built in 1.1.0)

No change to `.github/workflows/latest.yml` or `cargo xtask mark-latest`. Pushing `release/1.1.1`
runs `latest.yml`, which marks the newest published pre-release that is an ancestor of `main`:
none is newer than v1.0.0, so v1.0.0 stays the latest and the badge reads 1.0.0. The owner's merge
of `release/1.1.1` into `main` (which carries 1.1.0) makes v1.1.0 and v1.1.1 ancestors; the job
marks v1.1.1 only (the newest), and v1.1.0 stays a pre-release. The record says what each run
marked.

## Final review (before the dry run)

Five reviewers (security, core, UI, platform, spec) read `lane/p11-int` against the spec and the
plan's Review Focus; one wave of fixes; a re-review of what changed.

## Release

- Gates on `lane/p11-int`: `cargo xtask check`, `cargo xtask linux` and `cargo xtask
  windows-check`, each with its result and duration; the hosted runners' results for the account,
  MCP sign-in and Windows-only tests.
- Bundle table: initial JS and CSS and every new and grown chunk (gzip -9), with the change from
  1.1.0; initial JS within 173,610 B; no lazy chunk without a budget. Binary table from the
  published installers (file sizes only; nothing run).
- Product-name sweep over every line added since `5eec7046`.
- README: the feature lines for the sign-in and the activity bar checked against the demo; stale
  screenshots taken again headless at 1280×800, each under 300 KB, alt texts updated; download
  links and install versions left on 1.0.0.
- `docs/verification/plan-11.md` in the shape of `plan-10.md`: features, tasks, probe facts, gates,
  bundle and binary, browser checks and findings, cross-lane tests, the manual checks added, the
  owner's findings with their causes and fixes (item 3's from P11-S1), known limits (at least:
  "Open the page again" makes an earlier page stop working; an agent whose help words change goes
  to the terminal with the guide; a hidden activity bar button's view is reached by its keys), the
  housekeeping after the runs, "Final review", "Rulings", "Release" and "Open: maintainer", and
  **the owner's steps after the merge**: merge `release/1.1.1` into `main` by a fast-forward or a
  merge commit, never a squash or a rebase, and the `mark-latest` job marks v1.1.1 latest; then,
  on the owner's word, the controller applies the ready commit on `post/1.1.1` (the tap, the
  bucket, the README's download links and install commands at 1.1.1).
- `CONTEXT.md` gains Sign-in guide, Sign-in code, Hidden activity buttons; `docs/architecture.md`
  the help-decided sign-in route and the status poll.
- `cargo xtask changelog 1.1.1`; the fragments it lists deleted; version 1.1.1; `cargo xtask
  tasks`; P11-S1 to P11-T09 and the umbrella P11-T01 done.
- Commits on `lane/p11-int`: `test(P11-T09): cross-lane release tests`, `docs(P11-T09): Plan 11
  verification, manual checks and README`, `chore(P11-T09): release 1.1.1`.
- Push: `git push origin lane/p11-int:refs/heads/release-dry/1.1.1` and watch the dry run, then
  delete that branch and every finished `ci/p11-*` branch by its full ref; `git push origin
  lane/p11-int:refs/heads/release/1.1.1`; tag `v1.1.1` ("Peroun 1.1.1") on that commit and push the
  tag; watch the release workflow until it publishes "Peroun 1.1.1" as a pre-release, not the
  latest (`releases/latest` still answers v1.0.0). Every run is watched through the hosting
  service's REST API with `curl`, unauthenticated, **at most one request every 2 minutes**; no step
  uses `gh` on this machine.
- **No macOS runner** (Plan 9's and Plan 10's lesson): if a run's macOS rows are "not acquired by
  Runner of type hosted", wait until `SHA256SUMS` on the release's download URL answers 404, then
  delete the tag and push it again on the same commit; never move the tag to another commit, never
  touch `release/1.1.1`.
- **A fix after the push**: a new commit fast-forwarded to `release/1.1.1`, never forced; the tag
  made again on it only while no release is published; after a published release, the fix is
  1.1.2.
- No push of `main` (local or remote), no tap or bucket update, no README link change, nothing on
  `release/1.1.0` or `v1.1.0`.

## Tests

The demo scene keys and the cross-lane tests; the rest is the checklist.

## Amendments from P11-S1

The spec's Amendments from P11-S1 hold over this file where they differ:

- **P5, P12, P13.** P2-T16's "Release 1.1.1" list is written (P11-S1): it carries the two logins
  at once, the save that waits on a system prompt, Paste in each webview, and a reconnect that
  must open no page. The headless round adds: a second "Sign in…" while one waits shows the first;
  the guide closes when the status reads signed in.

## Steps

- [ ] Gates; bundle and binary tables.
- [ ] Demo scenes and keys; browser checks with the served policy; one wave of fixes; shots again.
- [ ] The cross-lane tests, green, on the hosted runners too.
- [ ] README with its screenshots (links untouched); `plan-11.md` with the owner's steps; P2-T16
  list; `CONTEXT.md`, architecture.
- [ ] Changelog and version; task statuses; the three commits.
- [ ] Final review, one wave of fixes, re-review.
- [ ] Dry run; `release/1.1.1`; tag; release workflow; pre-release read back. Report the branch,
  the tag, the release page and the installers to the owner.
