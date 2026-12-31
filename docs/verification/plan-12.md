# Plan 12 verification (1.2.0 release)

The browser checks, the cross-lane tests and the lanes' reviews were filled in from
`lane/p12-t05` (made from `lane/p12-int` at `39da5882`); lanes D and E, the final review, its
fix wave and their re-reviews from `lane/p12-int` at `d0d59339`. The release rows come from the
release gates, the hosted runners, the dry runs, the tag and the release workflow, and the
published files read back after release.

- Date: 2026-12-31, the release published the same day
- Machine: a macOS arm64 machine; Linux in the `cargo xtask linux` container and on the hosted
  runner; the Windows build through `cargo xtask windows-check`, and the Windows-only tests on the
  hosted runners; the demo build in the test browser driver's headless engine, served with the
  framework's served page policy, with no visible browser and no app window
- Commit range: `v1.1.1..v1.2.0`, Plan 12's own commits `git log 8af320bc..v1.2.0`: the design on
  `lane/p12-design` (`df29174e`, the review's fixes `cf454485`), lanes A to C merged into
  `lane/p12-int` (C `754830f4`, B `39da5882`, and A
  `0c773ba352551f7a74bb0aaa5e0903228c4839ca`), the budget pins' fixes `97407c33` and
  `6cca6c6c`, P12-T05's part A on `lane/p12-t05` (merged
  `75ba718c0231eae99ee155006c7a508d2994649d` and `00652dc3`), the final review's fix wave on
  `lane/p12-fx` (merged `0dee2a99`), lane D (merged `07efe76a`), lane E (merged `d0d59339`),
  this record (`0157ec9d`), the release commit `2d3ca55f`, the bot's three pull requests merged
  with their commits (`14f9b1e5`), the adaptation to them (`629be42b`, reverted by `a4a95359`;
  `85607663`, `259f3f40`, `2b4002a5`, `68a0bb71`, `6e9f8c89`) and the portable Windows archive's
  retry (`8f9bfb13`, `a6b7ea74`), which the tag `v1.2.0` names
- Plan: [plan-12-release-1-2-0.md](../plans/plan-12-release-1-2-0.md); spec:
  [release 1.2.0](../specs/2026-12-31-release-1-2-0.md); tasks P12-T02 to P12-T07 under the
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
asked for two features. The spec's fifteen items, in three file-disjoint lanes, and the two
bugs the owner found while checking the 1.2.0 candidate, as lanes D and E (R4, R8):

| Group | Tasks | What the user gets |
| --- | --- | --- |
| The sign-in in the core | P12-T02 (lane A) | A code typed into a sign-in tab leaves no copy in the core: its echoed line is dropped before it is kept, and an ended tab is forgotten after 60 s; a tab signed in elsewhere is interrupted only after the drain, two seconds after the status read; one login per connection and one sign-in tab per MCP server and folder, also from two windows; one status run at a time; the drain and the spacing counted from the answer; the encoded copy of a code zeroed after the write; the fail-closed help rule tested |
| The sign-in page | P12-T03 (lane B) | The guide's ended line is always mounted, so a screen reader announces it; a refused "Show all" never comes back stale; after a refused code send the focus goes back to the field; a tab that reaches its prompt after the guide's signed-in read is followed until it ends (at most 12 asks within 60 s); the order of two endings written down |
| A tick in the activity bar's checklist | P12-T04 (lane C) | Each shown button's item carries a tick (✓), a hidden one's none; the labels line up; the disabled Settings item shows its tick; names and `aria-checked` unchanged |
| Settings in folded categories | P12-T04 (lane C) | The eight sections become categories that fold by their headings, as the session list's groups; "Fold all" and "Unfold all"; the folded list kept as `peroun.settingsFolded` and followed by every window; a category opened once stays mounted, so a sign-in or a form in it survives a fold, and one never opened loads nothing |
| File links in the tool rows | P12-T06 (lane D) | A tool row whose summary is a file link lays out icon, name, then the link, never the link over the name; a long tool name ends in an ellipsis before the status icon and shows its full name as a tooltip; a squeezed link keeps its ellipsis and its reveal button; the counts stay whole, and a pane at most 320 px wide drops them (the tooltip keeps them); a group's label truncates like a name and only it is unbolded |
| The login PATH for every program | P12-T07 (lane E) | Opened from the Dock, Finder or a desktop launcher, Peroun reads the login shell's PATH once per launch, on its own thread; git (every Source Control step, the worktree commands, search and the other git commands), the programs git runs (hooks, filters, credential helpers) and terminal programs that are not login shells get it; a launch from a terminal, a failed probe and Windows keep the inherited PATH; a caller's own PATH is kept |
| The release | P12-T05 | Headless checks of the two new demo scenes, cross-lane tests, the README, the final review's fix wave, this record and 1.2.0 under the release rule |

## Tasks

Blind tests came first for P12-T02 to P12-T04, each from its task file, merged into its lane
before the lane built against them. For P12-T06 and P12-T07, for time, one agent wrote the
failing tests first and then the fix, and an independent reviewer followed (R4, R8). Commits in
the order made.

| Task | Lane | Blind tests | Feature | Fixes in review |
| --- | --- | --- | --- | --- |
| P12-T01 Design | — | — | `df29174e`, `cf454485` (the design review's fixes; R2) | — |
| P12-T02 The sign-in in the core | A | `db3fa8a8`, `73ed6e9b`, `c578b072`, `1c022143` (merged `da8e3be8`) | `df3169d5`, `c8d60310` | — (clean first review) |
| P12-T03 The sign-in page | B | `078a3d5e`, `2cd1efdc`, `9d6696dc` (merged `9420a16f`) | `63b3bb69`, `27aa2f6b`, `262af10d`, `48eb8bbc` | `c86c4c83` (Minor 1), `c2744f02` (Minor 3), `02e288d6`, `996d67f5` (R3) |
| P12-T04 Ticks and Settings categories | C | `fc66d31a`, `5f284494`, `b5b22809` (merged `96c005f6`) | `6171bf90`, `a9ed29f1`, `b1686968` | — (clean first review) |
| P12-T05 Verification and 1.2.0 | — | — | `97407c33` (the lazy budget list follows `SettingsView`'s 6 KiB); `6cca6c6c` (the three UI slot pins follow it, R6); `54fa72f3` (cross-lane tests); `f06b861a` (F1, below); `c3ded8e4aee5fd0c28ce472e44185d2811147350`, `44a36c41` (the record's draft, the README, P2-T16); this record `0157ec9d`; the release commit `2d3ca55f`; the bot's updates merged `14f9b1e5`, adapted in `85607663`, `259f3f40` (R9), `2b4002a5` (R10), `68a0bb71` (R11, after `629be42b` and its revert `a4a95359`) and `6e9f8c89`; the portable archive's retry `8f9bfb13`, `a6b7ea74` | The final review's wave on `lane/p12-fx`: `6028fc57` (core I1, the spec's amendment F1), `0f97ce1c` (the core's Minors), `aa0b1397` (the page's and the folds' Minors), `df930abe` (the spec's Minors); merged `0dee2a99` |
| P12-T06 File links in the tool rows | D | `44937adc` (by the fixing agent, R4) | `2824323c`; `cd6de725` (spec O1 to O4, task file, changelog) | `ff3a4ad4` (I1; M1, M4, M5; M2 in part), `1cc55dfc` (I2); `lane/p12-int` merged in at `a32e8605`; merged `07efe76a` |
| P12-T07 The login PATH for every program | E | `a25126ed` (by the fixing agent, R8) | `679a5dc7`; `e2769754` (spec L1 to L4, task file, P2-T16, changelog) | `3d1839d5` (I1, M1 to M6); `lane/p12-int` merged in at `edb794be`; merged `d0d59339` |

## Lane reviews

Each lane was reviewed against the spec and its task file, read-only, with its targeted tests
run, and re-reviewed over what its fixes changed until approved.

| Lane | Range | Spec | Quality | Critical | Important | Minor |
| --- | --- | --- | --- | --- | --- | --- |
| A, P12-T02 | `cf454485..c8d60310` | ✅ | Approved | 0 | 0 | 5 |
| B, P12-T03 | `cf454485..48eb8bbc`, re-reviews to `996d67f5` | ✅ | Approved on the second re-review | 0 | 1 (closed by R3) | 3 (1 and 3 fixed, 2 left) |
| C, P12-T04 | `cf454485..b1686968` | ✅ | Approved | 0 | 0 | 2 (2 fixed by F1, 1 left) |
| D, P12-T06 | `97407c33..cd6de725`, re-reviews to `1cc55dfc` | ✅ | Approved on the second re-review | 0 | 2 (I1, I2, both fixed) | 6 (M1, M4, M5 fixed; M2 in part; M3, M6 left) |
| E, P12-T07 | `0dee2a99..679a5dc7` and `e2769754`, re-review to `3d1839d5` | ✅ | Approved on the re-review | 0 | 1 (fixed) | 6 (all fixed) |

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
- The final review's fix wave (below) closed the Minors lanes A to C left: lane A's M1 (the
  zeroing goes through one helper for all three buffers), M2 (the signed-in read is kept only if
  no prompt was printed during the status), M3 (the fall-back tab takes the opening lock and
  answers a live tab of the same connection), M4 (`poll_at`'s settle widened to 2 s) and M5
  (ended MCP sign-ins are pruned when the next one opens); lane B's Minor 2 (the 60,000 ms is
  `ACCOUNT_TAB_KEEP_MS` in `releaseLimits.ts`); lane C's Minor 1 (the folds' `storage` listener
  is registered once, when the Settings chunk loads).
- Lane D: the owner's tool-row bug (R4), from the owner's own description; the screenshot never
  entered the repository. The cause: a linked summary sits beside the toggle button, which shrank
  by its share of the overflow while the name (`flex: none`) could not, so the name ran out of
  the button and under the link. The fix is CSS only. The first review (Important I1): a link
  beside a long name collapsed to 0 px and still took the focus; fixed by a floor of
  `min(8ch, 30%)` on a summary beside the button, with the counts dropped in a pane at most
  320 px wide. The first re-review (Important I2): the group label's unbolding reached the cards
  inside an open group; fixed by a child selector and a test that it is the only weight rule
  under a group. Headless layout checks of the scene `p12-tool-rows`, served on `127.0.0.1`: 326
  of 326 in each of two browser engines, light and dark, at 1280, 800 and 560 px; the targeted
  Vitest suites 297 of 297. Left: M3 (the chat header's session name has no tooltip, the O3
  follow-up, kept out of the first chunk) and M6 (in a 111 px chat view the names shrink to
  0 px; the name stays in the tooltip and the accessible name).
- Lane E: the owner's second check (R8). The cause: started from the Dock or Finder, Peroun has
  the system's minimal PATH, and only agent runs, language servers, the query tool, the hook test
  run and the previewer check merged the login shell's; git and the programs it runs inherited
  the minimal one, so a pre-commit hook calling a tool from a package manager's bin folder failed
  with "command not found". The first review (Important I1): the caller-PATH rule (L4) and the
  login-shell skip in the pty had no test; fixed with three tests for a caller's set, removed and
  absent PATH and four pty tests, each shown to fail when its check is deleted. Minors fixed: a
  cancel during the wait for the read now stops the step before git starts (M1); only the first
  argument marks a login shell (M2); git run by name is found on the login PATH, written into L2
  (M3); the opener plugin listed as not changed (M4); the task's files and L2's steps completed
  (M5); the repository check before Source Control takes the read PATH without waiting (M6). The
  re-review's `cargo nextest run -p peroun-paths -p peroun-git -p peroun-pty`: 262 passed, 1
  skipped.

## Gates

The tag's commit `a6b7ea74` differs from `6e9f8c89` only in `release.yml`, and from `68a0bb71`
only in `release.yml` and the notices.

| Check | Commit | Result |
| --- | --- | --- |
| `cargo xtask check` (macOS) | `6e9f8c89` | Pass in 742.7 s: nextest 2,501 passed, 54 skipped, then 166 passed (136 in the coverage pass), then the page policy run's 3; Vitest 743 files, 2,566 tests; sidecar 83 files (1 skipped), 522 passed, 6 skipped; bundle budget ok (the first chunk 165.7 KB); `references`, `notices`, `license lists` and `agent tests` ok; coverage floors met (`app/src-tauri` 81.6 %, `peroun-git` 92.7 %, `peroun-notify` 95.3 %, `peroun-edit` 86.3 %, `peroun-paths` 96.7 %, `peroun-pty` 96.5 %, `app/ui` 95.7 % lines, sidecar 97.7 % lines). The earlier full checks failed only on load flakes (below) or on what the later commits fixed |
| `cargo xtask linux` | `6e9f8c89` | Pass in 1,451.8 s on the second run (the first stopped only when the container's disk filled; the Windows check's cache volume was removed): nextest 2,497 passed, 54 skipped, then 167 passed, then the page policy run's 3; Vitest 743 files, 2,566 tests; sidecar 522 passed, 6 skipped; every coverage floor met (`app/src-tauri` 81.6 %, `peroun-notify` 95.6 %, `peroun-edit` 87.9 %, `peroun-paths` 97.1 %) |
| `cargo xtask windows-check` | `68a0bb71` | Pass, the build finished in 19.3 s; also passed in each Rust lane and on each step of the dependency adaptation |
| `cargo xtask check --fast` | every commit | The commit hook passed on each lane's, P12-T05's and the adaptation's commits |
| Hosted CI, Linux, Windows and macOS, lane A's account and MCP tests and the Windows-only tests | lane runs 52947228976 (lane A), 52958349622 (lane E), 52955808759 (`07efe76a`); 52973825715 on `6e9f8c89` | Lane A's run: Windows failed one 1.1.0 UI focus test, a flake that passed in every later run; lane E's run and the run on `07efe76a` all green; run 52973825715 on `6e9f8c89`: Linux, Windows and macOS all green |
| Private-word `references` | `6e9f8c89`; the run with the private list is the maintainer's | The full check passed `references` without the private list |
| Product-name sweep of every line added since `8af320bc` | `a6b7ea74` | Pass for app and demo text, the changelog and the README. The four model and agent names, as P3-T18 searches them, in any case, hit 3 of the 5,529 lines `git diff 8af320bc..a6b7ea74` adds (the lock files and the notices left out, as the references step leaves them): the brand guards of `tests/demo/release120-scenes.test.tsx` and `tests/p12-tool-rows/scene.test.tsx`, and the agent SDK's package name in `sidecar/package.json`, whose version the bot's npm group moved. `CHANGELOG.md` and the README have none. A wider pass for vendor, model, cloud and agent names adds only the stylesheet property `cursor` in `app/ui/src/App.css`; nothing was changed |

Found on the way: the full check on `39da5882` failed one xtask test,
`lazy_budgets_dir::repository_declares_extensions_view`, which listed `SettingsView` at 5 KiB
after lane C raised its budget to 6 KiB by the spec; fixed in `97407c33`. Three UI tests pin the
same 5 KiB and fail on `39da5882` and on `lane/p12-t05`: `tests/interfaces-10/lazy.test.ts`
(`new_slots_have_their_budgets`), `tests/interfaces-9/slots.test.tsx` (`new_slots_are_lazy`) and
`tests/interfaces-4b/slots.test.tsx` (`follow_up_slots_are_lazy`); R6 changed them as named
tests, `SettingsView` at 6 KiB, nothing else (`6cca6c6c`).

Load flakes: tests that failed only while several agents built and tested at once, and passed
when run alone; each waits on a time limit (a step's, a probe's 5 s, a kill's). The release
gates run with no agent active.

| Commit, load | Failed | Alone |
| --- | --- | --- |
| `97407c33`, the full check, load average about 29 (five agents) | `peroun-git::step a_step_past_its_time_ends_its_process_group`, `peroun-pty::pty kill_stops_process` (2,480 of 2,482 passed) | 3 of 3 each |
| `07efe76a`, the full check's coverage run, while lane E built (its first nextest run passed 2,484 of 2,484) | `a_step_past_its_time_ends_its_process_group`, `peroun-notify::helper the_helper_exits_zero_without_peroun`, `peroun-paths shell::tests::login_path_is_parsed_and_merged`, `shell::tests::real_probe_reads_agent_vars_and_path` | 2 of 2 each |
| `679a5dc7` and `3d1839d5`, lane E's review and fix round, load average about 7 to 8 | `a_step_past_its_time_ends_its_process_group` (the launch read is never started there) | 3 of 3 |

## Dependency updates

The bot's three open pull requests joined 1.2.0 (R9): #10 (a CI action), #11 (the npm group)
and #12 (the Rust group), merged with their commits into `lane/p12-int` at `14f9b1e5`, so each
closes when `main` contains its commits. Adapted: nix 0.32 also on Linux, where the bot left the
reader's Linux-only line at 0.30 (`85607663`); BSL-1.0 allowed for notify 9's `xxhash-rust` in
`deny.toml`, the licence lists, `CONTRIBUTING.md` and ADR 0004, the notices regenerated
(`259f3f40`, R9); jsdom 26 and TypeScript 6 kept, every other npm update shipped (`2b4002a5`,
R10); parquet 57.3.3 and the zstd it needs kept, after the adaptation to 60.3.0 (`629be42b`) was
reverted (`a4a95359`), every other Rust update shipped (`68a0bb71`, R11); the notices follow
(`6e9f8c89`). No code change was needed for notify 9, sha2, base64, quick-xml or the Windows
crates. jsdom 31, TypeScript 7 and parquet 60.3.0 wait for 1.3.0 ([Open](#open-maintainer)).

## Bundle and binary

From the gate's build of the tag's commit, rebuilt on `a6b7ea74` with the same chunk names as the
full check's, and the published installers (file sizes only, nothing run). The lanes measured:
the first chunk byte-identical in lane B and +18 B in lane C, by content-hash churn alone;
`SettingsView` 5,101 B of its new 6 KiB, `ContextMenu` 785 B of 2 KiB, `App.css` +373 B (lane C);
`SignInGuide` 2,421 B of 3 KiB,
`AccountSignIn` 3,573 B of 4 KiB, `otherFolders` 1,457 B of 3 KiB (lane B). F1 adds two CSS rules
to `App.css`. The final review's UI lens: the first chunk 541,746 B raw, as 1.1.1, and 169,794 B
by `gzip -9`. The fix wave adds 11 B raw to the first chunk (`ACCOUNT_TAB_KEEP_MS` exported from
`releaseLimits.ts`, its re-review's UI Minor 1, left). Lane D: the first JavaScript chunk +12 B by
`gzip -9` from the lazy chunks' changed hash names alone (R7), then +60 B raw (+4 B gzip) for the
name tooltip and the group label's element; the first CSS chunk +306 B raw (+55 B gzip). Lane E
changes no page code.

| Part | Budget | 1.1.1 | 1.2.0 |
| --- | --- | --- | --- |
| Initial JavaScript, gate's encoder | 173,610 B, +0 B over 1.1.1 or the measured delta named | 170,007 B | The first chunk (`index-6z9ujpIe.js`, 540,817 B raw) at 169,727 B (165.7 KB in the gate's line), 280 B under 1.1.1 and 3,883 B under the cap, its raw bytes 929 B fewer than 1.1.1's 541,746; `gzip -9` gives 169,502 B |
| Initial CSS, `gzip -9` | 20 KiB | 10,559 B | 10,644 B (+85 B; 10.4 KB in the gate's line) |
| Grown lazy chunks | `SettingsView` 6 KiB (was 5), `ContextMenu` 2, `SignInGuide` 3, `AccountSignIn` 4, `otherFolders` 3 KiB | `SettingsView` 4,452 B (spec) | `gzip -9`: `SettingsView` 5,050, `ContextMenu` 786, `SignInGuide` 2,532 (its CSS 491), `AccountSignIn` 3,562 (its CSS 364), `otherFolders` 1,454 B; the gate's lines 4.9, 0.8, 2.5, 3.5 and 1.4 KB |
| Lazy chunks without a budget | none | none | none (`bundle budget` passed on `6e9f8c89`) |
| The installers, per target, file sizes only | none | the published v1.1.1 files ([plan-11.md](plan-11.md#bundle-and-binary)) | The published v1.2.0 files, bytes: `aarch64.dmg` 13,696,914; `x64.dmg` 14,682,874; `amd64.deb` 17,311,636; `arm64.deb` 16,746,650; `x86_64.rpm` 17,314,900; `aarch64.rpm` 16,761,775; `amd64.AppImage` 94,501,368; `aarch64.AppImage` 91,957,768; `x64-setup.exe` 11,199,057; `x64_en-US.msi` 15,852,283; `x64-portable.zip` 16,043,076 (in it `peroun-notify.exe` 205,312 and `peroun-reader.exe` 3,270,144). In `amd64.deb` `usr/bin/peroun-notify` 370,840 and `usr/bin/peroun-reader` 3,346,824; in `arm64.deb` 349,008 and 2,962,520 |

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
- Not run: the other sizes (900×700, 1280×1200) and the earlier scenes (`settings`, `chat`, the
  1.1.1 sign-in scenes); the final review did not ask for them.
- Lane D's own headless layout check of `p12-tool-rows` (O4): before the fix 18 of 140
  assertions failed (a link starting left of the name's end, a long name past the status icon,
  clipped counts); after the last fix round 326 of 326 in each of two engines. It measures that
  the name and the link do not overlap and are both wider than 8 px, that the reveal button lies
  inside its summary, that the name ends before the status icon, and the weights of a group's
  label and of the cards inside it.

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

Lane A's account and MCP tests ran on the hosted runners of all three systems: Linux, Windows
and macOS all green in run 52973825715 (`6e9f8c89`); lane A's own run 52947228976 failed only a
1.1.0 UI focus test on Windows, a flake that passed in every later run.

## Final review

Three reviewers read `8af320bc..39da5882` against the spec and the plan, read-only, each with
its targeted tests run (the core's 16 new or changed account and MCP tests, the UI's 99 and the
spec's 34 passed). Lanes D and E came later and had their own reviews and re-reviews (above).

| Lens | Verdict | Critical | Important | Minor |
| --- | --- | --- | --- | --- |
| Rust core and security | Changes needed | 0 | 1 | 2 |
| UI | Approved | 0 | 0 | 2 |
| Spec and docs | Approved | 0 | 0 | 6 |

- Core I1: one status at a time (A4) reused a status answer that could predate the login's own
  credential write, so a hidden sign-in that succeeded could end "The sign-in did not finish"; a
  regression from 1.1.1, which asked a fresh status after the exit. The core also checked the
  zeroing (A6) in a standalone copy built as the release profile builds: both zeroing stores are
  kept, so lane A's M1 is no defect.
- Core M1: the first poll was timed from the pre-run status's ask, not its answer. Core M2:
  `a_failed_tab_write_keeps_the_next_line` never reached the failed-write branch.
- UI M1: the signed-in follow-up's first call could overlap the guide's own last call. UI M2: the
  error after a failed send was not tied to the field that takes the focus.
- Spec M1 to M6: an overclaiming changelog line, three places still naming 1.2.0 for account
  connections for other agents or counting four amendments, P12-T01's title, an unquoted button
  name, a short line.

One wave of fixes on `lane/p12-fx`, from `97407c33`, merged `0dee2a99`; each code fix has a test
that failed first, except where noted:

- `6028fc57` (core I1, the spec's amendment F1): the in-flight status's answer is used only when
  it reads signed in; otherwise one status runs after it ends, never two at once. Guard test
  `a_signed_out_answer_read_before_the_login_wrote_asks_once_more`, with a fake status that reads
  the credentials before its wait.
- `0f97ce1c` (core M1 and lane A's Minors): the first poll from the pre-run answer
  (`the_first_poll_comes_after_the_pre_run_answer`); core M2 in part, the test renamed
  `an_exited_tab_refuses_the_code_and_keeps_the_next_line` and the gap named in P12-T02; lane A's
  M1 to M5 (above), without new tests where only a pty, a private map or the optimiser could show
  them.
- `aa0b1397` (UI M1 and M2, lane B's Minor 2, lane C's Minor 1): the follow-up's first call comes
  from the last call's answer (`follow-up-after-last.test.tsx`); the error note describes the
  field and marks it invalid (`code-error-described.test.tsx`); the 60,000 ms in
  `releaseLimits.ts`; the folds' listener at module load (`overlay-unmounted.test.tsx`).
- `df930abe` (spec M1 to M6): the wording fixes and amendment F1.

A re-review of `97407c33..df930abe` by the same three lenses, read-only: all three Approved, none
Critical or Important. The core lens ran 103 of 103 account, MCP and extension sign-in tests; the
UI lens 89 of 89; the spec lens 93 Vitest tests and the 5 new, renamed or A4 Rust tests.

| Lens | Closed | Minor left |
| --- | --- | --- |
| Rust core and security | I1, M1; lane A M1 to M5 | 1: the two new guard tests are named in no task file |
| UI | M1, M2; lane B Minor 2, lane C Minor 1 | 2: the 11 B in the first chunk; spec B4 still says the first follow-up call is at +5,000 ms |
| Spec and docs | M1 to M6, core I1's spec side | 3: P12-T02's A4 line still says the in-flight answer is used; B4's timing in the spec and P12-T03 (as the UI's second); the 1.1.1 spec's Intent still says 1.2.0 for account connections for other agents |

The re-review's Minors are left, each in [Known limits](#known-limits); none changes what a user
sees, except that the first follow-up call can come later than +5,000 ms when the last call's
status runs longer.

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
- R4 (the owner's check of the candidate): the owner's tool-row bug joins 1.2.0 as lane D,
  P12-T06, on `lane/p12-d` from `lane/p12-int` at `97407c33`. For time, one agent writes the
  failing tests first and then the fix, with no blind author; an independent reviewer follows.
  The owner's screenshots never enter the repository; only a text description of the bug is
  used, and nothing from the screenshots is quoted.
- R5: `xtask/tests/lazy_budgets_dir.rs` pinned `SettingsView` at 5 KiB; the spec's 6 KiB budget
  makes it 6 (`97407c33`).
- R6: R5 extends to the three UI pins of `SettingsView`, now 6 (`6cca6c6c`).
- R7: lane D's +12 B by `gzip -9` on the first JavaScript chunk is only the lazy chunks' changed
  hash names, its raw bytes identical, and is accepted within the cap; lane D's added scene in
  lane C's `release120.ts` (one state, its title and one dispatch line) is accepted.
- R8 (the owner's second check): the login PATH bug joins 1.2.0 as lane E, P12-T07, on
  `lane/p12-e` from `lane/p12-int`, by R4's process. Every program Peroun starts that may run the
  user's tools gets the login shell's PATH, as agent runs already did. The repository describes
  the bug generically: no names of people, projects or files from the owner's machine.
- R9 (the owner): every open bot pull request is included in each release; for 1.2.0 #10, #11
  and #12, merged with their commits. BSL-1.0 joins the licence allowlist for notify 9's
  `xxhash-rust`.
- R10 (the owner): jsdom 31 and TypeScript 7 wait for 1.3.0; 1.2.0 keeps jsdom 26 and TypeScript
  6, every other npm update ships.
- R11 (the owner): parquet stays at 57.3.3 for 1.2.0, with the zstd it needs, since the Parquet
  guard mirrors 57.3.3 and 60.3.0 opens at least one confirmed gap; every other Rust update ships.

## Manual checks added

The "Release 1.2.0 (1.2.0)" list in
[P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md), on macOS, Windows and Linux: the
tick in the activity bar's checklist, focused, unfocused and on Settings, in both themes; folding
Settings categories by mouse and keys, "Fold all", a second window, and a restart keeping them; a
screen reader announcing a fold toggle's name without the chevron and its state, and the guide's
ended line; a terminal sign-in signed in elsewhere first (the tab's program exits within a
minute); a code sent in a tab, then "Close" (the row closes cleanly); two windows pressing "Sign
in" on one MCP row (one tab); a Connections sign-in surviving a fold; on macOS and Linux, a
commit whose hook calls a tool only the login shell's PATH holds, from Peroun opened from the
Dock or a desktop launcher, and a terminal tab finding the same tool, with a terminal launch
keeping the terminal's PATH (lane E); and "About Peroun shows 1.2.0" once at its end. Lane D's
tool rows have no row of their own: its headless layout check measures them in two engines.

## Known limits

- A second window's code part never gets the printed address (1.1.1's UI M5): the core would
  re-emit the kept address for a joined run.
- Settings categories start unfolded; the first fold is the owner's.
- The pty hub keeps a queued decoded copy of a written code until it is written, and its backlog
  until the tab view attaches; a Windows console repaint can re-send the echoed line after the
  drop flag cleared; a pty that never echoes the code's line end drops the next output line
  (lane A's report, D5).
- From lane A's review, after the fix wave: a cleared drop flag after a failed write to a live
  tab has no test (the final review's core M2, in part); the signed-in read kept only when no
  prompt was printed during the status, the fall-back tab under the opening lock and the pruned
  MCP sign-ins have no test of their own (a pty, a Tauri command closure, a private map).
- From lane D's reviews: the chat header's session name truncates with no tooltip, while the path
  beside it has one (M3, the O3 follow-up, kept out of the first chunk); an unrenamed session
  shows its folder name twice (O3); in a chat view about 111 px wide the tool names shrink to
  0 px, kept in the tooltip and the accessible name (M6); a summary shorter than its floor leaves
  a little space after it (O2).
- From lane E's review and report: a Source Control step started in the first seconds after a
  launch waits for the probe, up to 10 s; a git command that is not a step and runs before the
  read ends keeps the inherited PATH; the launch read is a second probe beside the agents' own;
  the login PATH comes first, then the inherited folders, unlike agent runs, which keep the
  inherited folders first; a cancel during the wait has no test of its own.
- From the fix wave's re-review: the first follow-up call comes at +5,000 ms or once the guide's
  last call has answered, whichever is later, while spec B4, D4 and P12-T03 still say +5,000 ms
  (UI M2, spec M2); P12-T02's A4 line still says the in-flight answer is used, against the
  spec's amendment F1, and its test list does not name the two new guard tests (core M1, spec
  M1); the 1.1.1 spec's Intent still says 1.2.0 for account connections for other agents (spec
  M3); `ACCOUNT_TAB_KEEP_MS` in `releaseLimits.ts` adds 11 B raw to the first chunk, against the
  spec's 0 B (UI M1).
- The session list's group toggles still read their chevron as part of their name in a browser;
  only the Settings categories' chevrons were given empty alternative text (F1).
- 1.1.1's known limits hold unless this list replaces them ([plan-11.md](plan-11.md#known-limits)).

## Release

| Step | Result |
| --- | --- |
| Gates on `lane/p12-int`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`, the hosted runners' results | Pass (see [Gates](#gates)): `cargo xtask check` on `6e9f8c89` (742.7 s); `cargo xtask linux` on `6e9f8c89` (1,451.8 s); `cargo xtask windows-check` on `68a0bb71`; the hosted run 52973825715 on `6e9f8c89`, green on Linux, Windows and macOS |
| Bundle and binary tables, the product-name sweep | Filled from the tag's commit `a6b7ea74` and the published files (see [Bundle and binary](#bundle-and-binary) and the sweep's row): the gate's encoder 169,727 B |
| The bot's pull requests, their adaptation | #10, #11 and #12 merged at `14f9b1e5`; adapted up to `6e9f8c89`, with jsdom 31, TypeScript 7 and parquet 60.3.0 held back (see [Dependency updates](#dependency-updates)) |
| Final review (UI, core, spec), one wave of fixes, re-review | Done: core Changes needed (1 Important), UI and spec Approved; the wave on `lane/p12-fx`, merged `0dee2a99`; all three Approved on the re-review ([Final review](#final-review)) |
| `cargo xtask changelog 1.2.0`, the fragments deleted, version 1.2.0, task statuses | `2d3ca55f` (`chore(P12-T05): release 1.2.0`): `CHANGELOG.md`'s 1.2.0 section (Added 2, Fixed 12) from 6 fragments, which it deleted; version 1.2.0 in the 18 Rust manifests, both `tauri.conf.json` files, the UI's and the sidecar's `package.json`, with both lock files; P12-T01 to P12-T07 set `done` with their test and feature commits (the full check's `tasks` step ok); P11-T10 stays planned |
| Dry run on `release-dry/1.2.0`, then the branch and the finished `ci/p12-*` branches deleted | Run 52972475425 on `68a0bb71`: all four builds green. Runs 52973832284 and 52979982643 on `6e9f8c89` failed only the portable Windows archive step, twice, its log not readable without signing in; `8f9bfb13` and `a6b7ea74` make that step report its error and try again. Run 52983609055 on `a6b7ea74`: macOS, Linux x64, Linux arm64 and Windows built, publishing skipped. Then `release-dry/1.2.0` and the eight `ci/p12-*` branches were deleted by their full refs |
| `release/1.2.0` pushed, `v1.2.0` tagged on it | `release/1.2.0` at `a6b7ea74`, pushed once before the tag, never forced; the annotated tag `v1.2.0` ("Peroun 1.2.0", tag object `4bc11b96`) on the same commit |
| Release workflow publishes "Peroun 1.2.0" | Run 52983731120: Linux and Windows built (the portable archive with no retry), the macOS job got no runner and was cancelled, publishing skipped, and `SHA256SUMS` answered 404; the tag was deleted and pushed again on the same commit. Run 52986807319: all four builds and the publish job passed (published 15:39 UTC). Read back: `SHA256SUMS` lists 11 files and checks the `aarch64.dmg`, both `.deb` files and the portable zip; the disk image's app reports 1.2.0 in both version keys and holds `peroun`, `peroun-key`, `peroun-mcp-env`, `peroun-notify` and `peroun-reader`, all arm64 and ad-hoc signed (the app was never run); both `.deb` files hold `usr/bin/peroun-notify` and `usr/bin/peroun-reader`; the portable zip holds `peroun-notify.exe` and `peroun-reader.exe` (sizes in [Bundle and binary](#bundle-and-binary)). The `aarch64.dmg`'s digest has one build provenance attestation from `release.yml` at `refs/tags/v1.2.0`, run 52986807319, covering the 12 release files |
| The release is a pre-release and not the latest; `releases/latest` still answers v1.1.1 | Pre-release, not a draft; `releases/latest` answers v1.1.1. Pushing `release/1.2.0` ran `latest.yml` (run 52983719040, success), which marks the newest published pre-release that is an ancestor of `main`: none is newer than v1.1.1, so v1.1.1 stays the latest until the owner merges |
| The remote `main`, the tap, the bucket and the README's download links | The owner checked 1.2.0 and asked for the release on 2026-12-31: `main` fast-forwarded to `release/1.2.0`, with one commit on top that points the README's Linux lines at 1.2.0 and records this; the mark-latest job marks v1.2.0 latest on that push, and the bot pull requests #10, #11 and #12 close once `main` holds their commits. The tap (`Casks/peroun.rb`) and the bucket (`bucket/peroun.json`) were filled at 1.2.0 from the release's `SHA256SUMS` and committed; the owner pushes them. The apt repository and winget stay owner-run |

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
- Lane A's review M4: `poll_at`'s settle is now 2 s; widen it again if a hosted Windows run is
  flaky.
- The fix wave's re-review Minors (above), in the docs and the first chunk's 11 B.
- Lane D's follow-ups: a tooltip on the chat header's session name, and the path's last segment
  dropped when it equals the name.
- Held back to 1.3.0 (R10, R11): jsdom 31 (the accessible names of inline children, CSS
  serialisation, and the PDF view's 20 px overshoot it exposed), TypeScript 7 (the sidecar's typed
  events test rewritten for a compiler with no JavaScript API), and parquet 60.3.0 (the guard
  rebuilt for 60.x, with a hostile-file test per difference).
- The bot's pull requests #10, #11 and #12 close when `main` contains their commits, after the
  owner's merge.
- Account connections for other agents: 1.3.0
  ([P11-T10](../tasks/P11-T10-account-connections-for-other-agents.md), re-pointed to Plan 13).
