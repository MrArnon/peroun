# Plan 12 verification (1.2.0 release)

The browser checks, the cross-lane tests and the lanes' reviews are filled in from
`lane/p12-t05` (made from `lane/p12-int` at `39da5882`); the rows marked "to be filled at
release" come from the final review, the release gates, the dry run, the tag and the release
workflow.

- Date: 2026-12-31, and the release
- Machine: a macOS arm64 machine; Linux in the `cargo xtask linux` container and on the hosted
  runner; the Windows build through `cargo xtask windows-check`, and the Windows-only tests on the
  hosted runners; the demo build in the test browser driver's headless engine, served with the
  framework's served page policy, with no visible browser and no app window
- Commit range: `v1.1.1..v1.2.0`, Plan 12's own commits `git log 8af320bc..v1.2.0`: the design on
  `lane/p12-design` (`df29174e`, the review's fixes `cf454485`), lanes A to C merged into
  `lane/p12-int` (C `754830f4`, B `39da5882`, and A
  `0c773ba352551f7a74bb0aaa5e0903228c4839ca`), the lazy budget list's fix `97407c33`,
  P12-T05's part A on `lane/p12-t05` (to be filled at release: its merge), and the release
  commit (to be filled at release), which the tag `v1.2.0` names
- Plan: [plan-12-release-1-2-0.md](../plans/plan-12-release-1-2-0.md); spec:
  [release 1.2.0](../specs/2026-12-31-release-1-2-0.md); tasks P12-T02 to P12-T05 under the
  umbrella P12-T01
- Version: 1.2.0, on top of 1.1.1, unsigned
- The release rule (the owner's, binding): v1.2.0 is tagged on the remote branch `release/1.2.0`
  and published by the release workflow as a pre-release that is not the latest; the remote
  `main`, the tap, the bucket and the README's download links and install commands stay on 1.1.1
  until the owner checks and merges. `release/1.1.1` and earlier release branches and tags are
  never touched.
- The owner's rule held throughout: the active window stays where it is. No app binary was run,
  no browser window opened and no `open -a` used; checks that need a real window are rows of
  [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md). No real agent program ran; every
  test runs fake agent programs under the isolation helper's temporary home and configuration
  folder, and nothing signs in, opens a browser or reaches the owner's home.

## Features

1.1.1's final review left a short list in the sign-in's core and page; the owner, using 1.1.1,
asked for two features. The spec's fifteen items, in three file-disjoint lanes:

| Group | Tasks | What the user gets |
| --- | --- | --- |
| The sign-in in the core | P12-T02 (lane A) | A code typed into a sign-in tab leaves no copy in the core: its echoed line is dropped before it is kept, and an ended tab is forgotten after 60 s; a tab signed in elsewhere is interrupted only after the drain, two seconds after the status read; one login per connection and one sign-in tab per MCP server and folder, also from two windows; one status run at a time; the drain and the spacing counted from the answer; the encoded copy of a code zeroed after the write; the fail-closed help rule tested |
| The sign-in page | P12-T03 (lane B) | The guide's ended line is always mounted, so a screen reader announces it; a refused "Show all" never comes back stale; after a refused code send the focus goes back to the field; a tab that reaches its prompt after the guide's signed-in read is followed until it ends (at most 12 asks within 60 s); the order of two endings written down |
| A tick in the activity bar's checklist | P12-T04 (lane C) | Each shown button's item carries a tick (✓), a hidden one's none; the labels line up; the disabled Settings item shows its tick; names and `aria-checked` unchanged |
| Settings in folded categories | P12-T04 (lane C) | The eight sections become categories that fold by their headings, as the session list's groups; "Fold all" and "Unfold all"; the folded list kept as `peroun.settingsFolded` and followed by every window; a category opened once stays mounted, so a sign-in or a form in it survives a fold, and one never opened loads nothing |
| The release | P12-T05 | Headless checks of the two new demo scenes, cross-lane tests, the README, this record and 1.2.0 under the release rule |

## Tasks

Blind tests came first for P12-T02 to P12-T04, each from its task file, merged into its lane
before the lane built against them. Commits in the order made.

| Task | Lane | Blind tests | Feature | Fixes in review |
| --- | --- | --- | --- | --- |
| P12-T01 Design | — | — | `df29174e`, `cf454485` (the design review's fixes; R2) | — |
| P12-T02 The sign-in in the core | A | `db3fa8a8`, `73ed6e9b`, `c578b072`, `1c022143` (merged `da8e3be8`) | `df3169d5`, `c8d60310` | — (clean first review) |
| P12-T03 The sign-in page | B | `078a3d5e`, `2cd1efdc`, `9d6696dc` (merged `9420a16f`) | `63b3bb69`, `27aa2f6b`, `262af10d`, `48eb8bbc` | `c86c4c83` (Minor 1), `c2744f02` (Minor 3), `02e288d6`, `996d67f5` (R3) |
| P12-T04 Ticks and Settings categories | C | `fc66d31a`, `5f284494`, `b5b22809` (merged `96c005f6`) | `6171bf90`, `a9ed29f1`, `b1686968` | — (clean first review) |
| P12-T05 Verification and 1.2.0 | — | — | `97407c33` (the lazy budget list follows `SettingsView`'s 6 KiB); `54fa72f3` (cross-lane tests); `f06b861a` (F1, below); this record (to be filled at release); the release commit (to be filled at release) | The final review's wave (to be filled at release) |

## Lane reviews

Each lane was reviewed once against the spec and its task file, read-only, with its targeted tests
run.

| Lane | Range | Spec | Quality | Critical | Important | Minor |
| --- | --- | --- | --- | --- | --- | --- |
| A, P12-T02 | `cf454485..c8d60310` | ✅ | Approved | 0 | 0 | 5 |
| B, P12-T03 | `cf454485..48eb8bbc`, re-reviews to `996d67f5` | ✅ | Approved on the second re-review | 0 | 1 (closed by R3) | 3 (1 and 3 fixed, 2 left) |
| C, P12-T04 | `cf454485..b1686968` | ✅ | Approved | 0 | 0 | 2 (2 fixed by F1, 1 left) |

- Lane A: `account_native` 66 and `mcp_sign_in` 16 passed. The one blind-file change is the
  harness's settle in `poll_at` (500 ms after `wait_ended`), mechanics only (D7). Left, each in
  [Known limits](#known-limits) or [Open](#open-maintainer): the zeroing `fill(0)` may be removed
  by the optimiser (M1); a prompt reprinted while the status ran gets the Ctrl+C (M2); the hidden
  run's fall-back opens its tab without the opening lock (M3); `poll_at`'s 500 ms on the hosted
  Windows runner (M4); `logins` entries of ended tabs are replaced, not removed (M5).
- Lane B: the first review found the lane's gate red through two 1.1.1 tests that contradict B4;
  R3 assigned them to lane B as named tests, changed in their mechanics only (`996d67f5`). Minor
  1 (a 60,000 ms clock bound beside the 12-call cap) and Minor 3 (a double gap under the empty
  ended line) fixed. Minor 2 left: the 60,000 ms is a local constant, not `ACCOUNT_TAB_KEEP_MS` in
  `releaseLimits.ts`, outside the lane. Full `npx vitest run` on the lane: 730 files, 2,524 tests.
- Lane C: 35 files, 261 tests in its targeted run. Minor 1 left: the fold store's `storage`
  listener lives only while a Settings view is mounted, so a refused write's overlay can outlast
  another window's write until the next event. Minor 2 (the chevron in the headings' accessible
  names) was confirmed by the headless checks and fixed as F1.

## Gates

To be filled at release: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`
on `lane/p12-int`, each with its result and duration; `cargo xtask check --fast` on every commit;
the hosted runners' results for lane A's account and MCP tests on Linux, Windows and macOS; the
product-name sweep of every line added since `8af320bc`.

Found on the way: the full check on `39da5882` failed one xtask test,
`lazy_budgets_dir::repository_declares_extensions_view`, which listed `SettingsView` at 5 KiB
after lane C raised its budget to 6 KiB by the spec; fixed in `97407c33`. Three UI tests pin the
same 5 KiB and fail on `39da5882` and on `lane/p12-t05`: `tests/interfaces-10/lazy.test.ts`
(`new_slots_have_their_budgets`), `tests/interfaces-9/slots.test.tsx` (`new_slots_are_lazy`) and
`tests/interfaces-4b/slots.test.tsx` (`follow_up_slots_are_lazy`); to be filled at release: their
change, as named tests.

## Bundle and binary

To be filled at release, from the gate's build of the release commit and the published
installers (file sizes only, nothing run). The lanes measured: the first chunk byte-identical in
lane B and +18 B in lane C, by content-hash churn alone; `SettingsView` 5,101 B of its new 6 KiB,
`ContextMenu` 785 B of 2 KiB, `App.css` +373 B (lane C); `SignInGuide` 2,421 B of 3 KiB,
`AccountSignIn` 3,573 B of 4 KiB, `otherFolders` 1,457 B of 3 KiB (lane B). F1 adds two CSS rules
to `App.css`.

| Part | Budget | 1.1.1 | 1.2.0 |
| --- | --- | --- | --- |
| Initial JavaScript, gate's encoder | 173,610 B, +0 B over 1.1.1 or the measured delta named | 170,007 B | To be filled at release |
| Initial CSS, `gzip -9` | 20 KiB | 10,559 B | To be filled at release |
| Grown lazy chunks | `SettingsView` 6 KiB (was 5), `ContextMenu` 2, `SignInGuide` 3, `AccountSignIn` 4, `otherFolders` 3 KiB | `SettingsView` 4,452 B (spec) | To be filled at release |
| Lazy chunks without a budget | none | none | To be filled at release |
| The installers, per target, file sizes only | none | the published v1.1.1 files ([plan-11.md](plan-11.md#bundle-and-binary)) | To be filled at release |

## Browser checks

On the demo build of `lane/p12-t05`, served from `127.0.0.1` in the test browser driver's
headless engine (under `/tmp`, nothing installed globally) with the framework's served page
policy as a response header: `p12-settings-folds` and `p12-activity-ticks` in light and dark at
1280×800, plus a fresh `chat` load, each a fresh browser context, every check a DOM assertion.

- 95 of 95 assertions pass after the fix (93 of 95 before it).
- `p12-settings-folds`: the eight categories in the spec's order; Chat and Notifications folded
  from the stored list, the others open; each toggle's `aria-expanded` matches its body's
  `hidden` and its drawn height; "▾" on the open and "▸" on the folded, the same glyph as the
  session list's groups; each toggle in an `h3` of a `group` labelled by it; the toggles take the
  heading's font, size, weight and colour with no button border or fill; "Fold all" first. A
  click folds Connections and the focus stays on its toggle; Enter unfolds and Space folds it,
  the focus kept, with the focus ring shown; the stored list reads `["chat","notifications",
  "connections"]`. "Fold all" folds all eight and reads "Unfold all", the focus on it; "Unfold
  all" opens all eight and reads "Fold all" again. No page scroll, folded or not, and no console
  error.
- `p12-activity-ticks`: the checklist open with six checkbox items; a "✓" exactly on the checked
  ones; Search and Agent configuration unticked; Settings ticked and `aria-disabled`; every mark
  `aria-hidden`, so the names stay ("Sessions" found by its exact name); every mark 1.2em wide at
  the same left edge, so the labels line up past an empty mark. The focus starts on Sessions;
  the tick's contrast against its item's background is at least 3:1 on the focused item and on
  every unfocused ticked one, in both themes. ArrowDown moves the focus to Files, its tick still
  shown; on Search the mark stays empty; Enter ticks Search, its button shows in the bar, and the
  checklist opened again ticks it. No page scroll and no console error.
- A fresh `chat` load fetches neither `SettingsView` nor `activityMenu`.
- With each scene open and while the checks folded, unfolded, pressed "Fold all" and ticked, no
  request left the app's origin.
- F1, fixed in one wave and checked again (`f06b861a`): in the browser the generated chevron
  joined each toggle's accessible name, so the headings read "▾ Appearance" and the like, against
  the spec's "the headings keep their names" (lane C's review Minor 2; the unit tests' document
  model computes no generated content, so no unit test saw it). The fold toggles' chevrons now
  carry empty alternative text (`content: "▾ " / ""`), and the plain rule stays first for an
  engine without it; `tests/p12-release/fold-chevron-name.test.ts` pins both. The session
  list's group toggles share the plain rule and still read their chevron (left, in
  [Known limits](#known-limits)).
- The README's new shot: `settings-folds-light.png`, `p12-settings-folds` in light at 1280×800,
  214,251 B, under 300 KB. Review shots of both scenes in both themes, folded and unfolded, stay
  outside the repository (`/tmp/peroun-1-2-0-shots/`).
- To be filled at release, if the final review asks for them: the other sizes (900×700,
  1280×1200) and the earlier scenes (`settings`, `chat`, the 1.1.1 sign-in scenes).

## Cross-lane tests

The earlier end-to-end tests run as they are. New in `app/ui/tests/p12-release/` (`54fa72f3`),
each checked against a one-line break of the code it crosses: each failed, then passed with the
code restored.

- `a_sign_in_in_settings_survives_a_fold_end_to_end` (lanes B and C): in the real Settings view,
  "Use my settings" in Connections reads "Not signed in"; "Sign in…" and a choice leave the panel
  waiting for the browser; folding Connections hides its body while the row that owns the sign-in
  stays mounted in it, and no cancel is sent; unfolding shows the same waiting panel, one sign-in
  started and none cancelled. Breaking the fold to unmount a folded body sends the cancel and
  fails it.
- `the_activity_ticks_in_settings_end_to_end` (lane C over 1.1.1's preferences): in the real App
  with Settings open and Chat folded, the checklist's ticks match the buttons the bar draws;
  hiding Search from the checklist opened on the Settings button hides it from the bar and the
  stored list, keeps Settings open and pressed and Chat folded, and the ticks follow; ticking it
  again brings the button back, the stored list empty. Breaking the tick to show on every item
  fails it.

Lane A's account and MCP tests run on the hosted runners of all three systems: to be filled at
release.

## Final review

To be filled at release: the UI, core and spec reviewers' verdicts, the one wave of fixes and the
re-review of what changed.

## Rulings

Made by the controller while the design and the lanes ran, under the owner's delegation:

- R1 (D13): agents never push. Lane A did not push `ci/p12-a`; the controller pushes it for the
  hosted runners after a clean review and reports the result. Lane A's reviewer saw
  `origin/ci/p12-a` already at `c8d60310` and asked the controller to confirm it was its push.
- R2: the design accepted at `cf454485` after one review round (the owner-approved shortened
  process).
- R3 (lane B's review Important 1): lane B changes the two 1.1.1 tests that contradict B4 as named
  tests, `tests/p11-fx/guide-end.test.tsx`
  (`signed_in_while_the_tab_waits_asks_the_tab_state_once_more_first`) and
  `tests/p11-sign-in/guide.test.tsx` (`the_guide_asks_the_status_and_closes`), in their mechanics
  only: the mocked tab state answers `ended: true` after the hand-over, the asserted order kept
  (`996d67f5`); and fixes Minors 1 and 3.

## Manual checks added

The "Release 1.2.0 (1.2.0)" list in
[P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md), on macOS, Windows and Linux: the
tick in the activity bar's checklist, focused, unfocused and on Settings, in both themes; folding
Settings categories by mouse and keys, "Fold all", a second window, and a restart keeping them; a
screen reader announcing a fold toggle's name without the chevron and its state, and the guide's
ended line; a terminal sign-in signed in elsewhere first (the tab's program exits within a
minute); a code sent in a tab, then "Close" (the row closes cleanly); two windows pressing "Sign
in" on one MCP row (one tab); a Connections sign-in surviving a fold; and "About Peroun shows
1.2.0" once at its end.

## Known limits

- A second window's code part never gets the printed address (1.1.1's UI M5): the core would
  re-emit the kept address for a joined run.
- Settings categories start unfolded; the first fold is the owner's.
- The pty hub keeps a queued decoded copy of a written code until it is written, and its backlog
  until the tab view attaches; a Windows console repaint can re-send the echoed line after the
  drop flag cleared; a pty that never echoes the code's line end drops the next output line
  (lane A's report, D5).
- From lane A's review: the zeroing of the encoded copy is a store the optimiser may drop in
  release builds (M1); a prompt reprinted while a status runs is taken as the answered one and
  gets the Ctrl+C two seconds later (M2); the hidden run's fall-back to a tab can race a "sign in
  in the terminal" call and open two tabs for one connection (M3); an ended MCP sign-in tab's
  entry is replaced on the next open, not removed (M5).
- From lane C's review: after a refused fold write, a Settings view mounted again can show the
  stale fold until another window's next write (M1).
- The session list's group toggles still read their chevron as part of their name in a browser;
  only the Settings categories' chevrons were given empty alternative text (F1).
- The signed-in follow-up's 60 s is a constant in the guide, not `ACCOUNT_TAB_KEEP_MS` in
  `releaseLimits.ts` (lane B's Minor 2).
- 1.1.1's known limits hold unless this list replaces them ([plan-11.md](plan-11.md#known-limits)).

## Release

| Step | Result |
| --- | --- |
| Gates on `lane/p12-int`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`, the hosted runners' results | To be filled at release |
| Bundle and binary tables, the product-name sweep | To be filled at release |
| Final review (UI, core, spec), one wave of fixes, re-review | To be filled at release |
| `cargo xtask changelog 1.2.0`, the fragments deleted, version 1.2.0, task statuses | To be filled at release |
| Dry run on `release-dry/1.2.0`, then the branch and the finished `ci/p12-*` branches deleted | To be filled at release |
| `release/1.2.0` pushed, `v1.2.0` tagged on it | To be filled at release |
| Release workflow publishes "Peroun 1.2.0" | To be filled at release |
| The release is a pre-release and not the latest; `releases/latest` still answers v1.1.1 | To be filled at release |
| The remote `main`, the tap, the bucket and the README's download links | Stay on 1.1.1 until the owner checks and merges; to be filled at release |

## The owner's steps after the check

1. Merge `release/1.2.0` into `main` by a fast-forward or a merge commit, never a squash or a
   rebase; the `mark-latest` job then marks v1.2.0 latest, as the newest published release that
   is an ancestor of `main`.
2. Then, on the owner's word, the controller applies the ready commit on `post/1.2.0` (the tap,
   the bucket, the README's download links and install commands at 1.2.0).

## Open: maintainer

- The P2-T16 "Release 1.2.0 (1.2.0)" rows on a real desktop, on each system, and the earlier
  lists not yet run.
- The owner's steps above, after the check.
- Lane A's review M4: widen `poll_at`'s settle to one or two seconds if the hosted Windows run is
  flaky.
- Account connections for other agents: 1.3.0
  ([P11-T10](../tasks/P11-T10-account-connections-for-other-agents.md), re-pointed to Plan 13).
