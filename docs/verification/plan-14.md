# Plan 14 verification (1.3.1 release)

The features, the tasks, the lanes' reviews, the probe, the dependency updates and the rulings
were filled in from `lane/p14-int` at `d82d9419`, after P14-T02 and lanes C, D, A, A2, F, B and E
had merged. The rows marked "to be filled at release" (the gates, the browser checks, the
cross-lane tests' commit, the final review, the dry run and the tag) are P14-T07's, written when
they are done.

- Date: 2027-01-02
- Machine: a macOS arm64 machine; Linux in the `cargo xtask linux` container and on the hosted
  runner; the Windows build through `cargo xtask windows-check`, and the Windows-only tests on the
  hosted runners; the demo build in the test browser driver's headless engine, served with the
  framework's served page policy, with no visible browser and no app window
- Commit range: `v1.3.0..v1.3.1`, Plan 14's own commits `git log e41ed119..v1.3.1`: the probe
  P14-S1 on `lane/p14-s1` (`625c9e18`, round 2 `aee86e58`), the design on `lane/p14-design`
  (`64f657b4`; R6's amendment `29f97912`, the design review's fixes `214e42c6`, the design
  check's fixes `b9ab5360`), the interfaces P14-T02 on `lane/p14-int` (`9e4dd4f1` to
  `d4211709`), lanes F, D, B, A, C, A2 and E merged into `lane/p14-int` (F `559f9e93`, D
  `f3a1c244`, B `9df06843`, A `dbb9c794`, C `1d65428e`, A2 `8c0288e8`, E `d82d9419`) with the
  controller's fixes between them (`5f1e920c`, `685cf9e3`, `24057444`), then P14-T07's commits (in
  [Tasks](#tasks)); the tag `v1.3.1` names the last, to be filled at release
- Plan: [plan-14-release-1-3-1.md](../plans/plan-14-release-1-3-1.md); spec:
  [release 1.3.1](../specs/2027-01-02-release-1-3-1.md); tasks P14-S1 and P14-T02 to P14-T10
  under the umbrella P14-T01; the probe's record [S17](../spikes/s17-release-1-3-1-probe.md)
- Version: 1.3.1, on top of 1.3.0, unsigned
- The release rule (the owner's, binding): v1.3.1 is tagged on the remote branch `release/1.3.1`
  and published by the release workflow as a pre-release that is not the latest; the remote
  `main`, the tap, the bucket and the README's download links and install commands stay on 1.2.0
  until the owner checks and merges (1.3.0 waits for that check too). `release/1.3.0` and every
  earlier release branch and tag are never touched.
- The owner's rules held throughout: the active window stays where it is. No app binary was run,
  no browser window opened and no `open -a` used; checks that need a real window are rows of
  [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md). Other agents' programs ran only
  in the probe (R1, R4, R5): installed into a container or a `/tmp` prefix, each run with a
  throwaway home, configuration and cache folders, no browser (a recording opener), no sign-in
  completed and no code typed. Every lane test runs fake agent programs under the isolation
  helper's temporary home and configuration folder; nothing signs in or reaches the owner's home,
  configuration, keychain or accounts.

## Features

The owner set the scope (R1 and R3): account connections for other agents, the eleven Minors
1.3.0's final review left and every open pull request of the dependency bot. R6 made the
agents' subscriptions side by side the release's first priority and R7 added the chooser of
where to sign in.

| Group | Tasks | What the user gets |
| --- | --- | --- |
| The probe decides (A1) | P14-S1 | Two rows pass every isolation rule on Linux and macOS at run time: `codex-acp` (its sign-in, status and sign-out run by the companion program `codex`) and `kimi`. The other five fail a rule the probe names ([The probe](#the-probe-p14-s1)) |
| The row's account spec (A2) | P14-T02 | Each row carries its account spec: the companion, the folder's variable, the sign-in, status and sign-out commands, the variables cleared, the file storage forced by a key in the connection's own folder, and the systems where the probe passed |
| A folder of its own (A3, A4) | P14-T02, P14-T03 (lane A) | A connection of `codex-acp` or `kimi` gets an empty private folder under Peroun's data folder; every call for it (status, the sign-in tab, the sign-out, a chat run, the delete) gets one environment: the folder's variable set, every cleared name absent or empty, the owner's value never. The fixed config key is written into the folder before every call, never through a link, 0600, checked on read-back. It is never the default agent's connection, and the stored default stays the default agent's |
| Signing in, out and delete (A5, A6) | P14-T03 (lane A), P14-T08 (lane E) | "Sign in" opens a terminal tab that runs the companion's or the row's own sign-in, keyed per connection, with the agent guide beside it (the address with Copy, no code field); the status is asked every 5 s and the guide ends on signed in. A signed-in connection is refused a second sign-in. Sign-out runs the row's command, or removes the folder's contents for good, link-safe; delete removes the record first, then the folder for good, never to the Trash; both are refused while a session runs on the connection |
| Chat sessions on a connection (A7) | P14-T02, P14-T10 (lane A2), P14-T04 (lane B) | The new-session dialog offers an agent's own connections for that agent only; a session starts with the connection's environment over the owner's, the sidecar keeping it within its limits; a resume keeps the record's connection, and a deleted connection is refused, never run on "Use my settings". The chat's sign-in card on a connection signs in only through Settings, never into the owner's setup |
| The companion and the form (A8) | P14-T02, P14-T04 (lane B) | The companion is found beside the row's program, then on the login path; a row without it reads "needs `codex`". The connection form asks "Agent" first, says per agent which kind it offers and why, and a saved connection's agent cannot change; the connections list names the agent |
| Four subscriptions side by side (R6) | P14-T02, P14-T09 (lane F), P14-T10 (lane A2) | Sessions of the default agent on its subscription, `codex-acp` on a folder of its own, and `copilot` and `gemini` on their own sign-in run at the same time, each signed in to its own subscription and nothing leaking between them. The five rows without a folder, and `codex-acp` and `kimi` on Windows, get the agent's own sign-in: a terminal tab that runs the agent's documented sign-in command in the owner's setup, a status where the agent answers one without a browser, else "Unknown", and the agent's own sign-out shown as text. Peroun never reads, copies, moves or signs out those credentials |
| The chooser of where to sign in (R7) | P14-T08 (lane E), P14-T04 (lane B) | Every "Sign in…" of Connections, the connection form and the start card opens "Where do you want to sign in?": the default agent, each of its subscription connections, each agent connection, a new connection for a ready folder row, each ready own row, each with its kind and state lines, and under "Not offered here" the rows not installed, missing a companion or not available on this system. Focus opens on where Sign in was pressed and returns there; arrows, Home, End and Escape; a named dialog with described entries and a status line; lazy |
| The start area's Node answer (L1) | P14-T06 (lane D) | The start area follows the newest "Check again" answer of the window |
| The interrupted line (L2) | P14-T02, P14-T06 (lane D) | The line stays until its resume starts; a refused resume keeps it, with the error, and "Resume" can be pressed again |
| The keep-awake note (L3) | P14-T06 (lane D) | Settings follows the keep-awake state while open, so a hold that fails later shows its note |
| The history row's marks (L4) | P14-T06 (lane D) | A row's description names the interrupted mark only when the row shows it |
| The chat count (L5) | P14-T02, P14-T05 (lane C) | The keep-awake count of chat turns is read from its source on every tick, so a late value lasts at most 250 ms |
| The echo on an open line (L6) | P14-T05 (lane C) | A sign-in code's echo on a line without a line feed is cut once the 4 KiB look ends |
| Quit keys off macOS (L7) | P14-T07 | ⌘Q quits on macOS; off macOS the window's close and the menu's Quit quit, both asked first, and Ctrl+Q stays the terminal's and the editor's key (the 1.3.0 spec's Q1 line amended, R8) |
| The split repaint on Windows (L8) | P14-T05 (lane C) | A repainted echo split across two reads is cut |
| The Parquet dictionary (L9) | P14-T05 (lane C) | A dictionary page is bounded by its decoded size as well as its bytes; past the column's cap the file reads unreadable |
| Zeroed copies of the echo (L10) | P14-T05 (lane C) | Every copy of the echo made while matching is zeroed before it is freed |
| The Linux hold's `cat` (L11) | P14-T05 (lane C) | `cat` is found like `systemd-inhibit`; with none the backend says "Keeping awake needs cat, which was not found." and holds nothing |
| The bot's pull requests (B1) | P14-T07 | #13 to #15 are in 1.3.0 already and only recorded; none newer was open ([Dependency updates](#dependency-updates)) |
| The release | P14-T07 | The bot's pull requests, headless checks of the demo scenes, cross-lane tests, the README, the final review's fix wave, this record and 1.3.1 under the release rule |

## Tasks

Blind tests came first for every lane, each from its task file, merged into its lane before the
lane built against them; P14-T02's blind tests were merged on `lane/p14-int` before its
interfaces. The merges followed the plan's order T02, C, D, A, A2, F, B, E, except that lanes F,
D, B and A merged before C and A2 (the hosted runs decided when each was ready). Commits in the
order made (`git log --first-parent d82d9419`).

| Task | Lane | Blind tests | Feature | Fixes in review |
| --- | --- | --- | --- | --- |
| P14-T01 Design | — | — | `64f657b4`; R6 and R7 `29f97912`; the design review's fixes `214e42c6`; the design check's fixes `b9ab5360` | — |
| P14-S1 The probe | — | — | `625c9e18` (round 1), `aee86e58` (round 2, under R5); the spike's record and fixtures `docs/spikes/s17-*` | — |
| P14-T02 Interfaces | — | `7ec4587f`, `a646c282`, `50dace6a`, `ac1d0a8b`, `43c4affd` (merged `9e4dd4f1`) | `dd083086` (the account specs, the own sign-in's types, `connection_on`), `21e52bad` (the kind, the stubs and the run plumbing), `83d24489` (the sidecar keeps a connection's environment), `df47b3b9` (the UI's kind, the rows calls, the resume promise, the `p14-*` scenes), `6a72957b` (the budgets earlier tests pin, the chunks recorded) | `174ededd` (Important 1: an agent connection's delete routed through the account delete), `bfbb0e7b` (Minor 3), `970df6e7` (Minors 4 and 5), `0d8da90a` (re-review 1's Important 1, R9), `d4211709` (re-review 1's Minor 1, R10); after the merges `5f1e920c` (R14) and `24057444` (the delete routing test saves an agent connection only where the system offers it) |
| P14-T03 Agent connections in the core | A | `48444371`, `c703dcd6`, `86611a32`, `94341074`, `9f2c6cef`, `3144044c`, `b7be4baf` (merged `c31a3f4e`) | `37086067`, `502a4df2` (test mechanics: a `str` key) | `a1d343aa` (Important 1, Minors 1 to 4); merged `dbb9c794` |
| P14-T04 Agent connections in the UI | B | `9660ccfc`, `1778cff8`, `d246895b` (merged `1729f38f`) | `0a670f6e`, `91fc48a8`, `f7bbe939`, `a1c534ae` | `037b9513` (I-1, I-2; M-2 with I-1); I-3 closed by R12 and R13 in lane E; merged `9df06843` |
| P14-T05 Core leftovers | C | `875afb0d`, `73733dd3`, `42a2271e`, `05e31a62`, `0368ddbd` (merged `2254b7ac`) | `ce0515b4` (L5), `7b5bdfe8` (the spell check's fake code), `675085b8` (L11), `57478785` (L6, L8, L10), `0845232b` (L9), `6e6e45a1` (the fragment), `fdf2d366` (the repaint watch's constructor) | — (clean first review); merged `1d65428e` |
| P14-T06 UI leftovers | D | `cc759325` (merged `257a5666`) | `c6beabe3` (L1), `62e98da4` and `b52fd924` (L2), `d7556483` and `39405962` (L3), `6d59c80a` (test mechanics: the transcript's parent lookup mocked), `d29e3f3c` (L4), `e859cd7d` (the fragment), `d9612066` (the chunks recorded) | — (clean first review); merged `f3a1c244` |
| P14-T07 Verification and 1.3.1 | — | — | Part C on `lane/p14-t07-c` from `d82d9419`: this record, the P2-T16 list, CONTEXT.md, the README, the 1.3.0 spec's Q1 line and the `quit-keys` fragment; the cross-lane tests, the bot's pull requests, the browser checks, the release commit and the tag: to be filled at release | The final review's wave: to be filled at release |
| P14-T08 The sign-in chooser | E | `dd1270c3` (merged `f2f2fd1f`) | `31ca25a8` (the mocked api loads before the sign-in harness), `5b45762e`, `ec451bd2` | `633e0af9` (Important 1), `ec7df838` (Minors 2 to 4 and 6), `253000e5` (the chunks after the round), `e45b1f54` (re-review 1's Minor 1), `463fdf4d`, `36b62bdd` and `e409ac0f` (R13: earlier tests and the demo's sign-in steps pass through the chooser), `74cc32c0` (a profile with no kind keeps the list), `7942f25d` (the task's record); merged `d82d9419` |
| P14-T09 The agents' own sign-in | F | `6b802bbf`, `361ee93c`, `b3669d1c` (merged `670a771e`) | `5e6fba98` (the own sign-in table), `26bf5bac` (the listing and the tab), `5759e048` (no unused `mut` on Windows) | — (clean first review); merged `559f9e93`; after the merges `685cf9e3` (the own tab's test reads the gate's test home's agent variables by value, as R14) |
| P14-T10 Chat runs on a connection | A2 | `6bd906f9` (merged `d0a047c3`) | `3fc1a1ed` | — (clean first review); merged `8c0288e8` |

## Lane reviews

Each lane was reviewed against the spec and its task file, read-only, with its targeted tests
run, and re-reviewed over what its fixes changed until approved. Each also checked that the
lane's diff since its blind-test commit leaves the blind tests as written, apart from the
mechanics or fixture changes its report names.

| Lane | Range | Spec | Quality | Critical | Important | Minor |
| --- | --- | --- | --- | --- | --- | --- |
| P14-T02 | `b9ab5360..6a72957b`, re-reviews to `d4211709` | ✅ | Approved on the second re-review | 0 | 1 (fixed), then 1 in the re-review (R9's budgets, fixed) | 5 (3 and 5 fixed, 4 documented, 1 settled by R10, 2 by R9), then 2 in the re-review (1 fixed, 2 left) |
| A, P14-T03 | `d4211709..502a4df2`, re-review to `a1d343aa` | ✅ | Approved on the re-review | 0 | 1 (fixed) | 6 (1 to 4 fixed; 5 and 6 left), then 1 new (left) |
| B, P14-T04 | `d4211709..a1c534ae`, re-review to `037b9513` | ❌, then ✅ on the re-review | Approved on the re-review | 0 | 3 (I-1 and I-2 fixed; I-3 closed by R12 and R13) | 4 (M-2 fixed by I-1; M-1, M-3 and M-4 the controller's) |
| C, P14-T05 | `d4211709..fdf2d366` | ✅ | Approved | 0 | 0 | 4 (left) |
| D, P14-T06 | `d4211709..d9612066` | ✅ | Approved | 0 | 0 | 3 (left) |
| E, P14-T08 | `d4211709..ec451bd2`, re-reviews to `7942f25d` | ✅ | Approved on the second re-review | 0 | 2 (1 fixed; 2 the controller's, R13), then 1 in re-review 1 (R13 applied) | 7 (1 to 4 and 6 fixed; 5 and 7 left), then 1 in re-review 1 (fixed) and 2 in re-review 2 (left) |
| F, P14-T09 | `d4211709..5759e048` | ✅ | Approved | 0 | 0 | 3 (left) |
| A2, P14-T10 | `dbb9c794..3fc1a1ed` | ✅ | Approved | 0 | 0 | 5 (left; 5 a note for the final security review) |

- P14-T02: the first review found that an agent connection's delete never reached the account
  delete, so only the record went and the folder stayed (Important 1); `is_account` now routes
  the kind there. Fixed: the companion is looked for in the found program's folder itself, not
  through a one-entry search path (Minor 3); `start_agent_in`'s environment documented as coming
  from `start_request_in` only (Minor 4); the extra changelog fragment dropped (Minor 5). R9 wrote
  the budget raises and the four tests' pinned values; R10 kept the hint `npm` and put the row's
  npm package in a line beside the row. Left: `runnable` repeats the paths crate's executable
  check (re-review 1's Minor 2). After the merges, R14 changed the sidecar's two name checks on
  the default agent's environment, and `24057444` makes the delete routing test save an agent
  connection only where the system offers the kind (Windows refuses it).
- Lane A: the delete's second question promised the Trash while the folder went for good
  (Important 1); the kind's question now ends "remove its folder for good anyway?". Fixed: a found
  program not yet allowed says so (Minor 1); a multi-line root value in the fixed config is
  refused (Minor 2); a failed removal puts the record back (Minor 3); the sign-out asks the
  first-run question only inside its run path (Minor 4). Left: the first-run question names the
  row's command, not the companion (Minor 5; `settings.rs` is no lane's); `live` asked by the
  folder's name, equal to the id today (Minor 6); the wording test built on Unix only (the
  re-review's Minor 1).
- Lane B: a saved default-agent connection showed "Agent" and could be handed to another agent
  (I-1); a new form opened from a focused button took no focus (I-2); both fixed. I-3, two earlier
  tests red on the list's constant "Sign in…", went to R12 and then R13 (lane E). Left: the
  new-session dialog keeps 1.3.0's line while the rows load (M-1); the `p14-agent-connection`
  scene opens on the chat (M-4, for the browser checks).
- Lane C: clean. Left: a read whose visible end is one character that also starts the code is
  held until the next read or the exit (Minor 1); a kept tail is shown at exit, as in 1.3.0
  (Minor 2); a gzip or zstd byte-array dictionary is decompressed twice by the guard (Minor 3);
  the turn observer still works out a count the source makes unused (Minor 4). Its `power_linux.rs`
  fakes gained a `cat` and `typos.toml` the split fake code, both named as mechanics.
- Lane D: clean. Left: the interrupted line's busy mark is not reset after a start, so a second
  interruption in the same mounted line leaves its buttons doing nothing (Minor 1); the error is
  not tied to the buttons' descriptions (Minor 2); the keep-awake rows' guard around a mock-less
  listener (Minor 3).
- Lane E: "Start again" in the agent guide did not end the old tab first (Important 1, fixed); the
  full UI suite was red on 93 earlier tests that press "Sign in…" and expect the panel at once
  (Important 2), closed by R13's helper `chooseWhere` in 29 files, no expectation changed. Fixed:
  no spec id in a comment, an honest chooser sign-out ("Could not sign out; try again."), each
  "Check" described by its entry, an own row asking again when its guide ends, index keys. Left:
  every signed-in connection row asks the profile list for its kind (Minor 5); no "Signing in…"
  while an agent connection's tab is open (Minor 7); the demo's sign-in steps live in two files
  R13 did not name (re-review 2's Minor 1); a guard on a field the type requires (Minor 2).
- Lane F: clean. Left: a declined tab question answers "The sign-in tab was not opened" as an
  error (Minor 1, for lane E's line); a `const` table handed out by reference (Minor 2); the tab's
  private folder made before the refusals (Minor 3).
- Lane A2: clean. Left: the start reads the environment with a call that panics on a variable
  that is not valid text (Minor 1); a delete between two reads answers "Unknown profile" instead
  of the deleted-connection line (Minor 2); two refusal texts repeated (Minor 3); the core layer
  does not assert the default agent's configuration folder (Minor 4); the connection's folder and
  fixed config are written before the program's consent, with no program run (Minor 5, a note for
  the final security review). Its Windows gate was left to the hosted `ci/p14-a2` run before the
  merge.

## The probe (P14-S1)

Spike [S17](../spikes/s17-release-1-3-1-probe.md), the only place other agents' programs ran (R1,
R4, R5). Installs: one image built on `peroun-linux` with each program in its own prefix, and on
the macOS host only the rows with a file-storage forcing, into a `/tmp` prefix with a throwaway
package cache and home; nothing global, no `sudo`. Every run had a throwaway home, configuration
and cache folders, a recording browser opener, and no sign-in completed, no code typed, no model
request. The sign-in starts asked the vendors for real device codes; those codes stayed in the
`/tmp` logs, never in the repository.

| Round | Commit | Runs | Result |
| --- | --- | --- | --- |
| 1 | `625c9e18` | 18 on Linux (plain, with a Secret Service, with the forcing), 4 on macOS in a sandbox that denied the security server | `codex-acp` with `codex` passes on Linux; `kimi` passes rules 1, 3, 4 and 5 on Linux, rule 2 only signed out; `gemini` fails 2 and 3, `copilot` 1, 2 and 4, `opencode` 1, `qwen` 2 and 3, `vibe-acp` 2 and 3. Nothing passes on macOS: without the security server no program can make a TLS request, so rule 3 cannot be seen |
| 2 | `aee86e58` | macOS under R5 (the security server allowed for TLS trust, the security agent, `/usr/bin/open`, `/usr/bin/security` and the owner's home denied; file storage forced); the times and sizes of the keychain files recorded before and after each run, never opened, with a 90 s control window first in each batch | `codex-acp` with `codex` passes on macOS (the device-code start prints an address and a code; a fake key goes to `auth.json` in the folder; `codex logout`; the keychain unchanged in two batches). `kimi` passes on macOS, rule 2 by its runtime signed-out answer and its source's signed-in line and credential file name (MIT, read in place). `gemini` fails 2 and 3, and 5 on macOS: `login.keychain-db`'s time changed in its first run (size equal) and not in the second, cause not shown. `qwen` fails 2 and 3 |

The probe's concerns went into the spec's amendments: the companion (`program`), the fixed
config key, the status's exit-code rule and signed-out line, the program's own opener, a started
`codex` sign-in removing the stored one at once (A5's refusal), and `kimi`'s status following the
config entry its sign-in writes ([Known limits](#known-limits)).

## Gates

| Check | Commit | Result |
| --- | --- | --- |
| `cargo xtask check` (macOS) | to be filled at release | to be filled at release |
| `cargo xtask linux` | to be filled at release | to be filled at release |
| `cargo xtask windows-check` | to be filled at release | to be filled at release |
| `cargo xtask check --fast` | every commit | The commit hook passed on each lane's, P14-T02's and P14-T07's commits |
| Hosted CI, Linux, Windows and macOS: lanes A, A2, C and F, the Windows-only tests | `ci/p14-*` | to be filled at release |
| Product-name sweep of every line added since `e8de4e0c` | to be filled at release | to be filled at release |
| `brew style` on the rendered cask, on a machine with Homebrew's gems | to be filled at release | to be filled at release |

## Bundle and binary

The lanes measured with the gate's encoder against their bases: P14-T02 173,181 B (−21 B against
its 100 B share, from 1.3.0's 173,202 B); lane D +95 B of its 200 B share (173,276 B); lane B no
code on the first chunk (+16 B of hashed chunk names only); lane E 0 B (173,196 B after its last
round, the same raw bytes; `AccountSignIn` 5,070 B of 5 KiB, `SignInGuide` 3,093 B of 4 KiB,
`SignInChooser` 2,507 B of 4 KiB); lanes A, A2, C and F 0 B. R9 set `AccountSignIn` 5 KiB,
`ProfileForm` 6 KiB, `SignInGuide` 4 KiB, `NewSessionDialog` 4 KiB and the new `SignInChooser`
4 KiB. The cap of 173,610 B is the gate.

| Part | Budget | 1.3.0 | 1.3.1 |
| --- | --- | --- | --- |
| Initial JavaScript, gate's encoder | 173,610 B | 173,202 B | to be filled at release |
| Initial CSS, `gzip -9` | 20 KiB | 10,697 B | to be filled at release |
| Grown and new lazy chunks | `AccountSignIn` 5, `ProfileForm` 6, `SignInGuide` 4, `NewSessionDialog` 4, `SignInChooser` 4 KiB | `AccountSignIn` 3,641 B | to be filled at release |
| Lazy chunks without a budget | none | none (108 budgets) | to be filled at release |
| The installers, per target, file sizes only | within +2 % of 1.3.0's | the published v1.3.0 files ([plan-13.md](plan-13.md#bundle-and-binary)) | to be filled at release |

## Browser checks

On the demo build, headless, with the served page policy as a response header: the `p14-*`
scenes, `settings` (Connections unfolded, the form with "Agent" open on each choice), `chat`, the
new-session dialog with an agent chosen, the chooser opened from each place and walked by keyboard
alone, and the 1.3.0 scenes, in light and dark, at 1280×800, 900×700 and 1280×1200. Results, the
fix wave and the shots: to be filled at release (review shots stay in `/tmp/peroun-1-3-1-shots/`).

## Cross-lane tests

New in `app/ui/tests/p14-release/` (the commit: to be filled at release):

- `an_agent_connection_from_form_to_session`: the form saves an agent
  connection, the connections list names the agent, and the new-session dialog lists it for that
  agent only.
- `the_default_agent_never_sees_an_agent_connection`: the default select, the new-session
  dialog for the default agent and the start card list none.
- `a_refused_resume_on_a_connection_keeps_the_line`: an interrupted record of a session
  on an agent connection whose start is refused keeps the line with the error.
- `four_agents_side_by_side` (R6, the release's first priority): from the
  new-session dialog, the default agent on a subscription connection, `codex-acp` on a folder
  connection, `copilot` and `gemini` on "Use my settings" start one after another while the
  others run; four sessions show live at once, each with its agent and profile in its start
  request.
- `every_sign_in_leads_to_the_chooser` (R7): the "Use my settings" row, a connection's
  row, an own row, the form, "Sign in somewhere else…", the start card and a connection session's
  sign-in card each open it, focused where pressed.

Beside them, R6's two layers from the lanes: the sidecar's `agents-side-by-side.test.ts`
(P14-T02) and the core's `agents_side_by_side.rs` (lane A2), with the own tab's
`agent_own_sign_in.rs` (lane F). The core tests of lanes A, A2, C and F run on the hosted runners
of all three systems: to be filled at release.

## Final review

Four reviewers, fresh: UI (lanes B, D and E against the spec, accessibility, budgets), core
(lanes A, A2, C and F; the Review Focus; clippy; the Windows build), spec (the spec, the plan,
the tasks, this record and the README against what was built; the product-name sweep) and
security (A4's environment on every call, the sidecar's included and its launch limits; consent
before every program a connection runs; the tab keys; the fixed config's link, mode and read-back
rules; A6's link-safe removal; the chat sign-in refusal and a deleted connection's resume; L9's
hostile files; L10's zeroing). Verdicts, the fix wave and the re-review: to be filled at release.

## Dependency updates

Every open pull request of the dependency bot joins the release with its commits, never squashed
(the owner's rule R9 of Plan 12), so each closes when the owner's merge puts its commits on
`main`. Listed through the forge's REST API, unauthenticated, on 2027-01-02 from
`lane/p14-t07-c`: three open, all from 2026-12-31 and all in 1.3.0 already
([plan-13.md](plan-13.md#dependency-updates)), so recorded only:

| Pull request | Updates | In 1.3.1 |
| --- | --- | --- |
| #13 `ci: Bump taiki-e/install-action from 2.91.7 to 2.91.12` | the CI action that installs the test tools | Its commit `194e994f` is in 1.3.0 (merged `a91bb45d`), and so on `lane/p14-int`; nothing to merge |
| #14 `build: Bump the npm group with 3 updates` | `typescript` 7, `jsdom` 31 and the list view's patch release | Its commit `f1af1b28` is in 1.3.0 (merged `783016b1`, adapted in P13-T07); nothing to merge |
| #15 `build: Bump the cargo group with 2 updates` | `parquet` 60.3.0 and the `zstd` it needs | Its commit `7337f75a` is in 1.3.0 (merged `7534d59a`, the guard rebuilt in P13-T06); nothing to merge |

- None newer was open. The list is read again before the final review; a pull request opened
  later joins as B1 says, and one opened after the tag waits for the next release (to be filled
  at release).

## Rulings

Made by the controller while the probe, the design and the lanes ran, under the owner's
delegation (`R1` to `R14`, short; the spec's amendments hold their details):

- R1: the owner approved installing the other agents' programs and shipping account connections
  for other agents in 1.3.1; installs only in a container or a `/tmp` prefix, each run with a
  throwaway home and configuration, never the owner's home, keychain or accounts, never a
  completed sign-in, no browser opened.
- R2: Plan 13's rulings stay binding where they apply (R5's account rules, R16 and R17's test
  mechanics).
- R3: the scope is P11-T10's seven rows, the eleven Minors 1.3.0 left and every open
  dependency-bot pull request.
- R4: the probe's systems: Linux runs in the `peroun-linux` image with a Secret Service inside;
  macOS only from a `/tmp` prefix with file storage forced; no Windows probe, so `systems` lists
  only where a row passed.
- R5: probe round 2: macOS runs may use the system's security services for TLS trust, with the
  keychain files' times and sizes recorded (any change fails rule 5); `kimi`'s signed-in line and
  credential file may come from its public source, read only; a `fixed_config` key written into
  the connection's own folder; an account spec may name a companion program.
- R6 (the owner's, top priority): sessions of the default agent's subscription, `codex-acp`'s,
  `copilot`'s and `gemini`'s run side by side, each signed in to its own subscription: the rows
  that pass get a folder of their own, the others the agent's own sign-in; a cross-agent test
  with fake programs; the form says per agent which kind it offers and why.
- R7 (the owner's): every Sign in opens a chooser of where to sign in, naming each entry's kind
  and, for an agent not installed, why it is not offered; keyboard and screen reader; lazy.
- R8: L7 drops Ctrl+Q from Q1 off macOS (docs only); agent connections are removed for good on
  delete and on a folder-clearing sign-out, link-safe, never the Trash; a second sign-in on a
  signed-in `codex-acp` connection is refused.
- R9: the budget raises `AccountSignIn` 5, `ProfileForm` 6, `SignInGuide` 4 and
  `NewSessionDialog` 4 KiB (with `SignInChooser` 4), written by P14-T02's fix round with only the
  four tests' pinned values changed; the first chunk's cap unchanged.
- R10: `codex-acp`'s install hint stays `npm`; its npm package is named in a line beside the row.
- R11: P14-T02's one-line compile changes in lane B's `ProfileForm.tsx` and lane E's
  `AccountSignIn.tsx` accepted; those lanes build on them.
- R12: two earlier tests pick only the rows' buttons now that Connections has a list-level
  "Sign in…"; no expectation changed (folded into R13).
- R13: R7 and Decision 18 stand; earlier tests that press Sign in get a shared helper that
  chooses where, `agentsAccountRows` in their mocks and the card's "no Sign in" checks narrowed to
  leave out "Sign in somewhere else…"; the demo may add the chooser step; no expectation changed.
- R14: the sidecar's two name checks on the default agent's environment read the sidecar's own
  value, since the gate's test home sets those variables for every test; the leak check by
  folder value unchanged.

## Agent programs read and probed

For a later release to check again (Decisions 4 and 15, DR-F Minor 5): the version of each
agent program S17 installed on 2027-01-02, which is the version whose public documentation spec
O1 read that day, the sign-in command Peroun runs with the documentation line behind it, and what
S17 observed. Vendor pages are not linked here (their addresses carry product names).

| Row | Version read and probed | Kind | Sign-in Peroun runs | Documentation line behind it | What S17 observed |
| --- | --- | --- | --- | --- | --- |
| `codex-acp` | 2.18.0 (`@agentclientprotocol/codex-acp`), with the companion `codex` 0.180.0 | A folder of its own on Linux and macOS; its own sign-in on Windows (DR1) | `codex login --device-auth`; status `codex login status`; sign-out `codex logout` | No page read for the folder kind: the companion's commands as S17 ran them; the Windows step "Open the address and enter the code it shows." and "Run `codex logout`." follow them (DR1) | An address and a one-time code, then a wait, with no opener call; a started sign-in removes the stored `auth.json` at once; status exit 1 "Not logged in", exit 0 with a fake key; the key in `auth.json` in the folder with the file storage forced; not run on Windows |
| `kimi` | 2.12.0 (`@moonshot-ai/kimi-code`) | A folder of its own on Linux and macOS; its own sign-in on Windows (DR1) | `kimi login`; status `kimi provider list`; sign-out by clearing the folder | Its protocol's terminal sign-in method (`args ["login"]`), and its public source (MIT, read only) for the signed-in line `managed:kimi-code  type=kimi` and the file `credentials/kimi-code.json`; no sign-out command documented | An address with the code, the code again and its 30-minute expiry, then a wait; it calls the system's opener, not the browser variable; signed out "No providers configured."; no sign-out command (`kimi logout` prints the main help); not run on Windows |
| `copilot` | 1.0.129 (`@github/copilot`) | Its own sign-in | `copilot login` | The documented sign-in `copilot login`; sign-out `/logout` typed in the agent; the token kept in the system keychain or a plaintext config; its protocol method names the same command | `copilot login --device-code` printed the address and the code, then waited, and called both the browser variable and the system's opener; no status command; no sign-out outside its screen |
| `gemini` | 0.74.1 (`@google/gemini-cli`) | Its own sign-in | `gemini` (its own screen) | Its screen's sign-in with your account, or `/auth`; no status command and no sign-out documented. The same page says the program was replaced by a successor for unpaid and personal-plan users from 2026-06-18 | Its screen started without a sign-in prompt within 20 s with no input; no sign-in subcommand; its protocol's account method is a browser flow inside the agent |
| `opencode` | 1.19.6 (`opencode-ai`) | Its own sign-in | `opencode auth login` | Its protocol method "Run `opencode auth login` in the terminal"; sign-out `opencode auth logout`, from S17's runs | A provider picker that needs input; `opencode auth list` "0 credentials"; `opencode auth logout` "No credentials found"; the sign-in file in one fixed data folder |
| `qwen` | 0.36.1 (`@qwen-code/qwen-code`) | Its own sign-in | `qwen` (its own screen) | Its screen, or `/auth`; `qwen auth` removed; no status or sign-out documented | A "Connect a Provider" menu that needs input; `qwen auth` says "(removed)" |
| `vibe-acp` | 3.2.10 (`mistral-vibe`), programs `vibe` and `vibe-acp` | Its own sign-in | `vibe --setup` (the companion `vibe`) | `vibe --setup`; `/login` in a session; the sign-in kept in the system's key store or an environment file | S17 ran `vibe-acp --setup`, which printed no readable text within 20 s; `vibe logout` exit 0 "You are already signed out." |

## Manual checks added

The "Release 1.3.1 (1.3.1)" list in
[P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md): on macOS and Linux, a `codex-acp`
connection (with `codex` installed) and a `kimi` one with a test account the owner chooses,
signed in through the guide, read signed in, a chat session on each in its folder with the
owner's own agent setup untouched, signed out and deleted (the folder gone, not in the Trash),
and no new keychain item for either agent, the sign-in file in the connection's folder instead;
on Windows, the "Agent" select offering only own sign-ins (`codex-acp` and `kimi` among them)
and a stored folder connection showing its line and deleting with no run; the start area after
"Check again" with Node.js installed; a resume refused while offline keeping the interrupted
line; and "About Peroun shows 1.3.1" once at its end.

## Known limits

- A folder of its own only for `codex-acp` and `kimi`. The five other rows fail an isolation
  rule at run time (`gemini` rules 2 and 3, and 5 on macOS; `copilot` 1, 2 and 4; `opencode` 1;
  `qwen` 2 and 3; `vibe-acp` 2 and 3) and sign in their own way instead: one account per agent,
  in the owner's setup. A row comes back when a new version of its program passes a new probe;
  S17's table is where to start.
- Windows has no folder kind: there was no Windows host for a runtime probe (R4). `codex-acp` and
  `kimi` use the agent's own sign-in there (DR1), with commands not probed on Windows and checked
  only by the hosted runner's fake-program tests. A folder connection stored by another system
  shows "Connections for this agent are not available on this system" and offers only Delete.
- A connection's past sessions are not in the history list: the other agents list their sessions
  through their own program in the owner's setup. A session made on a connection shows while it
  is open and resumes from its record, which keeps its connection.
- `kimi`'s status reads the configuration entry its sign-in writes, not the token: an expired or
  revoked sign-in reads signed in until a run fails (S17's round 2 concern 1).
- `codex`'s file storage is forced by a key Peroun writes into the connection's folder
  (`cli_auth_credentials_store`); a later `codex` that renames the key would store in the
  keychain. The probe's rule 5 runs again whenever a row's program version changes (Decision 4).
- A chat run of `codex-acp` under `CODEX_HOME` was probed only to `initialize`, so a token
  refresh during a run was not observed (DR-F Minor 9).
- `codex` may keep a tool server's sign-in in the system keychain (`mcp_oauth_credentials_store`,
  not forced); Peroun passes no tool servers to it (DR-S-M5).
- The agent's own sign-in shows a status only where the agent answers one over its protocol
  without a browser; most own rows read "Unknown" with "The agent shows its sign-in in its own
  screen." (Decision 17). Peroun never signs an own row out; the row shows the agent's own way.
  A second account of `copilot` or `gemini` needs the agent's own switch (Decision 13).
- `gemini`'s documentation page says the program was replaced by a successor for unpaid and
  personal-plan users from 2026-06-18; the row and the probe ran 0.74.1. A subscription served by
  the successor needs a new row.
- The probe's rule 5 is strict against background keychain writes: in `gemini`'s first macOS run
  `login.keychain-db`'s time changed (size equal) while the control windows stayed unchanged, and
  the second run saw no change; the cause was not shown. The two passing rows were unchanged in
  both batches, but a passing row's re-probe hit by such a write would fail.
- A `codex` sign-in started over a signed-in connection would sign it out at once, so a second
  sign-in is refused (A5); to change accounts, sign out first.
- From the lanes' reviews, not changing what a user sees unless named: while an agent
  connection's tab is open its row shows no "Signing in…" and a closed guide comes back only
  through the chooser (lane E, Minor 7); a declined tab question reads "The sign-in tab was not
  opened" as an error (lane F, Minor 1); an interrupted line interrupted again while its tab stays
  open leaves its buttons doing nothing until it is mounted again (lane D, Minor 1); a read ending
  in one character that also starts a sign-in code is held until the next read, so an idle
  program's prompt can show one character short within 4 KiB of the attach (lane C, Minor 1); the
  first-run question for `codex-acp`'s companion names the row's command (lane A, Minor 5); a
  connection's folder and fixed config are written before the program's consent is asked, with no
  program run (lane A2, Minor 5); the start reads the environment with a call that fails on a
  variable that is not valid text (lane A2, Minor 1); the new-session dialog keeps 1.3.0's line
  while the rows load (lane B, M-1).
- The eleven Minors 1.3.0's final review left are closed and leave this list
  ([plan-13.md](plan-13.md#known-limits)):
  - UI M1, the start area's first Node answer: `c6beabe3` (L1).
  - UI M2, the line dismissed before its resume: `62e98da4`, `b52fd924`, with P14-T02's resume
    promise `df47b3b9` (L2).
  - UI M3, Settings' keep-awake note read once: `d7556483`, `39405962` (L3).
  - UI M5, a description naming a missing mark: `d29e3f3c` (L4).
  - Core M1, the chat count's race: `ce0515b4`, with P14-T02's `chat_source` `21e52bad` (L5).
  - Core M2, an echo on an open line: `57478785` (L6).
  - Core M4, Ctrl+Q off macOS: Q1's amendment line in the 1.3.0 spec, in P14-T07's docs commit
    (L7, R8).
  - Core N1, a Windows repaint split across two reads: `57478785`, `fdf2d366` (L8).
  - Security M2, the dictionary's decoded size: `0845232b` (L9).
  - Security M3, freed copies of the echo: `57478785` (L10).
  - Security, re-review, the Linux hold's `/bin/cat`: `675085b8` (L11).
- 1.3.0's known limits hold unless this list replaces them ([plan-13.md](plan-13.md#known-limits)).

## Release

| Step | Result |
| --- | --- |
| Gates on `lane/p14-int`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`, the hosted runners' results | to be filled at release |
| Bundle and binary tables, the product-name sweep, `brew style` on the rendered cask | to be filled at release |
| The bot's pull requests | #13, #14 and #15 are in 1.3.0 already; none newer was open on 2027-01-02 (see [Dependency updates](#dependency-updates)); read again: to be filled at release |
| Browser checks, one wave of fixes | to be filled at release |
| Cross-lane tests, green, on the hosted runners too | to be filled at release |
| Final review (UI, core, spec, security), one wave of fixes, re-review | to be filled at release |
| `cargo xtask changelog 1.3.1`, the fragments deleted, version 1.3.1, task statuses | to be filled at release |
| Dry run on `release-dry/1.3.1`, then the branch and the finished `ci/p14-*` branches deleted | to be filled at release |
| `release/1.3.1` pushed, `v1.3.1` tagged on it | to be filled at release |
| Release workflow publishes "Peroun 1.3.1" | to be filled at release |
| The release is a pre-release and not the latest; `releases/latest` still answers v1.2.0 | to be filled at release |
| The remote `main`, the tap, the bucket and the README's download links | Stay on 1.2.0 until the owner checks and merges (the release rule) |

## The owner's steps after the check

1.3.0's steps come first, as [plan-13.md](plan-13.md#the-owners-steps-after-the-check) lists
them:

1. Merge `release/1.3.0` into `main` by a fast-forward or a merge commit, never a squash or a
   rebase; the `mark-latest` job then marks v1.3.0 latest, and the bot's pull requests #13, #14
   and #15 close once `main` holds their commits.
2. Then, on the owner's word, the controller fills the tap (`Casks/peroun.rb`) and the bucket
   (`bucket/peroun.json`) at 1.3.0 from the release's `SHA256SUMS`, for the owner to push, and
   points the README's download links and install commands at 1.3.0.
3. `brew style` on the rendered cask, on a machine with Homebrew's style gems, before the tap is
   pushed.

Then 1.3.1's:

1. Run the P2-T16 "Release 1.3.1 (1.3.1)" rows, with the test account the owner chooses for the
   `codex-acp` and `kimi` connections.
2. Merge `release/1.3.1` into `main` after `release/1.3.0`, by a fast-forward or a merge commit,
   never a squash or a rebase; `mark-latest` then marks v1.3.1 latest. It holds 1.3.0's commits,
   so merging it alone also closes #13 to #15; a bot pull request merged into 1.3.1 later closes
   the same way (to be filled at release).
3. Then, on the owner's word, the tap and the bucket at 1.3.1 from its `SHA256SUMS`, and the
   README's download links and install commands at 1.3.1.
4. `brew style` on the rendered 1.3.1 cask before the tap is pushed.

## Open: maintainer

- The P2-T16 "Release 1.3.1 (1.3.1)" and "Release 1.3.0 (1.3.0)" rows on a real desktop, on each
  system, and the earlier lists not yet run.
- The owner's steps above, after the check.
- A folder of its own for the five other rows, and on Windows: each when a new version of its
  program, or a hosted Windows probe with a throwaway user, passes the rules.
- A per-connection listing of a connection's past sessions, when the owner asks.
- Owner-side, parked: the winget submission, the apt repository and the private-word references
  run.
