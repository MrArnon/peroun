---
id: P13-T11
title: "Verification and 1.3.0"
plan: plan-13-release-1-3-0
status: done
depends_on: [P13-T03, P13-T04, P13-T05, P13-T06, P13-T07, P13-T08, P13-T09, P13-T10]
test_commit: b9bbb3c84b7a7801ac1a218403d3213665fdfa61
feat_commit: 3eb7f122de1a0aef97f6c8178032756d6e125cad
---

# P13-T11: Verification and 1.3.0

Runs on `lane/p13-int` after lanes A to H have merged. It verifies everything since 1.2.0 in
**one** round and releases it as **1.3.0**. The browser demo with the test browser driver,
headless, is used for the visual checks. Tag and push without asking, within the release rule.

**The release rule (the owner's, binding).** v1.3.0 is tagged on a remote branch `release/1.3.0`
and the release workflow runs there; it publishes a pre-release. The remote `main`, the tap, the
bucket and the README's download links stay on 1.2.0 until the owner checks and merges; this task
does not push `main` or update them, and never touches another `release/*` branch or tag.
`release/1.3.0` is pushed once, never forced, never deleted. The owner is asked to look once it is
all on `release/1.3.0`.

## Files

- Create: `docs/verification/plan-13.md`, `app/ui/tests/p13-release/**`
- Modify: `app/ui/src/demo/**` and `app/ui/tests/demo/**` (fixes only), `README.md` (feature lines
  for keep-awake, the Node guide and the researched features; the Node prerequisite line; not the
  download links or install versions), `docs/images/keep-awake-light.png` (new),
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md` (keep-awake, interrupted
  session, unsent draft), `CHANGELOG.md`, `changelog.d/**` (fragments removed), `docs/tasks/*.md`
  front matter (P11-T10 stays planned for a later plan)
- Version 1.3.0 in the files 1.2.0 changed (the Rust manifests, `tauri.conf.json` and the page
  policy control's copy, the UI's and the sidecar's `package.json`, both lock files)
- Review shots stay in `/tmp/peroun-1-3-0-shots/`; only the README's image enters `docs/images/`.

## The bot's pull requests (item 16, the owner's rule R9 of Plan 12)

Lanes D and E merged the two bot branches open at design time (cargo `cargo-97717108d2`, npm
`npm-9b670a06a7`) with their commits. Before the final review: list every open pull request by
the dependency bot (REST API, `curl`,
unauthenticated); merge each into `lane/p13-int` with its commits (no squash), adapt where a gate
fails, and record each by number, title and result. An update that cannot be adapted in the
release's time is held back only by a controller ruling that names it and the release it moves to.
Each closes when the owner's merge puts its commits on `main`; the record lists them under "The
owner's steps after the check". A pull request opened after the tag waits for 1.3.1.

## Browser checks

On the demo build, headless, with the served page policy as a response header: every `p13-*`
scene, `settings`, `chat` and the 1.2.0 scenes, in light and dark, at 1280×800, 900×700 and
1280×1200: no page scroll or overflow; the indicator, the Node panel, the quit dialog, the
interrupted line, the limit notice and the pencil in the app's look; a fresh `chat` load fetches
no `NodePanel`, `QuitDialog` or `SettingsView`; no request outside the app's origin, including
while the Node panel's "Check again" and Copy buttons are pressed. Findings fixed in one wave and
shot again. The README shot: `p13-keep-awake`, light, 1280×800, under 300 KB.

## Cross-lane tests

`app/ui/tests/p13-release/`:

- `a_queued_continue_keeps_awake_and_guards_quit`: a queued continue (lane G) appears in the
  activity report (lane B) and the quit dialog lists it (lane F).
- `settings_rows_of_four_lanes`: Sessions (first start, folded) unfolds to the rows of B, F and G;
  Notifications to G's sounds.
- `an_interrupted_tab_with_a_draft`: the interrupted line and the restored draft (lane G)
  together; "Resume and continue" keeps the draft and adds nothing (spec Q2: it fills an empty
  box only).
- `the_node_panel_in_settings`: with `missing`, Settings → Agents (unfolded) shows the panel above
  the agents; the connection form still opens.
- `a_late_window_gets_the_url`: a second window's code part for a native login run already
  printing shows the url through `accountSignInUrl` (lane C), and the terminal guide still shows
  its tab's address.

The core tests of lanes A, C and H run on the hosted runners of all three systems.

## Manual checks added to P2-T16

A "Release 1.3.0" list on macOS, Windows and Linux: the computer stays awake through a long turn
with the display allowed to sleep (and kept on with the box off); the hold released after the turn
(`pmset -g assertions`, `powercfg /requests`, `systemd-inhibit --list`); a closed lid still sleeps;
the Node panel on a machine without Node and after installing it ("Check again"); a cask, Scoop
and winget install pulling Node; a `.deb` and `.rpm` install recommending it; quitting with a
working session; a crash (kill the process) and the interrupted line after restart; a continue at
a real reset; a draft after a restart; ⌘⇧J; each sound tick; a late second window's sign-in address;
logging out and shutting down with a working session (never held; on Linux a desktop that closes
windows at logout may be held: recorded as a known limit if so); on Linux, `kill -9`
of Peroun while it holds, then `systemd-inhibit --list` without Peroun; Ctrl+Shift+J on Windows
with the webview's developer tools off and on (the app gets the key when off); "About Peroun
shows 1.3.0" at its end.

## Final review (before the dry run)

Four reviewers, fresh: **UI** (lanes B, C, E, F and G against the spec, accessibility,
budgets), **core** (lanes A, C, D, F, G, H's Rust; the Review Focus; clippy; the Windows build),
**spec** (the spec, the plan, the tasks, the record and the README against what was built;
product-name sweep), **security** (lane D's guard against 60.3.0's reader with hostile files of
its own; the kept sign-in address (memory only, `good_address`); Q2's and C2's no-text rules; the
keep-awake child on Linux). One wave of fixes; a re-review of what changed.

## Release

- Gates on `lane/p13-int`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`,
  each with result and duration; the hosted runners' results.
- Bundle table: initial JS within 173,610 B (the spec's LR4, R15) over 1.2.0's 169,727 B; every
  grown chunk against its budget; no lazy chunk without one. Binary table from the published
  installers (file sizes only; nothing run).
- Product-name sweep over every line added since `ce96ff92`.
- `brew style` on the rendered cask on a machine with Homebrew's gems (PR10).
- `docs/verification/plan-13.md` in `plan-12.md`'s shape, with "Dependency updates" (the bot's
  pull requests, jsdom 31, TypeScript 7, parquet 60.3.0), "Known limits" (at least K3's sleep
  cases, a hung window keeping a terminal session's hold, interrupted records after a logout or
  shutdown reading "stopped unexpectedly" (PR5), Linux desktops that ignore the sound hint (PR6),
  drafts per window, the offline table's
  dates, account connections for other agents moved out by R8), "Rulings", "Release" and the owner's
  steps after the check.
- `cargo xtask changelog 1.3.0`; fragments deleted; version 1.3.0; `cargo xtask tasks`; P13-S1 to
  P13-T11 and P13-T01 done; P11-T10 planned.
- Commits on `lane/p13-int`: `test(P13-T11): cross-lane release tests`, `docs(P13-T11): Plan 13
  verification, manual checks and README`, `chore(P13-T11): release 1.3.0`.
- Push as P12-T05 did: `release-dry/1.3.0`, the dry run watched, that branch and the finished
  `ci/p13-*` branches deleted by full ref; then `release/1.3.0`, tag `v1.3.0` ("Peroun 1.3.0"),
  the tag pushed; watched until published as a pre-release and `releases/latest` still answers
  v1.2.0. `curl`, unauthenticated, at most one request every 2 minutes; no `gh`.
- No macOS runner: wait until `SHA256SUMS` answers 404, delete the tag and push it again on the
  same commit. A fix after publishing is 1.3.1.

## Steps

- [ ] The bot's pull requests merged and adapted; gates; bundle and binary tables.
- [ ] Browser checks; one wave of fixes; shots again; the README shot.
- [ ] Cross-lane tests, green, on the hosted runners too.
- [ ] README lines and image; `plan-13.md`; P2-T16 list; `CONTEXT.md`.
- [ ] Final review (UI, core, spec, security), one wave of fixes, re-review.
- [ ] Changelog and version; task statuses; the three commits.
- [ ] Dry run; `release/1.3.0`; tag; workflow; pre-release read back. Report the branch, the tag,
  the release page, the installers and the bot pull requests to the owner for the check.
