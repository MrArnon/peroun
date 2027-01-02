# Plan 13 verification (1.3.0 release)

The features, the tasks, the lanes' reviews, the dependency updates and the rulings were filled
in from `lane/p13-int` at `a91bb45d`, after lanes A to H and the bot's three pull requests had
merged. P13-T11's rows, the gates, the hosted runners, the final review, the dry run and the tag
were filled in from `lane/p13-int` at `e8de4e0c`, the commit the tag `v1.3.0` names. The rows
about the release workflow and the published files were filled in from the published v1.3.0.

- Date: 2027-01-02
- Machine: a macOS arm64 machine; Linux in the `cargo xtask linux` container and on the hosted
  runner; the Windows build through `cargo xtask windows-check`, and the Windows-only tests on the
  hosted runners; the demo build in the test browser driver's headless engine, served with the
  framework's served page policy, with no visible browser and no app window
- Commit range: `v1.2.0..v1.3.0`, Plan 13's own commits `git log ce96ff92..v1.3.0`: the design on
  `lane/p13-design` (`e72b5b79`; the design review's fixes `b9bd4e05`, the re-review's
  `9f3018db`, the probe's amendments `dcf50969`, the design check's fixes `6abf3bbf`), the probe
  P13-S1 (merged `d16b5ea8`), the interfaces P13-T02 on `lane/p13-int` (`761fb9e7` to
  `73bdb536`, and `68f5537f`), lanes E, D, C, H and A merged into `lane/p13-int` (E `40394c0d`,
  D `bc8e1c58`, C `d445949a`, H `5074fadd`, A `fa3f43e7`), the fix of three hosted failures
  `ea4a6fba`, lanes B, F and G (B `9ef12d03`, F `2557ebbc`, G `0eebced8`), the bot's CI action
  (merged `a91bb45d`), then P13-T11's commits on `lane/p13-int` (`181c4ad7` to the release
  commit `d0c08a78` and `e8de4e0c`, in [Tasks](#tasks)), which the tag `v1.3.0` names
- Plan: [plan-13-release-1-3-0.md](../plans/plan-13-release-1-3-0.md); spec:
  [release 1.3.0](../specs/2027-01-01-release-1-3-0.md); tasks P13-S1 and P13-T02 to P13-T11
  under the umbrella P13-T01
- Version: 1.3.0, on top of 1.2.0, unsigned
- The release rule (the owner's, binding): v1.3.0 is tagged on the remote branch `release/1.3.0`
  and published by the release workflow as a pre-release that is not the latest; the remote
  `main`, the tap, the bucket and the README's download links and install commands stay on 1.2.0
  until the owner checks and merges. `release/1.2.0` and earlier release branches and tags are
  never touched.
- The owner's rule held throughout: the active window stays where it is. No app binary was run,
  no browser window opened and no `open -a` used; checks that need a real window are rows of
  [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md). No other agent's program was
  installed or run (R8); every test runs fake agent programs under the isolation helper's
  temporary home and configuration folder, and nothing signs in, opens a browser or reaches the
  owner's home. Keep-awake holds in the probe lasted at most 10 s and were checked released.

## Features

The owner set sixteen items and, from the research of comparable products' recent releases, six
features in one theme, long unattended runs that survive (R1 to R6 of the spec). Item 5 left the
plan by ruling R8; item 16 is P13-T11's own.

| Group | Tasks | What the user gets |
| --- | --- | --- |
| Keep the computer awake (item 1) | P13-T03 (lane A), P13-T04 (lane B) | While a chat turn runs, a terminal agent session works or a continue waits, Peroun holds one system hold and releases it within 2 s after the last ends; the display may sleep by default. Settings → Sessions: "Keep the computer awake while sessions work" and "Let the display sleep", on by default, with the note on what still sleeps; a status-bar indicator names how many sessions work and opens Settings at Sessions. macOS holds through `/usr/bin/caffeinate`, Windows through a thread of its own, Linux through `systemd-inhibit` |
| Settings folded (item 2) | P13-T04 (lane B) | Every Settings category starts folded; a user's own folds from 1.2.0 stay |
| Node guided (items 3, 4) | P13-T03 (lane A), P13-T04 (lane B) | Node.js is found on the PATH, the login PATH and the version managers' folders, asked its version and graded against an offline end-of-support table; a panel in the start area and in Settings → Agents says what is missing, gives one install line for the system with Copy, the official downloads address as text, "Check again" (a chat then starts without a restart) and "Not now". The Homebrew cask depends on `node` and writes `depends_on macos: :sonoma`, Scoop and winget depend on the long-term support release, the `.deb` and `.rpm` recommend Node.js 22 or later |
| Chat header (item 6) | P13-T04 (lane B) | The folder path drops a last segment equal to the session's name; the name has a tooltip |
| The Parquet guard for 60.x (item 7) | P13-T06 (lane D) | Tables in Parquet files read with the reader's 60.3.0, the guard re-derived from its source, with a hostile-file test per difference; a file nested deeper than 32 groups is refused |
| Dependencies held back (items 8 to 10) | P13-T07 (lane E) | `jsdom` 31 and `typescript` 7 in the tests and the build; a very long PDF keeps its scroll height within the window's layout limit |
| The printed address for a late window (item 11) | P13-T05 (lane C) | A second window's code part for a native sign-in already printing shows its address, kept in memory only |
| Leftovers (items 12 to 15) | P13-T10 (lane H), P13-T03 (lane A), P13-T04 (lane B) | A code written to a sign-in tab is zeroed and its echo kept out of the backlog; one login-shell read per launch and a Source Control step's wait that ends on cancel; session group toggles named without their chevron; a narrow chat view keeps the first letters of each tool name; the doc drifts of 1.2.0 corrected |
| Ask before quitting (R1) | P13-T08 (lane F) | Quitting while sessions work, wait on you or have a continue queued asks "N sessions are not finished. Quit anyway?", after the unsaved-files question; "Keep working" is the default. A logout or a shutdown is never held |
| Interrupted sessions (R2) | P13-T08 (lane F) | A chat turn cut off by a quit or a crash marks its listed session "Interrupted"; where it opens, a line says why, with "Resume", "Resume and continue" and "Dismiss". No message text is kept |
| Continue when the limit resets (R3) | P13-T09 (lane G) | A turn that ended on a reached plan limit offers "Continue at HH:MM"; at that time the message box's text (or "Continue.") goes out once, and closing the tab or the session ending cancels it |
| Drafts survive a restart (R4) | P13-T09 (lane G) | An unsent message is kept per session for 7 days, refilled when the session opens or resumes, marked with a pencil in the session list; "Forget unsent drafts" in Settings → Sessions |
| The next session that needs you (R5) | P13-T02, P13-T04 (lane B) | ⌘⇧J / Ctrl+Shift+J goes to the next session that needs you, oldest first, then finished and unseen; ⌘⌥⇧J the previous on macOS; the status-bar button cycles the same way |
| Notification sounds by kind (R6) | P13-T09 (lane G) | Settings → Notifications: "Play a sound" for "Needs you" (on), "Finished" (off) and "Failed" (on), the system's own sound, where the system supports it |
| The release (item 16) | P13-T11 | The bot's pull requests, headless checks of the 1.3.0 demo scenes, cross-lane tests, the README, the final review's fix wave, this record and 1.3.0 under the release rule |

## Tasks

Blind tests came first for every lane, each from its task file, merged into its lane before the
lane built against them; P13-T02's blind tests were merged on `lane/p13-int` before its
interfaces. The merges followed the plan's order except that lane C came before lanes H and A and
lane A after H (the hosted runs decided when each was ready). Commits in the order made.

| Task | Lane | Blind tests | Feature | Fixes in review |
| --- | --- | --- | --- | --- |
| P13-T01 Design | — | — | `e72b5b79`; the design review's fixes `b9bd4e05`, the re-review's `9f3018db`, the probe's amendments `dcf50969`, the design check's fixes `6abf3bbf` (R9) | — |
| P13-S1 The probe | — | — | `61405254` (the spike's record and fixtures, merged `d16b5ea8`) | — |
| P13-T02 Interfaces | — | merged `761fb9e7` | `7bfd8184` (the core), `067e27b3` (the page) | `fc93731d` (I1, R10 and R11), `faf8e33c` (I2, m1), `7ab0b9ea` (m2), `73bdb536` (m3, m4); `68f5537f` (the moved helper's hook test, after lane C's merge) |
| P13-T03 Keep-awake and Node in the core | A | `ae7234bf`, `fd8c9130`, `2d32abe9`, `937cc625`, `48a3f501`, `f6e755ec`, `6b10fba0`, `fd3b5ddb` (merged `e6c0bd94`) | `7273caa8`, `d737f192`, `38d433bd`, `4f0eca57`, `92c92a1b`, `10ede4ba66d802fc5841ecbd629269821fc1f199` | `a1730996` (C1 in part, M1), `5c68fc07` (I2), `54b23be1` (I3), `dfada0ca` (C1, m1; R14); merged `fa3f43e7` |
| P13-T04 Settings, the Node panel and the status bar | B | `89d41abf`, `4855d4fa`, `e3e68a3e` (merged `1a627463`) | `a4c16f7a`, `ce5f0785`, `2fbbd88a`, `187282f7`, `d4c8c7f0`, `a959871e`, `feef3f27`, `05ebbc15`, `81b2aba6`, `cd0eab78` | `0de18c7d` (Minor 1), `16c12548` (Important 1, Minor 3), `5ee692eb`, `65f933b4` (Important 2, R13), `ce3d3d8e` (Important 3, R13), `f04fc59b`, `a0419ef4` (Minor 4 reverted, see [Known limits](#known-limits)); merged `9ef12d03` |
| P13-T05 The printed address for a late window | C | `079f6e5b`, `f9d3d84a` (merged `73349db2`) | `30df4453`, `d5e1ead8` | — (clean first review); merged `d445949a` |
| P13-T06 The Parquet guard for 60.x | D | `183e86d6` (merged `8b895026`) | the bot's cargo group merged `7534d59a`; `83d31336` | — (clean first review); merged `bc8e1c58` |
| P13-T07 `jsdom` 31, `typescript` 7 and the PDF view | E | `95fae5d0`, `4b3ba0a2dc6e50814c97de6ffd8adb3803b3c008`, `1d30d9ce`, `51b98264` (merged `94ca3d71`) | the bot's npm group merged `783016b1`; `6c5481ce`, `3526370d` | `b91dba97` (Important 1); merged `40394c0d` |
| P13-T08 The quit guard and interrupted sessions | F | `d0a5253b`, `c274c97f`, `264bfcc2`, `15bfba0e`, `c29d16aa`, `0e490cab`, `5f3a3cfc` (merged `198f77f2`) | `88b29de6`, `8736fc7f`, `8eba1b6d`, `09074e9f`, `ac3d69b3`, `3e797e29` | `95bb9be5` (I1); merged `2557ebbc` |
| P13-T09 The limit continue, drafts and sounds | G | `a4af1bfe`, `db0ca704`, `38302f59`, `440e1636`, `56342302` (merged `9db4cd87`) | `a7ea3fc9`, `45d46efc`, `0daca105`, `e03836f3`, `981c8249`, `6b66754c` | `77ed1173` (Important 1), `4bf06f44` (Important 2), `8dd4a486` (Minor 6), `9b4c159d` (Important 3, R13), `fd09c170` (the new lazy chunk's budget), `82eed8d5` (Important 4), `93db4e6f` (Minors 2 and 5); merged `0eebced8` |
| P13-T10 Known limits and drifts | H | `e6e5c81e`, `f179b958` (merged `daf95aab`) | `43e5da68`, `bcb618b7`, `96676e9d` | `3bd17797` (Minor 3), `d4ee33a6` (the re-review's Minor 1), `cec3f7c2` (Important 1, R12); merged `5074fadd` |
| P13-T11 Verification and 1.3.0 | — | — | `ea4a6fba` (three hosted failures on the merged lanes: output painted on an echo's line stays in the backlog, no key for the previous needs-you item off macOS, `SettingsView`'s lazy budget at 7 KiB); the bot's CI action merged `a91bb45d`; `181c4ad7` (the hosted failures on Windows and Linux: Node folders judged absolute by the system they are for, the agent lookup test allowing a runner's own Node; `zbus` 5.19.3 and 6.12.0 for RUSTSEC-2026-0752); part A on `lane/p13-t11-a`: `b1b50297` (the resume ability, the quit guard's report, the continues' names), `b9bbb3c8` (the cross-lane tests), `447465c3` (the sound ticks follow the notifications switch by prop), merged `72b4d204`; part C on `lane/p13-t11-c`: `b1383b45` (this record's draft, P2-T16, CONTEXT.md and the README), merged `928cd45d`; part B on `lane/p13-t11-b`: `4aa8b447` (the browser checks' fix), `334ffb2c` (the README's shot), merged `b2cf631e`; `8e8d619d` (the known limits follow part A's fixes); `c8e36e99` (the Windows repaint: the first 4 KiB of live output after the attach keep no echo; test mechanics for the hosted runners, R16); the hosted-runner stability fixes, no assertion changed: `27ed5200` (the continue's focus hand-over survives a store that answers a render later), `8d19a9d0` (no sign-in state set after an unmount; the demo seed test lets the demo's lazy parts land and unmounts it); `c0c37537` (the test setup unmounts what a file leaves mounted, an unhandled error on the Linux gate and the hosted runners); `3eb7f122` (R17: the help time-out test waits for a slow fake); the release commit `d0c08a78`; `e8de4e0c` (a repaint before the attach: at the attach every echo in the held output is cut, not only the first), which the tag names | The final review's wave on `lane/p13-int`, from `c8e36e99`: `4793575b` (UI Important 1), `365eaa81` (UI Important 2 and 3), `58fbf000` (core I1), `8c6ae37b` (spec Important 2, LR5), `21b39949` (spec Important 1 and 4, Minor 8), `60829f75` (security M1, LR6), `79544661` (spec Important 3, Minor 9; LR4 to LR6), `3185967e` (spec Minors 5 to 7), `12bd355f` (core M3), `9dbb26b4` (UI M4); after the re-review `7ad0c135` (the UI's new Minors 1 and 2: the fill selected, drafts kept while storage refuses writes) and `7f226a5d` (the spec's Minors 2 to 4); the spec's Important 1 closed by R16 |

## Lane reviews

Each lane was reviewed against the spec and its task file, read-only, with its targeted tests
run, and re-reviewed over what its fixes changed until approved. Each also checked that the
lane's diff since its blind-test commit leaves the blind tests as written, apart from the
mechanics or fixture changes its report names.

| Lane | Range | Spec | Quality | Critical | Important | Minor |
| --- | --- | --- | --- | --- | --- | --- |
| P13-T02 | `d16b5ea8..067e27b3`, re-review to `73bdb536` | ✅ on the re-review | Approved on the re-review | 0 | 2 (I1 settled by R11, I2 fixed) | 9 (m1 to m4 fixed; m5 to m9 notes for the lanes and the controller) |
| A, P13-T03 | `40394c0d..10ede4ba66d802fc5841ecbd629269821fc1f199`, re-reviews to `dfada0ca` | ✅ on the second re-review | Approved on the second re-review | 1 (C1, fixed by R14) | 3 (I1 accepted by R14's amendment, I2 and I3 fixed) | 8 (M1, m1 fixed; M3 accepted by R14; M2, M4, m2 to m4 left) |
| B, P13-T04 | `40394c0d..cd0eab78`, re-reviews to `a0419ef4` | ✅ on the second re-review | Approved on the second re-review | 0 | 3 (all fixed, 2 and 3 by R13) | 8 (1, 3 and a parked one fixed; 2 withdrawn; 4 reverted; 5 lane F's; 2 new left) |
| C, P13-T05 | `40394c0d..d5e1ead8` | ✅ | Approved | 0 | 0 | 3 (left) |
| D, P13-T06 | `40394c0d..83d31336` | ✅ | Approved | 0 | 0 | 3 (left) |
| E, P13-T07 | `73bdb536..3526370d`, re-review to `b91dba97` | ✅ | Approved on the re-review | 0 | 1 (fixed) | 3 (left, notes) |
| F, P13-T08 | `40394c0d..3e797e29`, re-review to `95bb9be5` | ✅ on the re-review | Approved on the re-review | 0 | 1 (fixed) | 7 (M1 to M6 and N1; M2, N1 and the cross-lane ones left) |
| G, P13-T09 | `40394c0d..6b66754c`, re-reviews to `93db4e6f` | ✅ on the third re-review (R15) | Approved on the second re-review | 0 | 4 in the first round (all fixed), then 3 and 1 (fixed, or closed by R13 and R15) | 8 in the first round (2 to 6 fixed; 1, 7 and 8 left) and 2 new in the re-review (both fixed) |
| H, P13-T10 | `40394c0d..96676e9d`, re-reviews to `cec3f7c2` | ✅ | Approved on the second re-review | 0 | 1 (fixed by R12) | 6 (3 fixed; 1 accepted by R12; 2 checked on the hosted run; 4, the re-reviews' 1 and 2 left) |

- P13-T02: the first review found the first chunk +1,804 B against T02's 150 B share (I1) and
  the terminal switch's hint still counting two hook entries (I2). The fix round moved the
  needs-you cycle, its focus wait and the indicator's scroll into the lazy `needYouNav` chunk
  (799 B of 2 KiB), which left T02 at +1,434 B (171,161 B by the gate's encoder), accepted by
  R11; the hint says three entries; the Alt row off macOS shows no shortcut (m2). Left as notes
  for the lanes: `canResume` is always true in both mounts (m5, fixed in P13-T11, `b1b50297`),
  the history row's `interrupted-…` reference needs lane F's element, lane E's check of a tool
  row's name under `jsdom` 31 (m7), the sender's optional `idle` argument (m8) and the lazy
  mounts' default exports (m9).
- Lane A: the first review (Critical C1) found no Windows hold while the state claimed one; R14
  put the system's keep-awake call in `crates/peroun-winproc/src/power.rs`, a thread
  `peroun-keep-awake` behind a safe API, and until then a backend with no hold returns an error,
  never a hold. I1: the macOS hold runs `/usr/bin/caffeinate -i [-d]` through a pipe instead of
  IOKit, accepted by R14 and written into the spec's amendments ([Rulings](#rulings)). I2: a fresh
  agent lookup reads the login shell again (`with_fresh_login_shell`); I3: the nothing-installed
  check looks at fixture folders only. M1 and the re-review's m1: a Linux child that exits within
  the 2,000 ms settle is never shown as held. Left: the one-time `systemd-inhibit --help` read can
  delay a first hold within about 3 s of start (M2, m2), the Node grade by the UTC date (M4), the
  unix tests' timing margins (m3), and a turn shorter than 2 s holds without showing the
  indicator (m4).
- Lane B: the first review found "Check again" on an unreadable Node printing "Still Node.js "
  with no version (Important 1, now "Still not found"), the first chunk +859 B (Important 2) and
  a gate red on four tests outside the lane (Important 3). R13 let lane B move the activity
  report's body and the indicator's power subscription into the lazy `awakeReport` chunk (690 B
  of 2 KiB), which brought lane B to +615 B (171,765 B), and make the named demo and test hunks.
  Minors fixed: the report re-renders only for its switches' storage events; "Check again" keeps
  the focus; the first report's delay is never negative. Minor 4 (`unreadable` in the start
  area's urgent states) was made and reverted, since the frozen interfaces test lists it as quiet,
  then made again in P13-T11 (`8c6ae37b`, LR5, R16).
  Left: a send scheduled before the lazy part's watch is installed outlives an unmount, and the
  lazy import has no catch (the second re-review's Minors 1 and 2).
- Lane C: clean. Left: the shared workspace harness answers `accountSignInUrl` with `null` (a
  mechanics line outside the lane, Minor 1); deleting a connection clears its kept address before
  the delete succeeds and does not cancel a waiting run (Minor 2, fixed in P13-T11, `12bd355f`);
  no test for the clearing on delete (Minor 3).
- Lane D: clean. Left: the varint's tenth-byte rule has no test of its own (Minor 1); a delta
  binary-packed chunk is decompressed twice (Minor 2); one feature commit for all the steps
  (Minor 3). The second-round blind tests the report asked for (logical type 19 and column orders
  2 and 3 as binary, a bit-packed level count past the page, 33 and 500 nested groups) were still
  to come as blind tests at the merge; the guard's own unit tests cover each.
- Lane E: the first review's Important 1 was product names in the changelog fragment, fixed.
  Left, notes only: the PDF view's two spacers exist because the test document model writes
  lengths to six digits, so the spec's D3 diagnosis was wrong on the cause (Minor 1); the test
  helper's trailing-zero rule is wider than a translate (Minor 2); the new PDF tests were green
  before the fix, only the frozen `viewer-fixes/pdf.test.tsx` showed red (Minor 3).
- Lane F: the first review (I1) found the interrupted list answering the records of turns running
  now, so a resumed running session could read "Interrupted"; the command now answers only the
  previous run's records. Left: the quit scenes' driver lives in the scene, not `demo/steps.ts`
  (M1, fixed in P13-T11, `4aa8b447`); dropped records leave the file until its next write (M2);
  `canResume` never false (M4, fixed in P13-T11, `b1b50297`); the history row's mark has no style
  of its own (M5, fixed in P13-T11, `b1b50297`); a hunk over 80 lines (M6); a shadowed
  name (N1); and, parked, a quit marks an earlier crash's undismissed records as quit (P1), a
  dismiss may remove a live record (P2).
- Lane G: the first review found an emptied box keeping its stored draft (Important 1), no cancel
  of a queued continue when the session ends (Important 2), the Rust test target not building
  without the crate root's `sound_name` export (Important 3, R13) and the first chunk +843 B
  (Important 4). Fixed in two rounds: an empty box removes the draft; a closed session's continue
  is cancelled and its text goes back into the box, and so into its draft; the export; the
  session-list prune in the lazy `draftsPrune` chunk with its own budget; focus and description
  on the continue's buttons; only the three sound ticks read as booleans; the size check in
  UTF-8 bytes. The first chunk at +837 B was accepted by R15. Left: two interfaces tests seeded
  with the sound ticks (Minor 1); the sound rows follow the notifications switch through a
  document listener (Minor 2, fixed in P13-T11, `447465c3`); continues are published with an
  empty name (Minor 3, R15, fixed in P13-T11, `b1b50297`); the
  lane's own fix tests in `app/ui/tests/p13-g-fixes/` (Minor 4).
- Lane H: the gate was red on one 1.2.0 expectation of the tool name's floor, changed by R12
  (Important 1). Fixed: the backlog keeps the line end after a prompt and zeroes the dropped
  echo, and its reserve keeps the watched echo from moving. The hosted Windows run showed the
  console painting the echo and the next output on one line (Minor 2); `ea4a6fba` keeps what
  follows the echo in the backlog. Left: the first chunk +6 B by the gate's encoder from the
  minifier (R12); the code's copy kept in memory until its echo (Minor 4, for the security
  record); the reader's chunk size restated by hand (the second re-review's Minor 1); and,
  parked, a second secret write replacing an unmatched watch and the reader's own buffer holding
  the echo.

## Gates

| Check | Commit | Result |
| --- | --- | --- |
| `cargo xtask check` (macOS) | `3eb7f122` | Pass in 941.0 s (15 min) with `NEXTEST_TEST_THREADS=6`: nextest 2,604 passed, 54 skipped, then 180 passed (150 in the coverage pass), then the page policy run's 3; Vitest 806 files, 2,753 tests; sidecar 83 files (1 skipped), 522 passed, 6 skipped; bundle budget ok (the first chunk 169.1 KB); `cargo-deny`, `references`, `notices`, `license lists`, `agent tests` and `brand files` ok; coverage floors met (`app/src-tauri` 81.7 %, `peroun-git` 92.8 %, `peroun-notify` 95.0 %, `peroun-edit` 86.3 %, `peroun-paths` 96.3 %, `peroun-pty` 96.5 %, `app/ui` 95.7 % lines, sidecar 97.7 % lines). With the default thread count on this machine two timed tests failed under load: `a_help_time_out_is_asked_again` (R17, fixed in `3eb7f122`) and `a_step_past_its_time_ends_its_process_group` (a known load flake that passes alone) |
| `cargo xtask linux` | `c0c37537` | Pass in 1,078.5 s (18 min): nextest 2,605 passed, 54 skipped, then 181 passed (150 in the coverage pass), then the page policy run's 3; Vitest 806 files, 2,753 tests; sidecar 522 passed, 6 skipped; every coverage floor met (`app/src-tauri` 81.9 %, `peroun-notify` 95.3 %, `peroun-edit` 87.9 %, `peroun-paths` 96.6 %). An earlier run found the mounted tree a test file left behind, an unhandled error, fixed in `c0c37537` |
| `cargo xtask windows-check` | `7f226a5d` and `e8de4e0c` | Pass at both; also passed in each Rust lane |
| `cargo xtask check --fast` | every commit | The commit hook passed on each lane's, P13-T02's and P13-T11's commits |
| Hosted CI, Linux, Windows and macOS: lanes A, C, F and H, the keep-awake holds (`power_windows`, `peroun-winproc`'s thread test, `power_linux`, the macOS hold), the Windows-only tests | `ci/p13-*`; the last on `ci/p13-final` at `e8de4e0c` | The merged lanes' run found three failures, fixed in `ea4a6fba`; later runs found the failures fixed in `181c4ad7`, `c8e36e99`, `c0c37537`, `27ed5200`, `8d19a9d0` (the three UI tests failing only on the loaded runners, R16) and `e8de4e0c`. One Windows run failed once on the sidecar's old shim probe (`taskkill` found a child already gone) and one Linux run once on `tests/p10-file-actions/focus-after.test.tsx` `escape_in_the_toolbar_field_focuses_its_button`; neither repeated on `e8de4e0c`. The run on `e8de4e0c`: Linux, Windows, macOS and the language servers all green |
| Product-name sweep of every line added since `ce96ff92` | `d0c08a78` | Pass: no hit in prose, UI text, the changelog, the README or CONTEXT.md, in 19,462 added lines of 269 files (`git diff -U0 ce96ff92..d0c08a78`, the lock files left out) and 161 commit messages (657 non-blank lines). Names appear only inside code spans, as commands, environment variables and package names (the probe, P11-T10, P13-S1, the spec, P13-T08 and P13-T09), and as code identifiers (the agent id, the tests' own brand guards, a runtime's installer id); in the commit messages only the required co-author trailer and a dependency's repository link in the bot's body. `e8de4e0c` adds core code only |
| `brew style` on the rendered cask (PR10), on a machine with Homebrew's gems | not run | This machine has no Homebrew style gems and the rules forbid installing them; the rendered cask (`cargo xtask packages 1.3.0`) carries `depends_on formula: "node"` and `depends_on macos: :sonoma`; `brew style` is one of the owner's steps below |

## Bundle and binary

The lanes measured with the gate's encoder against their bases (R10 to R15): P13-T02 +1,434 B
(171,161 B; the lazy `needYouNav` 799 B of 2 KiB); lane B +615 B over 171,150 B (171,765 B;
`awakeReport` 690 B of 2 KiB, `SettingsView` 5,642 B of 7 KiB, `NodePanel` 1,610 B of 4 KiB,
`App.css` +164 B raw); lane F +238 B (`QuitDialog` 699 B, `InterruptedLine` 957 B, each of
2 KiB); lane G +837 B (`SettingsView` 5,491 B on its own base, `PlanLimits` 2,286 B of 4 KiB,
`limitContinue` 544 B of 2 KiB, `draftsPrune` about 252 B of 1 KiB); lane H +6 B (minifier
noise, R12); lanes A, C, D and E 0 B (lane E −8 B from a patch release of the list view). R15
accepts lanes B, F and G together at about +1,690 B; the cap of 173,610 B is the gate.

The release measurement: the gate's build (`vite build app/ui`) of `d0c08a78`, the tag's page
code, since `e8de4e0c` changes only the core, against the same build of v1.2.0, measured with
the gate's own encoder and budget code. The first chunk grew +121 B after the UI re-review's
173,081 B, from the fill selection and the refused store (`7ad0c135`).

| Part | Budget | 1.2.0 | 1.3.0 |
| --- | --- | --- | --- |
| Initial JavaScript, gate's encoder | 173,610 B | 169,727 B | The first chunk at 173,202 B (169.1 KB in the gate's line), +3,475 B over 1.2.0, accepted by R11, R13 and R15, and 408 B under the cap; the runtime chunk 651 B, as 1.2.0 |
| Initial CSS, `gzip -9` | 20 KiB | 10,644 B | 10,697 B (+53 B; the gate's encoder 10,711 B, 10.5 KB in the gate's line) |
| Grown and new lazy chunks | `SettingsView` 7 KiB (was 6), `PlanLimits` 4 KiB (was 3), `NodePanel` 4, `QuitDialog` 2, `InterruptedLine` 2, `limitContinue` 2, `needYouNav` 2, `awakeReport` 2, `draftsPrune` 1 KiB, `continuesList` 1 KiB (the continue list shared by `awakeReport` and `limitContinue`) | `SettingsView` 5,050 B | The gate's encoder: `SettingsView` 5,971 B (1.2.0 5,054 B), `PlanLimits` 2,377 B (was 2,038), `NodePanel` 1,610, `QuitDialog` 701, `InterruptedLine` 958, `limitContinue` 661, `needYouNav` 936, `awakeReport` 707, `draftsPrune` 251, `continuesList` 129 B. Grown within their budgets: `notify` 979 of 2 KiB, `PdfView` 6,228 of 11 KiB, `terminalNotify` 1,957 of 2 KiB (91 B left), `AccountSignIn` 3,641 of 4 KiB, `edits` 923 of 1 KiB (101 B left); every other budgeted chunk within 20 B of 1.2.0 |
| Lazy chunks without a budget | none | none | none: 108 budgets (100 at 1.2.0), `bundle budget` passed on `c0c37537` and `3eb7f122` |
| The installers, per target, file sizes only | within +2 % of 1.2.0's | the published v1.2.0 files ([plan-12.md](plan-12.md#bundle-and-binary)) | Within: aarch64 dmg 13,841,337 B (+1.1 %), x64 dmg 14,829,478 B (+1.0 %), setup.exe 11,318,568 B (+1.1 %), msi 16,020,219 B (+1.1 %), portable zip 16,217,332 B (+1.1 %), amd64 deb 17,491,390 B (+1.0 %), arm64 deb 16,922,894 B (+1.1 %), x86_64 rpm 17,494,608 B (+1.0 %), aarch64 rpm 16,932,784 B (+1.0 %), amd64 AppImage 94,657,016 B (+0.2 %), aarch64 AppImage 92,101,128 B (+0.2 %); the aarch64 dmg's SHA-256 matches `SHA256SUMS`, its app reads 1.3.0 and holds `peroun`, `peroun-key`, `peroun-mcp-env`, `peroun-notify` and `peroun-reader` (read from the mounted image, nothing run) |

## Browser checks

On the demo build of `lane/p13-t11-b` (from `a91bb45d`), served from `127.0.0.1` in the test
browser driver's headless engine (under `/tmp`, nothing installed globally) with the framework's
served page policy as a response header: every `p13-*` scene, `settings`, `chat` and the 1.2.0
scenes, in light and dark, at 1280×800, 900×700 and 1280×1200, each a fresh browser context,
every check a DOM assertion.

- 694 of 694 assertions pass after the fix (622 of 628 before it; the checks of each scene's
  extra parts came after the first round, so the later rounds count more per cell).
- Each cell: no console error; no page scroll; no visible element outside the view except inside
  a scroller; the scene's key part (the keep-awake indicator, the Node panel, the quit dialog,
  the interrupted line, the limit notice's continue, the draft pencil, "Fold all") inside its
  parent and the view, its colour, background and border a resolved app token, its icon a token
  colour within the line; and the extra parts: the history row's interrupted mark, at least two
  pencils, the Node panel inside Settings in `p13-node-old`, three items in the quit dialog's list.
- A fresh `chat` load fetches no `NodePanel`, `QuitDialog` or `SettingsView`.
- No request left the app's origin in any round; pressing the Node panel's "Check again" and Copy
  (`p13-node-missing` and `p13-node-old`, both themes, 1280×800) sent no request and logged no
  console error.
- The findings, fixed in one wave and checked again (`4aa8b447`): `p13-drafts` showed no pencil in
  all six cells, since the history groups start folded at a first start (the document-model scene
  test had passed regardless); the scene now stores the groups unfolded, as the interrupted scene
  does. The quit and interrupted scenes' driver moved into the demo's steps, so building a scene
  starts no timer (lane F's M1), and the terminal notice preview lists the core's three entries.
  `tests/demo/release130-fixes.test.ts` pins the three.
- The README's shot: `keep-awake-light.png`, `p13-keep-awake` in light at 1280×800, 156,673 B,
  under 300 KB (`334ffb2c`). Review shots stay outside the repository
  (`/tmp/peroun-1-3-0-shots/`).

## Cross-lane tests

New in `app/ui/tests/p13-release/` (`b9bbb3c8`, merged `72b4d204`), green in both full gates and
on the hosted runners of all three systems (`e8de4e0c`):

- `a_queued_continue_keeps_awake_and_guards_quit` (lanes G, B and F): a continue scheduled at the
  reset reaches the activity report with its time, the session's name, keep-awake and the quit
  guard on, and the quit dialog given that report lists the session and its continue time.
- `settings_rows_of_four_lanes` (B, F and G): at a first start every category is folded; Sessions
  unfolds to the two keep-awake ticks, the quit guard tick and "Forget unsent drafts";
  Notifications to the "Play a sound" group (Needs you, Finished, Failed).
- `an_interrupted_tab_with_a_draft` (F and G): in the real App the history row is described by
  both marks; "Resume and continue" resumes, the box keeps its draft and gets no fill, nothing is
  sent, and the interrupted line goes.
- `the_node_panel_in_settings` (B): with Node missing, Settings → Agents shows "Node.js is needed"
  above "Default agent", and Connections' "New profile" form still opens.
- `a_late_window_gets_the_url` (C): a late window's code part for a running native sign-in shows
  the printed address; a terminal sign-in's guide still shows its tab's address and never asks
  for the printed one.

The core tests of lanes A, C and H ran on the hosted runners of all three systems, all green on
`e8de4e0c`.

## Final review

Four reviewers, fresh: UI, core, spec and security (the task's Final review), read
`v1.2.0..8e8d619d` against the spec and the plan, read-only, each with its targeted tests run
(the UI's 1.3.0, interfaces, integration, release and demo tests in a copy of the tree, with the
gate's build measured; the core's 81 keep-awake, quit, interrupted, pty, sound and Node tests and
23 path and step tests, `cargo clippy` and `cargo xtask windows-check`).

| Lens | Verdict | Critical | Important | Minor |
| --- | --- | --- | --- | --- |
| UI | Changes needed | 0 | 3 | 5 |
| Rust core | Changes needed | 0 | 1 | 4 |
| Spec and docs | Changes needed | 0 | 4 | 5 |
| Security | Approved | 0 | 0 | 3 |

- UI Important 1: the lazy `continuesList` chunk, shared by `awakeReport` and `limitContinue`, had
  no budget, so the gate's bundle step would fail. Important 2: "Resume and continue" never filled
  an empty box, in both mounts, since the fill ran before the new chat's box was shown.
  Important 3: one window's drafts overwrote another's. Minors 1 to 5: the start area keeps the
  first Node answer, the record dismissed before the resume runs, the keep-awake note read once,
  the quit guard tick blind to another window, a description naming a missing element.
- Core I1: a failed or timed-out launch read of the login shell was reused for the whole run, so
  a program under a version manager stayed unfound until a restart. M1: the chat count race; M2:
  an echo past 4 KiB without a line feed; M3: a deleted connection's address cleared before the
  delete; M4: Ctrl+Q does nothing off macOS.
- Spec Important 1 to 4: product names in the probe's prose, N5's unreadable Node not shown in the
  start area, first-chunk budgets the rulings exceed, a changelog line promising more than the
  code does for the sign-in code. Minors 5 to 9: stale record lines, a P2-T16 row that fails a
  correct macOS build, the `zbus` move missing here, gaps in the changelog, crate drift.
- Security M1: the Linux hold ran `cat` through the inherited PATH; M2: dictionary pages bounded
  by bytes, not by decoded size, as in 1.2.0; M3: freed unzeroed copies of the echo while
  matching, hygiene only.

One wave of fixes on `lane/p13-int`, from `c8e36e99` to `9dbb26b4`; each code fix has a test
that failed first, except where noted:

- `4793575b` (UI Important 1): `continuesList` at 1 KiB.
- `365eaa81` (UI Important 2 and 3): a fill with no box of its key waits, 30 s at most, and is
  applied when an empty box with no draft mounts; a save reads storage again and merges its own
  key (`tests/p13-t11/interrupted-fill.test.tsx`, `drafts-windows.test.tsx`).
- `58fbf000` (core I1): only a finished read is reused, a failed one is read again
  (`crates/peroun-paths/tests/login_read_retry.rs`).
- `8c6ae37b` (spec Important 2): the unreadable Node shows its panel in the start area, the
  interfaces test listing it among the shown states (LR5, R16).
- `21b39949` (spec Important 1 and 4, Minor 8), `79544661` (spec Important 3, Minor 9; LR4 to
  LR6), `3185967e` (spec Minors 5 to 7): wording, amendments and record lines.
- `60829f75` (security M1, LR6): the Linux hold runs `/bin/cat`; no new test, the frozen Linux
  test accepts the path.
- `12bd355f` (core M3): the waiting run is cancelled and its address cleared only after the
  delete; no new test, since it needs a waiting native run of a deleted connection.
- `9dbb26b4` (UI M4): the quit guard tick follows other windows
  (`tests/p13-t11/quit-guard-row.test.tsx`).

A re-review of `8e8d619d..9dbb26b4` by the same four lenses, read-only. The UI lens ran 87 files,
399 tests and the gate's build (the first chunk 173,081 B); the core lens 106 path, pty and
account tests and `cargo xtask windows-check`; the spec lens the fix wave's tests and a product
name sweep of every line the wave added.

| Lens | Verdict | Closed | Left, or new |
| --- | --- | --- | --- |
| UI | Approved | Important 1 to 3, Minor 4 | Minors 1, 2, 3 and 5; new Minors 1 (the fill not selected) and 2 (drafts lost while storage refuses writes), fixed in `7ad0c135` |
| Rust core | Approved | I1, M3 | M1, M2, M4; new N1 (the attach's repaint landing in the held output before the flip, and a repainted echo split across two reads); its first part fixed in `e8de4e0c` |
| Spec and docs | Changes needed | 1, 3 to 9 | Important 1 (three blind-test hunks changed in verification without a ruling), closed by R16; Minors 2 to 4 (record lines), fixed in `7f226a5d` |
| Security | Approved | M1 | M2, M3; new Minor: the Linux hold's fixed `/bin/cat` fails where `/bin` has no `cat` |

The Minors left are listed for 1.3.1 in [Known limits](#known-limits).

## Dependency updates

Every open pull request of the dependency bot joins the release with its commits, never squashed
(the owner's rule R9 of Plan 12), so each closes when the owner's merge puts its commits on
`main`. Three were open; each is named by its number and its title, which is its commit's
subject:

| Pull request | Updates | How it was merged |
| --- | --- | --- |
| #13 `ci: Bump taiki-e/install-action from 2.91.7 to 2.91.12` | the CI action that installs the test tools, 2.91.7 to 2.91.12, in `.github/workflows/ci.yml` | Its commit `194e994f` merged into `lane/p13-int` at `a91bb45d`, after lane G; nothing to adapt |
| #14 `build: Bump the npm group with 3 updates` | `typescript` 6.0.3 to 7.1.2, `jsdom` 26.1.0 to 31.3.0 (both held back from 1.2.0 by Plan 12's R10) and the list view's `react-virtuoso` 4.18.27 to 4.18.28 | Its commit `f1af1b28` merged into `lane/p13-e` at `783016b1` with no conflict, then adapted in lane E (P13-T07): the PDF view's spacers kept within the layout limit (`6c5481ce`) and the named failing tests changed in their mechanics only; merged into `lane/p13-int` at `40394c0d` |
| #15 `build: Bump the cargo group with 2 updates` | `parquet` 57.3.3 to 60.3.0 (held back from 1.2.0 by Plan 12's R11) and the `zstd` it needs, 0.13.6 to 0.14.6 | Its commit `7337f75a` merged into `lane/p13-d` at `7534d59a`, `Cargo.lock` changing only the reader's tree, then the guard rebuilt for 60.3.0 in lane D (P13-T06, `83d31336`); merged into `lane/p13-int` at `bc8e1c58` |

- `jsdom` 31: it writes style lengths to six significant digits, which put a very long PDF's
  trailing spacer 36 px past the layout limit in the frozen `viewer-fixes/pdf.test.tsx`; the
  view now ends the trailing spacer at the limit and writes a spacer that six digits cannot hold
  as two, so real web views lay out the same positions. Its CSS serialisation and a resolved
  colour token are pinned by lane E's blind tests and the shared `sameCss` helper.
- `typescript` 7: the sidecar's typed plan events test runs under the compiler's command, since
  7 has no JavaScript API; `npx tsc --noEmit` passes in the UI and the sidecar.
- `parquet` 60.3.0: the guard mirrors 60.3.0's readers again, read from its source, with a
  hostile-file test per difference (a skipped bool list, statistics' NaN count, a delta
  binary-packed count past the page, a bit-packed level count past the page, the schema's depth).
  New: files nested deeper than 32 groups are refused, which closes a stack overflow 1.2.0 also
  had. `cargo deny check` then reported an advisory in the notification plugin's message bus
  crate, outside the reader's tree (lane D's concern 1), fixed by moving `zbus` to 5.19.3 and
  6.12.0 for RUSTSEC-2026-0752 with the notices regenerated (P13-T11, `181c4ad7`).
- A pull request opened after the tag waits for 1.3.1.

## Rulings

Made by the controller while the design and the lanes ran, under the owner's delegation
(`R1` to `R17`, short; the spec's amendments hold their details):

- R1: no new core settings store; the new Settings ticks stay in window storage and reach the
  core with the activity report or the notification call.
- R2: drafts and interrupted records keyed by the agent's own session id with its folder and
  agent id, moved to the live key on resume; before the agent names a session, a draft survives
  a reload only.
- R3: the continue at the reset goes through ChatView's own send path (sent when idle, queued
  when a turn runs).
- R4: the new actions are `nextNeedsYou` and `previousNeedsYou`; no Ctrl+Alt key off macOS; the
  terminal passes both keys; P13-T02 owns every shared hunk.
- R5: the security review's rules for account connections for other agents (kept for the plan
  that brings them back).
- R6: the binding files missing during the design restored; the design's fix round checked
  against them.
- R7: the probe alone might run other agents' programs, under strict isolation; withdrawn by R8.
- R8: auto mode blocked installing and running programs an agent chose, so the probe ran no other
  agent's program and read documentation only; no agent passes A1, and account connections for
  other agents (owner item 5) leave 1.3.0.
- R9: the design accepted at `6abf3bbf` after three rounds; the probe's amendments in `dcf50969`.
- R10: the first chunk stays under the cap; code that runs only after a user action moves behind
  dynamic imports; allowances set from the measured result.
- R11: P13-T02 accepted at +1,434 B; lanes B, F and G together at most +900 B; the cap holds.
- R12: lane H changes the one 1.2.0 expectation of the tool name's floor to `min(4ch, 100%)`;
  its +6 B is minifier noise, counted against the cap only.
- R13: lanes B and G may add new lazy budgets and move code behind lazy imports; lane B's named
  demo, test and start-area hunks; lane G's crate-root export and its session-end cancel in
  `Composer.tsx`; lane F's quit-guard row to write its switch as lane B's do.
- R14: the Windows hold in `crates/peroun-winproc/src/power.rs` behind a safe API; the macOS hold
  by `/usr/bin/caffeinate -i [-d]` accepted, the spec's K2 and DR-S-M1 amended (the hold shows
  under the system tool's name); lane A's fresh login read and fixture-only nothing-installed
  check.
- R15: lanes B, F and G at about +1,690 B accepted; the 173,610 B cap is the gate, measured by
  P13-T11; lane G's other open findings fixed if small and safe, else listed here.
- R16: three blind-test hunks changed in verification accepted as mechanics or portability fixes
  with their intent unchanged (the interfaces test's `unreadable`, confirming LR5; the Node
  discovery test's Linux folder read by its root; the account fallback test's settle before the
  page goes); later hosted-runner stability fixes follow the same rule, named in this record.
- R17: the core's `past_the_help` test helper waits 4 s (was 1.5 s) before each move of the
  manual clock, so a fake help that starts slowly on a busy machine notes its run before it is
  timed out; intent and assertions unchanged (`a_help_time_out_is_asked_again` failed 2 of 2 in
  the full local check and passed 5 of 5 alone; `3eb7f122`).

## Manual checks added

The "Release 1.3.0 (1.3.0)" list in
[P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md), on macOS, Windows and Linux: the
computer kept awake through a long turn with the display allowed to sleep, and kept on with the
box off; the hold released after the turn, read with each system's own tool; a closed lid still
sleeping; the Node panel without Node and after installing it; the Homebrew cask, Scoop and
winget pulling Node, and the `.deb` and `.rpm` recommending it; quitting with a working session;
a crash and the interrupted line after the restart; a continue at a real reset; a draft after a
restart; the next-session key; each sound tick; a late second window's sign-in address; logging
out and shutting down with a working session; on Linux, the hold gone after Peroun is killed;
the next-session key on Windows with the webview's developer tools off and on; lane H's narrow
tool rows; and "About Peroun shows 1.3.0" once at its end.

## Known limits

- The keep-awake hold does not stop every sleep (K3): a closed lid still sleeps (except a Mac on
  power with an external display), as do a low battery, the system's Sleep command and a
  shutdown; on Linux a desktop that ignores the idle inhibitor still sleeps.
- On macOS the keep-awake hold shows in the system's assertion list under the system tool's name
  (`caffeinate`), not "AI sessions are working" (R14).
- A turn shorter than the 2 s settle takes the hold but never shows the indicator, and a longer
  one shows it 2 s late; a first hold within about 3 s of the start waits for the one-time read
  of `systemd-inhibit --help` on Linux (lane A, m2 and m4).
- A hung window keeps a terminal session's hold until the page reloads or the app quits
  (Decision 2); a terminal agent stopped inside a live tab without its hook (Ctrl+C) keeps its
  working entry until the tab closes, its program exits or a later hook runs.
- Interrupted records left by a logout or a shutdown read "Interrupted: Peroun stopped
  unexpectedly", since the app's exit event does not run on those paths (PR5). A normal quit
  also marks an earlier crash's undismissed records as a quit, and a dismiss from a stale second
  window may remove a live record (lane F, parked P1 and P2); dropped records stay in the file
  until its next write (M2).
- "This agent cannot resume a session" is shown only for an agent this app run has described
  (Settings → Agents "Check" or the sign-in menu) as able neither to load nor to resume a session;
  until then Resume stays offered, since describing every agent at start would run each agent's
  program (lane F M4). The history row's draft pencil has no style of its own (M5).
- Drafts live in each window's storage: another window does not see a draft until it reloads;
  before the agent names a session, its draft survives a reload only (R2); the webview's storage
  is in the user's backups (Decision 13). The session-list prune skips an empty list and a full
  page of 500, so a large history drops gone sessions' drafts only after 7 days. A continue
  cancelled by the session's end puts its text back into the box, and so into the draft.
- Linux desktops that ignore the notification's sound hint stay silent (PR6, Decision 15).
- The Node end-of-support table is offline: a date moved by the project after the release is
  wrong until the next release (Decision 7). The grade uses the UTC date, so near midnight it can
  switch a few hours off the local date (lane A M4). An unusual setup outside the listed folders
  reads missing, and the panel lists the folders looked in (Decision 6).
- Files nested deeper than 32 groups are refused by the Parquet guard, about ten nested lists
  (lane D); a delta binary-packed chunk is decompressed twice (Minor 2).
- A code written to a sign-in tab is kept in memory until its echo, 4 KiB of output, the attach
  or the tab's close, and zeroed then; on Windows the code's copy is kept past the attach until
  4 KiB of live output (`c8e36e99`, the repaint watch; at the attach every echo in the held output
  is cut, `e8de4e0c`), and a repaint split across two reads keeps its echo, since the cut works
  per read; the reader's own buffer holds the echo until overwritten, and a second secret write
  replaces an unmatched watch (lane H).
- Account connections for other agents left 1.3.0 by R8: none can pass A1 without runs the owner
  has not allowed ([P11-T10](../tasks/P11-T10-account-connections-for-other-agents.md), with the
  probe's documentation findings).
- From the lanes' second re-reviews, not changing what a user sees: lane B's lazy report can send
  one stale report after an unmount and its import has no catch.
- The final review's left Minors, for 1.3.1:
  - UI M1: the start area keeps the first Node answer for the run; Settings shows the current
    state.
  - UI M2: an interrupted record is dismissed before its resume runs, so a failed resume loses
    the line.
  - UI M3: Settings reads the keep-awake note once, so a hold that fails later shows no note there.
  - UI M5: a history row's description names a missing interrupted mark's id, which assistive
    technology ignores.
  - Core M1: a race in the chat count can keep the hold, and the indicator, with nothing running
    until the next turn change.
  - Core M2: an echo on a line without a line feed past the 4 KiB look stays in the held output.
  - Core M4: Ctrl+Q does nothing on Windows and Linux, though Q1 names it (the owner's choice:
    add the shortcut or drop it from Q1).
  - Core N1: on Windows a repainted echo split across two reads is kept (the repaint before the
    attach is cut since `e8de4e0c`).
  - Security M2: the Parquet guard bounds dictionary pages by bytes, not by decoded size, as in
    1.2.0; such a file ends unreadable or at the 1 GiB cap.
  - Security M3: freed copies of the echo made while matching are not zeroed (hygiene only).
  - Security, re-review: the Linux hold's fixed `/bin/cat` fails where `/bin` has no `cat`, so
    every hold there reports "The system ended the keep-awake hold."
- 1.2.0's known limits hold unless this list replaces them ([plan-12.md](plan-12.md#known-limits)).

## Release

| Step | Result |
| --- | --- |
| Gates on `lane/p13-int`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`, the hosted runners' results | Passed: the full check at `3eb7f122`, the Linux check at `c0c37537`, the Windows check at `7f226a5d` and `e8de4e0c`, the hosted runners on `e8de4e0c` (see [Gates](#gates)) |
| Bundle and binary tables, the product-name sweep, `brew style` on the rendered cask | The bundle rows and the sweep passed (see [Bundle and binary](#bundle-and-binary) and [Gates](#gates)); the installers' sizes within +2 %; `brew style` not run here (no Homebrew style gems), left to the owner |
| The bot's pull requests | #13, #14 and #15 merged with their commits (see [Dependency updates](#dependency-updates)); none opened since |
| Browser checks, one wave of fixes, the README's shot | 694 of 694 after the fix `4aa8b447`; `docs/images/keep-awake-light.png`, 156,673 B (`334ffb2c`) |
| Cross-lane tests, green, on the hosted runners too | Five tests (`b9bbb3c8`), green here and on the hosted runners |
| Final review (UI, core, spec, security), one wave of fixes, re-review | Security Approved; core and UI Approved after the re-review; spec Changes needed, closed by R16; the Minors left are for 1.3.1 (see [Final review](#final-review)) |
| `cargo xtask changelog 1.3.0`, the fragments deleted, version 1.3.0, task statuses | Done in the release commit `d0c08a78`: the 1.3.0 changelog, the fragments deleted, version 1.3.0, every Plan 13 task done (P11-T10 stays planned) |
| Dry run on `release-dry/1.3.0`, then the branch and the finished `ci/p13-*` branches deleted | Passed at `d0c08a78`; that branch and every `ci/p13-*` branch deleted by their full refs |
| `release/1.3.0` pushed, `v1.3.0` tagged on it | `release/1.3.0` at `e8de4e0c`, the tag `v1.3.0` on it |
| Release workflow publishes "Peroun 1.3.0" | Run 53266639073 on tag `v1.3.0`: the macOS, Windows and both Linux builds and the publish passed; every build had a runner, so no re-tag; 11 installers and `SHA256SUMS` |
| The release is a pre-release and not the latest; `releases/latest` still answers v1.2.0 | Yes: "Peroun 1.3.0" is a pre-release, not a draft; `releases/latest` answers v1.2.0 |
| The remote `main`, the tap, the bucket and the README's download links | Stay on 1.2.0 until the owner checks and merges (the release rule) |

## The owner's steps after the check

1. Merge `release/1.3.0` into `main` by a fast-forward or a merge commit, never a squash or a
   rebase; the `mark-latest` job then marks v1.3.0 latest, as the newest published release that
   is an ancestor of `main`, and the bot's pull requests #13, #14 and #15 close once `main` holds
   their commits.
2. Then, on the owner's word, the controller fills the tap (`Casks/peroun.rb`) and the bucket
   (`bucket/peroun.json`) at 1.3.0 from the release's `SHA256SUMS`, for the owner to push, and
   points the README's download links and install commands at 1.3.0.
3. `brew style` on the rendered cask, on a machine with Homebrew's style gems (PR10), before the
   tap is pushed.

## Open: maintainer

- The P2-T16 "Release 1.3.0 (1.3.0)" rows on a real desktop, on each system, and the earlier
  lists not yet run.
- The owner's steps above, after the check.
- Account connections for other agents: brought back when the owner names the agent programs that
  may be installed for the probe ([P11-T10](../tasks/P11-T10-account-connections-for-other-agents.md)).
- The research's later candidates (export as Markdown, session cost, quoting, the worktree list,
  status grouping, bulk actions, terminal status escape codes, auto-archive, the agent table
  refresh), each when the owner picks it for a release.
- Owner-side, parked: the winget submission, the apt repository and the private-word references
  run.
