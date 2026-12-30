# Plan 11 verification (1.1.1 release)

The gates, measurements and browser checks are filled in from `lane/p11-int`; the rows marked "to
be filled at release" come from the final review, the release gates, the dry run, the tag and the
release workflow.

- Date: 2026-12-30, and the release
- Machine: a macOS arm64 machine; Linux in the `cargo xtask linux` container and on the hosted
  runner; the Windows build through `cargo xtask windows-check`, and the Windows-only tests on the
  hosted runners; the demo build in the test browser driver's two headless engines, served with
  the framework's served page policy, with no visible browser and no app window
- Commit range: `v1.1.0..v1.1.1`, Plan 11's own commits `git log 5eec7046..v1.1.1`: the design on
  `lane/p11-design` (`409de629`, the review fix round `30a13a75`, the re-review's fixes
  `992b0654`), the probe P11-S1 (`4e732d71`, `b43ddd66`, its amendments `304b5ef9`), which
  `lane/p11-int` was made from, the blind tests and the interfaces (P11-T02, clean at
  `111b6fe8`), lanes A to E merged into `lane/p11-int` (to `b4a525d1`), P11-T09's two parts
  (xlane `835e195e`, demo `fb907e4c`, merged at `d779631e`), this record's commit `57c0550d`,
  R7's `1ef3ce8b`, the final review's fixes on `lane/p11-fx` (from `25047563`), and the release
  commit `69672799`, which the tag `v1.1.1` names
- Plan: [plan-11-release-1-1-1.md](../plans/plan-11-release-1-1-1.md); spec:
  [release 1.1.1](../specs/2027-01-12-release-1-1-1.md); tasks P11-S1 and P11-T02 to P11-T09
  under the umbrella [P11-T01](../tasks/P11-T01-release-1-1-1.md), with
  [P11-T10](../tasks/P11-T10-account-connections-for-other-agents.md) holding the account
  connections for other agents (1.2.0)
- Version: 1.1.1, on top of 1.1.0, unsigned
- The release rule (the owner's, binding): v1.1.1 is tagged on the remote branch `release/1.1.1`
  and published by the release workflow as a pre-release that is not the latest; the remote
  `main`, the tap, the bucket and the README's download links and install commands stay on 1.0.0
  until the owner merges. `release/1.1.0` and `v1.1.0` are never touched. Every `release/*`
  branch is kept, under the ruleset "Protect main and release branches".
- The owner's rule held throughout: the active window stays where it is. No app binary was run,
  no browser window opened and no `open -a` used; checks that need a real window are rows of
  [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md). The installed agent program ran
  only in P11-S1, under its sandbox and temporary folders, with fake sign-in services and fake
  tokens on the machine and no real sign-in (R2 lists its deviations); every test runs fake agent
  programs under the isolation helper's temporary home, configuration folder and credential
  store, and nothing signs in, opens a browser or reaches the owner's home.

## Features

The owner's three faults, one feature and one stuck sign-in from a day on 1.1.0, as the spec's
twelve items, each fixed at the cause the spec's Research and P11-S1 found.

| Group | Tasks | What the user gets |
| --- | --- | --- |
| A native sign-in on any agent version | P11-T03, T04 | "Sign in…" runs the default agent's own login out of sight on any version whose help lists `login` and `status`, with the choices that help lists; the agent opens the browser itself, and the panel closes on its own once the agent's status reads signed in, also when the sign-in finished elsewhere; "Use my settings" and every account connection read "Signed in", "Not signed in" or "Signing in…", "Unknown" only without a readable answer |
| The code, given in Peroun | P11-T03, T04 | A folded "The page shows a code instead?" part with four steps: where the code is, the field "Paste the code" with "Paste" (fills it; Enter sends it), what happens next, and the printed address with "Copy address", named as the page that shows a code; a refused code's alert with "Start again"; a text that is not a code is never sent |
| The terminal, last, with a guide | P11-T03, T04 | Where the agent's help offers no sign-in commands or the login asks something Peroun does not know, a sign-in tab with the guide "Finish signing in in the terminal" beside it: each step, the address the tab printed, a field for the code typed at the tab's prompt, "Show the terminal", "Start again", "Close"; `/login` first for an agent with no login command; it closes once the status reads signed in |
| The stuck sign-in | P11-T03, T04 | One sign-in per connection: a second "Sign in…" shows the one waiting; the status ends a waiting run or tab once signed in; a `Couldn't log in:` line reads as failed |
| "Open the page again" | P11-T03, T04 | Restarts the login so the agent opens a new automatic page; Peroun opens no address itself, and "Copy" left the waiting line |
| Account connections name their agent | P11-T03, T04 | "Subscription account (default agent)" and "Organization account, SSO (default agent)", their hint naming the default agent's command; saving one runs no program, and its row reads "Not signed in" until "Sign in…" |
| "Sign in" for an MCP server | P11-T05, T06 | A problem row that needs a sign-in offers "Sign in": the agent's `mcp login` in a tab for a configured server, the agent itself with a `/mcp` hint for a plugin's server; the server reconnects in every open session when the tab ends cleanly, and "Sign in through the agent" follows a login that ended otherwise; a failed row keeps "Reconnect" |
| A current problem list | P11-T06 | Needs-sign-in problems reconnected on "Check now", a sign-in tab's end, the window's focus and a periodic ask, spaced per server and session, so a sign-in made anywhere (`/mcp` in a terminal included) clears the rows; "Not checked yet" no longer shows under problems |
| Other folders back in one step | P11-T07 | "Other folders: N hidden" with "Show all" under the session list, and the row "Other folders" with "Show" in Settings, bring the whole hidden group back, collapsed, in every window |
| A calm first start | P11-T07 | With no agent history yet, the status bar reads "0 sessions" alone and the list "No sessions yet"; indexing starts once the folder appears |
| Hiding activity bar buttons | P11-T08 | A right click on the activity bar, or Shift+F10 on a button, opens "Activity bar buttons", a checklist in the bar's order; unticked buttons hide, all show by default, the choice is kept and followed by every window; Settings always stays, Plugins and MCP shows while it has a problem, a hidden button's view stays reachable by its keys and menus |
| The release | P11-T09 | Demo scenes, headless checks, cross-lane tests, the README, this record and 1.1.1 under the release rule |

P11-T02 added every interface before the lanes started: the new commands over stubs
(`account_sign_in_code`, `account_sign_in_tab_code`, `account_sign_in_tab_state`), the answer
fields `TerminalOpened.login` and `LoginOpened.via` and the `codeRefused` phase, the limit
constants and their mirror in `releaseLimits.ts`, the pty tap `PtyHub::open_command_tapped`,
`OpenTerminal.focus`, `ext_mcp_login`'s `agent` argument, the checkbox kind in `ContextMenu`, the
lazy stub modules and their budget files, and the removal of `account_sign_in_open` (spec A4). No
lane changed a frozen file; lane B's two demo strings and one button name in a P11-T02 test file
were ruled (R5, R6).

## Tasks

Blind tests came first for P11-T02 to P11-T08, each from its task file, merged before the lanes
built against them; each lane's test author retired its lane's stub tests. Commits are listed in
the order made.

| Task | Lane | Blind tests | Feature | Fixes in review |
| --- | --- | --- | --- | --- |
| P11-S1 Release 1.1.1 probe | 0 | — | `4e732d71` (fixtures), `b43ddd66`, `304b5ef9` (amendments) | — |
| P11-T02 Interfaces and room | 0 | `b27f3033`, `68eb4563` (merged `0e6400cf`) | `237db98a`, `c54dd1e9`, `111b6fe8` | — (clean first review) |
| P11-T03 The sign-in in the core | A | `9b5887c3`, `388c4224` (merged `0ecd1532`, stubs retired `b64679e3`) | `6cbdcfab`, `c4246c50` (unix-only helpers build on Windows), `deb8ae2e` | — (clean first review) |
| P11-T04 The sign-in in the page | B | `e9e5081a`, `9c81cacf` (merged `1ba3c8ce83e9e0e41d4fc7e5910279b30c23d174`, stubs retired `3261906b`) | `b6036236`, `350df31f`, `0eb75d66` (R5), `34500365`, `2f334df6` | `8a174a5f`, `eb2c6ac0` (R5), `c74b7bc2`; `6c4fc704` (R6) |
| P11-T05 An MCP server's sign-in in the core | C | `f49cfc25` (merged `25faefd8`, stubs retired `10561e7b`) | `eb97f8ad` | — |
| P11-T06 Sign in from the problem list, and a current list | C | `229a701e` (merged `97125445`) | `b97a79f0`, `ddff59e1`, `86301802`, `048e0ca0`, `ab524c73`, `9241519c` | — |
| P11-T07 Other folders back in one step, and a calm first start | D | `d619a356`, `d7e35571`, `c2746ca2` (merged `ac662505`), `1ef3ce8b` (R7) | `df14cead`, `c7d3650b`, `1283cf3c` | `3687cbf4` (R4's zero-byte route), `dfd2cc7d` |
| P11-T08 Hiding activity bar buttons | E | `22073b38` (merged `4e2f939d`, stubs retired `0e229bdb`) | `afc6d02c` | — (R3) |
| P11-T09 Verification and 1.1.1 | — | — | xlane `835e195e`; demo `d6d544e7`, `23907013` (F1), `fb907e4c` (README shots); this record `57c0550d`; the release commit `69672799` | The final review's wave on `lane/p11-fx`: `25047563`, `6154b8d3`, `7703179a`, `da1a11c7`, `723ad382`, `016980ea`, `c4d0fbab`, `5cc87434`, `e22b1f06` ([Final review](#final-review)) |

The lanes merged into `lane/p11-int`: C `85d20783`, D `dba85acb`, E `5b5ff66c`, A `9607ed08` and
B `b4a525d1`; P11-T09's parts at `cb060ac1` (xlane) and `d779631e` (demo). P11-T01 is the
umbrella: the spec, plan and tasks and the design review rounds on `lane/p11-design`. The build
ran as one workflow of 29 agents with no error.

## Probe facts

P11-S1 ran before any lane, on macOS arm64 and in the Linux gate's container (`--network none`),
with the agent in temporary folders under a sandbox profile that denied every outbound connection
but loopback, the owner's agent files, the keychain and the launch services, `BROWSER` a
recorder, and fake sign-in services on `127.0.0.1`
([spike S15](../spikes/s15-release-1-1-1-probe.md)). Its rulings, P1 to P15 in the spec's
Amendments from P11-S1, in short:

1. Four agent versions ran (the installed one, 1.1.0's known one and the newest published were
   one version; two earlier builds on the machine and the stable tag were added), with one help
   text: `auth --help` with `login` and `status` in its `Commands:` list decides the route (P1,
   P15).
2. A build's first run took up to 4,082 ms on macOS (later runs 32 to 188 ms), so
   `ACCOUNT_HELP_MS` is 21,000 ms; the same cold run beyond 1.1.0's 5 s version check explains a
   known version reading "Unknown" (P2, E5).
3. The paste prompt is `Paste code here if prompted >` with one space and no line end, in pipes
   and in a pty, on every version (P3, E2); the hidden run stays in pipes, where the agent takes
   the browser's hand-back while its prompt waits (P4).
4. Item 3's cause is two logins waiting at once (P5, E3): the page the owner approves ends its own
   login while the other one, on screen, waits at its prompt; 1.1.0 never asked the status for a
   version outside its list. H1, H2 and H4 did not reproduce. H1's part: the browser can hear
   success while the save fails, and the agent then prints `Couldn't log in:` and exits 1.
5. The printed address carries only the challenge; the state is only in the address the agent
   hands to `BROWSER`, so no binding of a code to what Peroun reads is possible: the shape check
   adds exactly one `#`, Paste only fills the field and Enter sends it (P6, E1, E3).
6. After a code the agent prints `Login successful.` or a `Couldn't log in:` line, and never
   prompts again after a code with `#` (P7); it prints no words when the browser does not open
   (P8).
7. The status is JSON by default: `loggedIn`, `authMethod` and, after a browser sign-in,
   `subscriptionType`; beside a waiting login it took 66 to 84 ms and harmed nothing (P9, E4). A
   status in an empty folder writes into it, so a missing or empty account folder reads "Not
   signed in" without a run (P10, E6).
8. `mcp login` exists in every version and runs only in a terminal; it refuses a stdio server and
   every form of a plugin's server name, so a plugin's server signs in through the agent with
   `/mcp` (P11, E7).
9. A session sees a sign-in made by another process only after a reconnect, and a reconnect
   called no opener, so automatic reconnects are on (P12, E8).
10. The main headless engine reads the clipboard only when granted, the second refuses every read
    (P13, E9).
11. The first chunk measured 169,600 B at `5eec7046`, a reserve of 3,610 B; every lazy budget held
    (P14, M1, M2).

## The owner's findings: causes and fixes

| Finding (1.1.0) | Cause | Fix |
| --- | --- | --- |
| 1. An MCP server that needed a sign-in offered only "Reconnect", which failed; after a sign-in with `/mcp` in a terminal the rows stayed; "Not checked yet" showed under them | Every problem row had one button, "Reconnect", also for a needs-sign-in server, and a reconnect cannot sign in; a session's agent reads a server's sign-in only when it reconnects it, and the watcher only asked; the list's "Not checked yet" followed the folder's own check, not the problems (R4, P11-S1 E8) | P11-T05: the core's sign-in route, `mcp login <name>` in a tab or the agent with a `/mcp` hint (P11). P11-T06: "Sign in" on needs-sign-in rows, the server reconnected everywhere when the tab ends cleanly, "Sign in through the agent" otherwise; needs-sign-in problems reconnected on Check now, focus and the periodic ask (P12); "Not checked yet" only without problem rows |
| 2. Adding a subscription account started the default agent at once, without asking; it should work for any agent | A saved account connection's row asked its status at once, so the agent program ran for a connection that had never signed in; the kinds did not name the agent they sign in to (R3) | P11-T03: a missing or empty account folder reads "Not signed in" with no run (P10). P11-T04: the kinds read "(default agent)" with a hint naming its command; saving starts nothing. Account connections for other agents are the owner's later release (P11-T10, 1.2.0) |
| 3. A hidden "Other folders" group could not come back as a group | "Hide all" hid each session one by one; the group then had no row, and the only way back was "Show hidden sessions", one session at a time; Settings listed hidden repositories, not the group (R5) | P11-T07: "Hide all" keeps the group's ids; "Show all" under the list and "Show" on Settings' "Other folders" row bring the whole group back in one step, in every window |
| Feature 1. Hide activity bar buttons from a right-click checklist, all shown by default, then the last choice | The bar drew six fixed buttons, and the context menu had no checkbox kind (R7) | P11-T08: the "Activity bar buttons" checklist through `ContextMenu`'s checkbox kind (P11-T02), kept in `peroun.activityHidden` and followed by every window; Settings always stays, Plugins and MCP shows while it has a problem |
| 4. Signing in to the default agent: the browser said all was well, but the terminal Peroun opened stayed at "Paste code here if prompted >", the row read "Unknown", a notice said Peroun "did not recognise this sign-in", and the status bar said the projects folder was not found | 1.1.0 knew one agent version, asked `--version` within 5 s and, for anything else (a cold first run takes about 4 s, P2), read "Unknown" with no status and no hidden run, so "Sign in…" went straight to the terminal with a plain notice (R1); the terminal's printed address is the page that shows a code (E1), and Peroun offered no field for it; the stuck wait itself was two logins waiting at once, the approved page ending the other login while the one on screen waited (P5); a fresh machine had no projects folder yet, which the index reported as an error (R6) | P11-T03: the route from the agent's help, the status from its fields on any version, a status poll that ends a waiting run or tab once signed in, one sign-in per connection, `Couldn't log in:` read as failed, codes into the waiting run or a sign-in tab once at its prompt, "Open the page again" as a new run. P11-T04: the panel's code part, the guide beside a sign-in tab, "Signing in…" on every row of the connection. P11-T07: no error while the projects folder is missing |

The verification round's own findings:

- At 900×700 the guide's 380 px at the top right covered a new sign-in tab's paste prompt; below
  1,100 px wide it now sits at the bottom right (`23907013`, a test in
  `tests/demo/release111-fixes.test.ts` failing on the unfixed rule). The spec's Section 3 said
  "at the top right of the window"; its amendment V2 now records the rule below that width.
- The guide's "Start again" left the ended sign-in tab, with the same title, beside the new one;
  it needed a close on `workspace/terminalOpener.ts`, frozen until the merge. Fixed in the final
  review's wave (`723ad382`).
- No cross-lane bug was found.

## Gates

| Check | Commit | Result |
| --- | --- | --- |
| `cargo xtask check` (macOS) | `b4a525d1`, `5eb00625`, the release commit `69672799` | Pass in 1,009.9 s on `b4a525d1`, first try: nextest 2,466 passed, 54 skipped, then 166 passed, then the page policy run's 3; Vitest 712 files, 2,477 tests; sidecar 83 files (1 skipped), 522 passed, 6 skipped; bundle budget ok; `agent tests` ok; coverage floors met (`app/src-tauri` 81.5 %, `peroun-git` 92.8 %, `peroun-notify` 95.3 %, `peroun-edit` 86.3 %, `app/ui` 95.6 % lines, sidecar 97.7 % lines). On `5eb00625` all steps passed in 670.0 s. On the release commit `69672799` all steps passed in 925.6 s: nextest 2,468 passed, 54 skipped, then 166 passed (136 in the coverage pass), then the page policy run's 3; Vitest 724 files, 2,509 tests; sidecar 83 files (1 skipped), 522 passed, 6 skipped; bundle budget ok (the first chunk 166.0 KB); the same coverage floors met at the same figures |
| `cargo xtask linux` | `b4a525d1` | Pass in 1,374.2 s, first try: nextest 2,462 passed, 54 skipped, then 167 passed, then the page policy run's 3; Vitest 712 files, 2,477 tests; sidecar 522 passed, 6 skipped; every coverage floor met (`app/src-tauri` 81.6 %, `peroun-notify` 95.6 %, `peroun-edit` 87.9 %) |
| `cargo xtask windows-check` | `b4a525d1`, the release commit `69672799` | Pass on `b4a525d1`, and on `69672799` in 15 s (warm cache); also passed in each Rust lane (P11-T02, T03, T05, T07) and in P11-T09's xlane part (1 min 22 s) |
| `cargo xtask check --fast` | every commit | The commit hook passed on each lane's and each P11-T09 part's commits (6.5 to 11.0 s) |
| Hosted CI, Linux, Windows and macOS, the account, MCP sign-in and Windows-only tests | run 52798286086 on `b4a525d1`, 52814316705 on `5eb00625`, 52820529258 on the release commit `69672799` | Run 52798286086: Linux passed; the macOS job was not acquired by a runner; Windows failed three `index_first_start` tests, which compared a folder with the canonical base while the helper's folders are not in the `\\?\` form, so R7 changed the test's mechanics (`1ef3ce8b`, the assertion unchanged). The two cross-lane Rust tests carry no `cfg` and run on all three hosted runners; the Windows tab tests rely on the console host turning the core's `\r` into a line the fake reads (P11-T03's tab tests too). Run 52814316705 on `5eb00625`: Linux and Windows passed, Windows with the `index_first_start` tests, so R7 holds on the hosted runner; the macOS job got no runner and was cancelled. Run 52820529258 on `69672799`: Linux, Windows and macOS all green |
| Private-word `references` | `b4a525d1`; the run with the private list is the maintainer's | The full check passed `references` without the private list |
| Product-name sweep of every line added since `5eec7046` | `69672799` | Pass for app and demo text, the changelog and the README. The four model and agent names, as P3-T18 searches them, hit 154 of the 17,943 lines `git diff 5eec7046..69672799` adds (the lock files and the notices left out, as the references step leaves them): 73 in the probe's recorded frames in `fixtures/release-1-1-1/`, 30 in `app/src-tauri` (the account reader's `claude.ai` values and `CLAUDE_CONFIG_DIR` names, the tests' `claude auth` and `claude mcp login` commands and `.claude.json` names), 8 in `app/ui` and 43 in the spec, the plan, the probe records, the task files and this record. In `app/ui/src` the one hit is the profile form's hint, which names the command `claude` in a code span (A23); the other 7 are tests asserting no brand name (`tests/demo/release111-scenes.test.tsx` among them). `CHANGELOG.md` and the README have none. A wider pass for vendor, model, cloud and agent names finds 11 lines: in `app/ui/src` only the stylesheet property `cursor`; elsewhere the tests' brand guards, a test's console cursor query, and the key source `ANTHROPIC_API_KEY` the agent reports, in a fixture, its generator and the probe record. Outside code spans one line of the probe record quotes the agent's own sign-in hint (`Run claude auth login`); none is app or demo text, and nothing was changed |

## Bundle and binary

The 1.1.1 sizes are of the gate's build of `b4a525d1` (`target/ui-dist`); P11-T09's later commits
change the demo, the tests and the guide's lazy stylesheet only.

| Part | Budget | 1.1.0 | 1.1.1 |
| --- | --- | --- | --- |
| Initial JavaScript, gate's encoder | Plan 9's cap 173,610 B, kept; allowances P11-T02 100 B, lane E 350 B (R3, was 300 B), lane B 50 B (R5), lane D 0 B by R4's zero-byte route, every other lane 0 B; reserve at least 3,000 B | 169,600 B (P11-S1 M1 at `5eec7046`; `gzip -9` gives 169,395 B) | 166.0 KB in the gate's line on `b4a525d1`, so 169,933 to 170,035 B, within the cap with about 3,600 B to spare; the lanes measured +7 B (P11-T02), +339 B (lane E), +48 B (lane B) and 0 B (lane D, after R4); `gzip -9` gives 169,744 B (+349 B); on the release commit `69672799` the gate's encoder measures the first chunk (`index-mmt36fMk.js`) at 170,007 B (166.0 KB in the gate's line), +407 B over 1.1.0 and 3,603 B under the cap |
| Initial CSS, `gzip -9` | 20 KiB | 10,559 B | 10,559 B (the new stylesheets are lazy) |
| New lazy chunks | `SignInGuide` 3 KiB, `activityMenu` 2 KiB | — | `SignInGuide` 2,216 B (its CSS 0.44 KB by the build's line), `activityMenu` 772 B |
| Grown lazy chunks, budgets kept | `AccountSignIn` 4, `ProfileForm` 4, `ContextMenu` 2, `otherFolders` 3, `mcpRecheck` 2, `SettingsView` 5, `ExtensionsView` 30 KiB | `gzip -9`: `AccountSignIn` 2,346, `ProfileForm` 2,403, `ContextMenu` 739, `otherFolders` 1,026, `mcpRecheck` 1,484 B; the gate's encoder (M2): `SettingsView` 4,177, `ExtensionsView` 19,762 B | `gzip -9`: `AccountSignIn` 3,501, `ProfileForm` 2,461, `ContextMenu` 764, `otherFolders` 1,421, `mcpRecheck` 1,872 (176 B under its line, the closest), `SettingsView` 4,452, `ExtensionsView` 20,072 B |
| Lazy chunks without a budget | none | — | none on `b4a525d1` (`bundle budget` passed) |
| The installers, per target, file sizes only, never run | none | the published v1.1.0 files ([plan-10.md](plan-10.md#bundle-and-binary)) | The published v1.1.1 files, bytes: `aarch64.dmg` 13,591,391; `x64.dmg` 14,571,231; `amd64.deb` 17,121,932; `arm64.deb` 16,572,360; `x86_64.rpm` 17,125,328; `aarch64.rpm` 16,583,953; `amd64.AppImage` 94,325,240; `aarch64.AppImage` 91,785,736; `x64-setup.exe` 11,145,732; `x64_en-US.msi` 15,757,312; `x64-portable.zip` 15,939,445 (in it `peroun-notify.exe` 205,312 and `peroun-reader.exe` 3,250,176). In `amd64.deb` `usr/bin/peroun-notify` 370,840 and `usr/bin/peroun-reader` 3,327,688; in `arm64.deb` 349,008 and 2,950,232 |

## Browser checks

On the demo build served headlessly from `127.0.0.1` in the test browser driver's two engines
(P11-S1 E9's, under `/tmp`, nothing installed globally or downloaded) with the framework's served
page policy as a response header (`target/served-policy.txt` from the page policy run on
`b4a525d1`): Plan 11's eight scenes with their three second views (`p11-sign-in-waiting`,
`p11-sign-in-code` and `&view=refused`, `p11-sign-in-guide` and `&view=no-login`,
`p11-connections`, `p11-mcp-sign-in`, `p11-other-folders` and `&view=settings`,
`p11-first-start`, `p11-activity-menu`), plus `chat`, `settings`, `p10-sign-in` and
`p10-account-sign-in` with its `first-run` view, in light and dark, at 1280×800, 900×700 and
1280×1200, with synthetic names served by the demo's mocked core. Every load a fresh browser
context.

- 96 of 96 loads pass after the fix (94 of 96 before it): each scene's steps finished, no console
  error, no page scroll, nothing past the window, no text cut, and no button, text field or select
  in the browser's own look; the dialog, the menu and the problem list inside the window.
- In both guide scenes the guide is clear of the terminal's input line and inside the window: at
  900×700 the guide is 508–888 × 180–668 px (the no-login view 284–668) and the prompt line
  365–623 × 135–150 px; at 1280 wide it stays at the top right (888–1268 × 32–520).
- A fresh `chat` load makes 30 requests and fetches neither `SignInGuide` nor `activityMenu`.
  `SignInGuide` loads only in `p11-sign-in-code` (on the disclosure) and `p11-sign-in-guide`;
  `activityMenu` only in `p11-activity-menu`, on the right click.
- With each scene open and while the checks pressed the new buttons, no request left the app's
  origin: 0 of 3,626, in both rounds. The presses: Paste with the clipboard permission granted,
  then Enter (the dialog closed, the row reads "Signed in (subscription)"); Paste refused (the
  main engine without the permission, and the second engine): "Peroun could not read the
  clipboard; paste into the field and press Enter." with the focus in the field; "Start again" on
  the refused code and "Open the page again" ("A new sign-in page opened; use that one."); "Show
  all" (the focus on the group's heading, collapsed) and Settings' "Show"; a checklist item (Search
  ticked again; the disabled Settings item keeps the menu open); "Sign in" on a row (the tab "Sign
  in: docs-search" with the login's lines) and "Reconnect" on the failed row.
- P11-S1's additions: a second "Sign in…" while one waits shows the first (the Settings row
  reads "Signing in…" with no "Sign in…", and "Show the guide" shows one guide and one sign-in
  tab), and the guide closes when the status reads signed in (5,325 ms after the code was sent,
  the 5 s poll).
- Fixed in one wave and shot again (`23907013`, F1 above): the guide at 900×700. Two concerns are
  recorded, not fixed: below 1,100 px the guide sits at the bottom right, not the spec's top right;
  at 1280 wide the top-right guide still covers the right part of the prompt row, where a long
  code typed in the terminal would wrap. The checklist's disabled item was pressed with the
  driver's `force` (the driver waits for an enabled element; the check script's, not the UI's).
- The demo cannot preset hidden activity bar buttons, since `activityPrefs.ts` reads its storage
  at import, before the demo writes it; the scene hides them through the menu, as a user would.
- The README's two new shots, at 1280×800 in light: `sign-in-code-light.png` (155,810 B, shot
  again with the new code step) and `mcp-sign-in-light.png` (86,614 B), each under 300 KB. Review
  shots of every scene view in both themes and of the guide at 900×700 stay outside the
  repository (`/tmp/peroun-1-1-1-shots/`).

## Cross-lane tests

Plan 10's `release_1_1_end_to_end.rs` and the earlier end-to-end tests run as they are. New in
`app/src-tauri/tests/release_1_1_1_end_to_end.rs`, with the fake program under the isolation
helper (`835e195e`): 2 run, 2 passed on macOS in four runs; it compiles and lints under `cargo
xtask windows-check`. The UI tests in `app/ui/tests/p11-release/` run the real App, the real MCP
panel and its watcher and pass among the gate's Vitest files. Each UI test was checked against a
one-line break of the code it crosses: each failed, then passed with the code restored. No
cross-lane bug was found.

- `a_sign_in_with_a_pasted_code_end_to_end`: lane A's hidden run for "Use my settings", signed out
  first with no run; the `url` event names the printed address; the code through the real
  `account_sign_in_code` once the run waits at the paste prompt; the fake reads exactly the code
  and a line end, signs in and exits 0; the events end in `done`, none holds the code; no tab and
  no page opened; an ended sign-in refuses a code; the status reads signed in; the login ran with
  the isolated home and configuration folder.
- `a_tab_sign_in_with_a_pasted_code_end_to_end`: an account connection's sign-in tab on a pty hub
  of its own (`login: true`); the tab state at the prompt names the address; the code through the
  core of `account_sign_in_tab_code`; the fake reads it once, prints "Finishing sign-in…", signs
  in and exits 0; the tab state reads ended, then "Not a sign-in tab"; the connection's folder
  reads signed in.
- `a_server_sign_in_reconnects_everywhere_end_to_end`: two sessions need a sign-in to a server, a
  third has another failed; "Sign in to docs-server" opens the tab in the first session's folder;
  nothing reconnects until the tab's clean end, then exactly the two sessions reconnect that
  server, the marker names only the failed one, and no session starts.
- `a_hidden_plugins_button_returns_with_a_problem_end_to_end`: Plugins and MCP hidden through the
  checklist comes back while a server has a problem, opens the problem list, and hides again after
  its Reconnect, with the stored list unchanged.
- `the_guide_starts_the_waiting_session_end_to_end`: a session waiting for an account connection's
  sign-in; the start card opens the sign-in tab and the guide; the guide's code goes through
  `accountSignInTabCode` on Enter; the next poll reads signed in, the guide closes and the card
  starts a new session that sends the kept first message once.

The Windows and Linux runs of the two Rust tests come from the hosted runners: both passed on
Linux and Windows in run 52814316705 (`5eb00625`) and on all three systems in run 52820529258
(the release commit `69672799`).

## Final review

Five reviewers read `lane/p11-int` against the spec and the plan's Review Focus, read-only: the
security, core, UI and platform lenses at `d779631e`, the spec lens at `1ef3ce8b`
(`v1.1.0..HEAD`).

| Lens | Verdict | Critical | Important | Minor |
| --- | --- | --- | --- | --- |
| Security | Approved | 0 | 0 | 3 |
| Rust core | Approved | 0 | 0 | 5 |
| UI | Changes needed | 0 | 3 | 7 |
| Platform | Changes needed | 0 | 1 | 2 |
| Spec and docs | Changes needed | 0 | 2 | 9 |

One wave of fixes on `lane/p11-fx`, from `1ef3ce8b`; each code fix has a test that failed first,
under `app/ui/tests/p11-fx/`:

- `25047563` (UI I1): the core sends `codeRefused` and then `failed` for the same login; the
  failed end now keeps the refused alert and "Start again", which restarts with the same choice
  when no run is left.
- `6154b8d3` (UI I2): the modal's focus trap skips controls inside `[hidden]` (and, where the
  webview has it, any the browser does not render), so the folded code part keeps Tab and
  Shift+Tab in the dialog.
- `7703179a` (UI I3): the activity bar's checklist is measured once drawn and lifted to stay in
  the window, for a right click low on the bar and Shift+F10 on Settings.
- `da1a11c7` (platform I1, core M3): when the guide's own status reads signed in while its tab
  still runs, one more tab-state call comes first, so the core writes its Ctrl+C.
- `723ad382` (the round's ended-tab finding, UI M4): the terminal opener gains `close`, and the
  guide's "Start again" closes the old tab once the new one opens.
- `016980ea` (spec I1, UI M1's question): the code steps read "Press Paste, or paste the code into
  the field, then press Enter." and "Press Paste, or paste it here, then press Enter:", by the
  spec's amendment V1; V2 records the guide's place below 1,100 px (spec M2). The deliberate text
  change updates the pins in `tests/p11-sign-in/harness.tsx` and
  `tests/demo/release111-scenes.test.tsx`.
- `c4d0fbab` (UI M1 to M3): after Paste the focus is in the field; a sent code moves it to the
  status line, a refused one to "Start again"; a refused tab code no longer also shows the ended
  line, which now has `role="status"`.
- `5cc87434` (UI M6, spec M1): a refused "Show all" in the session list shows "Peroun could not
  save this change."
- `e22b1f06` (spec M3 and M5 as amendments V3 and V4, M7, M8, M9; platform M1 and M2 as P2-T16
  rows): the docs.
- This record (spec I2 and M6): R7, its commit and the hosted run, and the five lenses.

Sizes after the wave, by `gzip -9` against `1ef3ce8b` built the same way: the first chunk
169,740 B to 169,760 B (+20 B); `AccountSignIn` 3,572 B of 4 KiB, `SignInGuide` 2,236 B of 3 KiB,
`activityMenu` 860 B of 2 KiB, `otherFolders` 1,452 B of 3 KiB.

Left open, each with its reason:

- Security M1 to M3 and core M1, M2, M4, M5: changes in the Rust core, outside this UI wave.
- UI M5 (a second window's code part never gets the printed address): the core would re-emit the
  kept `url` for a joined run.
- UI M7 (a second "Sign in" on a problem row opens a second login tab), and the earlier T06 M3
  and T08 M1.
- Spec M4 (a name the core refuses shows as a toast, not on the row): ruled as built, the toast
  kept.
- Spec M3's code route (`>=` in the tick) breaks P11-T06's blind tick test, which pins the
  150 s spacing; V3 records it instead. Spec M5 keeps P11-T05's 5 s (V4). Both ruled as built.
- Re-review UI M1: the tab guide's ended line mounts with its text, so it may not be announced.
- Re-review UI M2: a refused "Show all" keeps its alert and shows it again on the next hide.
- Re-review UI M3: after a code send that fails, the focus stays on the status line.
- Re-review platform 1: a tab that reaches its prompt after the guide's first signed-in read
  stays waiting.
- Re-review spec N1: after a refused code, the refused alert replaces the failed end and the
  ended line, which no amendment records.

A scoped re-review of `1ef3ce8b..4214769f` by three reviewers, read-only, with their targeted
Vitest runs passing: UI, platform and spec all Approved, none Critical or Important.

| Lens | Closed | Minor |
| --- | --- | --- |
| UI | I1 to I3, M1 to M4, M6 | 3 (left above) |
| Platform | I1, M1, M2 | 1 (left above) |
| Spec and docs | I1, I2, M1 to M3, M5 to M9 | 2: N1 left above; N2 fixed in this record |

The controller's rulings on the concerns the review left open, all as built: the MCP re-check
spacing of about 150 s (V3), the MCP help's 5 s timeout (V4), and the refused MCP server name as a
toast (spec M4, left above). Spec N2's fix: "Manual checks added" names the wave's Windows and
Linux rows.

## Rulings

Made by the controller while the design, the probe and the lanes ran, under the owner's
delegation, each with its cost if wrong in the ruling file:

- R1: the design accepted after the second fix round, with no third review, as Plan 10's R2.
- R2: P11-S1's deviations recorded, not repeated: one version print in the owner's environment,
  seven sandboxed print-mode prompts, one run stopped with SIGKILL, one control keychain search
  outside the sandbox, fake tokens in stand-in files (deleted), and a headless clipboard write of
  the fake code that may have reached the system pasteboard (the owner told).
- R3: lane E's first-chunk allowance 350 B (measured +339 B); one of P14's two trims could not be
  taken, since `groupPrefs.ts` follows every key's event.
- R4: lane D took the zero-byte route (the key spelled locally in `SettingsView`, `showOtherFolders`
  loaded on demand); its 20 B fallback allowance was not needed.
- R5: lane B renamed "Open again" to "Open the page again" in the demo's two places, its
  first-chunk allowance is 50 B (measured +48 B), and the one button name it changed in a
  P11-T02 test file is acknowledged, no assertion weakened.
- R6: lane B's demo test change also covers the 1.0 sign-in scene's waiting line, which no longer
  shows the printed address or "Copy".
- R7: P11-T07's blind test `index_first_start.rs` compares the canonical form of each isolated
  folder with the canonical base, since on Windows the helper's folders are not in the `\\?\`
  form while the base is; mechanics only, the assertion unchanged (`1ef3ce8b`, found by hosted
  run 52798286086).

## Manual checks added

The "Release 1.1.1 (1.1.1)" list in
[P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md), in that file's form, for a release
build on macOS, Windows and Linux, from P11-S1 (E3, E8, E9) and the lanes' reports: the rows for
every system first, then each system's own, and "About Peroun shows 1.1.1" once at its end. The
rows: "Use my settings" never "Unknown", also after the agent updated itself; a real sign-in from
Settings closing on its own; the code path with a real code, and Paste in each system's webview;
two sign-ins at once showing the first, and "Start again"; the terminal route with the guide, a
code through it, and a sign-in elsewhere closing it; an MCP server's "Sign in" from its row, a
plugin's server through `/mcp`, and a reconnect on focus that opens no page; the activity bar's
right click and Shift+F10, Settings' disabled item, Plugins and MCP back with a problem, and where
the focus goes when a key-opened menu hides its button; "Open the page again" and a refused code;
the guide in a narrow and a wide window, and the ended tab after "Start again"; the account kinds
and a save that starts no program; a `/mcp` sign-in clearing the rows; "Show all" and Settings'
"Show" with the owner's own list; and a fresh user account's first start. macOS: a sign-in whose
keychain save waits on a system question (spec A18, which P11-S1 could not see). Windows: a code
through the guide into a sign-in tab under the console host, an account connection's own
credential, a sign-in elsewhere ending a waiting tab with a `claude.exe` and a `claude.cmd`
install, and the browser staying open after a sign-in started with none open. Linux: the same in
a sign-in tab, with the credential in the connection's folder, and the browser staying open the
same way.

## Known limits

- "Open the page again" and "Start again" start a new login, so an earlier sign-in page no longer
  works; the panel and the guide say to use the newest page.
- An agent whose help words change goes to the terminal with the guide, not the hidden run, until
  Peroun reads its new words (P1); a help that hangs waits 21 s before "The agent did not answer;
  try again.".
- A hidden activity bar button's view is reached by its keys and menus; a hidden button whose view
  is open stays hidden. When a menu opened with Shift+F10 hides the focused button, the focus falls
  to the page.
- Below 1,100 px wide the guide sits at the bottom right; at full width at the top right, it covers
  the right part of the terminal's prompt row, where a long code typed in the terminal wraps.
- A real browser that never hands the sign-in back (a cause the probe's sandbox hides) still waits
  for Cancel or the 10-minute cap (P5). A save that waits on a real system prompt was not seen by
  the probe (a P2-T16 row).
- No code can be bound to its sign-in page (P6): a text with one `#` from the clipboard is sent
  when the owner presses Enter on it, and the agent then refuses it.
- An unreadable account folder reads "Not signed in"; a plan name outside the four the probe saw
  reads as a subscription, and the console's kind reads "Signed in" with no kind (P9).
- A plugin's MCP server signs in through the agent's `/mcp` steps, not a login of its own (P11);
  the first periodic reconnect lands about 150 s after a problem shows (V3), and periodic
  reconnects stop after five unchanged tries until a focus or "Check now". The MCP route's help
  runs within 5 s, so on a cold machine after an agent update the first "Sign in" may show the
  `/mcp` steps instead of a login tab (V4).
- The demo cannot preset hidden activity bar buttons (the app is unaffected).
- Account connections for other agents are the later release 1.2.0
  ([P11-T10](../tasks/P11-T10-account-connections-for-other-agents.md)); 1.1.0's own list stays
  in [P10-T20](../tasks/P10-T20-after-1-1.md).
- 1.1.0's known limits hold unless this list replaces them ([plan-10.md](plan-10.md#known-limits)):
  the default agent's sign-in no longer depends on a known version.

## Housekeeping

After the dry run, `release-dry/1.1.1` and the finished `ci/p11-int-b4a525d`,
`ci/p11-int-5eb00625` and `ci/p11-int-69672799` were deleted by their full refs; the older `ci/`
branches, not this plan's, were left. No `release/*` branch, `main` or tag was touched.

## Release

| Step | Result |
| --- | --- |
| Gates on `lane/p11-int`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`, the hosted runners' account, MCP sign-in and Windows-only tests | Pass (see [Gates](#gates)): `cargo xtask check` on `b4a525d1` (1,009.9 s), `5eb00625` (670.0 s) and the release commit `69672799` (925.6 s); `cargo xtask linux` on `b4a525d1` only (1,374.2 s); `cargo xtask windows-check` on `b4a525d1` and `69672799` (15 s); the hosted run 52814316705 on `5eb00625` (Linux and Windows passed, R7 holding; macOS got no runner) and 52820529258 on `69672799`, green on Linux, Windows and macOS |
| Bundle and binary tables, the product-name sweep | Filled from `b4a525d1` and the release commit `69672799` (see [Bundle and binary](#bundle-and-binary) and the sweep's row): the gate's encoder 170,007 B on `69672799`; the installers from the published files after release |
| Final review, one wave of fixes, re-review | Five lenses and one wave of fixes on `lane/p11-fx` and a scoped re-review by three lenses, all Approved (see [Final review](#final-review)) |
| `cargo xtask changelog 1.1.1`, the fragments deleted, version 1.1.1, task statuses | `69672799` (`chore(P11-T09): release 1.1.1`): `CHANGELOG.md`'s 1.1.1 section (Added, Changed, Fixed) from 6 fragments, which it deleted; version 1.1.1 in the 18 Rust manifests (the app and 17 crates), `tauri.conf.json` and the page policy control's copy, the UI's and the sidecar's `package.json`, with both lock files; P11-T01 to P11-T09 set `done` with their test and feature commits, and the progress table (the full check's `tasks` step ok); P11-T10 stays planned |
| Dry run on `release-dry/1.1.1`, then the branch deleted | Pass on `69672799` (run 52820538174): macOS, Linux x64, Linux arm64 and Windows built, publishing skipped; branch deleted (see [Housekeeping](#housekeeping)) |
| `release/1.1.1` pushed, `v1.1.1` tagged on it | `release/1.1.1` at `69672799`, pushed once before the tag, never forced; the annotated tag `v1.1.1` ("Peroun 1.1.1", tag object `c13864ca`) on the same commit |
| Release workflow publishes "Peroun 1.1.1" | Run 52831079402: all four builds and the publish job passed, first try. Read back: `SHA256SUMS` lists 11 files and checks the `aarch64.dmg`, both `.deb` files and the portable zip; the disk image's app reports 1.1.1 in both version keys and holds `peroun`, `peroun-key`, `peroun-mcp-env`, `peroun-notify` and `peroun-reader`, all arm64 and ad-hoc signed (the app was never run); both `.deb` files hold `usr/bin/peroun-notify` and `usr/bin/peroun-reader`; the portable zip holds `peroun-notify.exe` and `peroun-reader.exe` (sizes in [Bundle and binary](#bundle-and-binary)). The `aarch64.dmg`'s digest has one build provenance attestation on the hosting service, covering the 12 release files |
| The release is a pre-release and not the latest; `releases/latest` still answers v1.0.0 | Pre-release, not a draft; `releases/latest` answers v1.0.0. Pushing `release/1.1.1` ran `latest.yml` (run 52831065739, success), which marks the newest published pre-release that is an ancestor of `main`: none is newer than v1.0.0, so v1.0.0 stays the latest and the badge reads 1.0.0 until the owner merges |
| The remote `main`, the tap, the bucket and the README's download links | The owner tested 1.1.1 and asked for the release on 2026-12-30: `main` fast-forwarded to `release/1.1.1`, with one commit on top that points the README's Linux lines at 1.1.1 and records this; the mark-latest job marks v1.1.1 latest on that push. The tap (`Casks/peroun.rb`) and the bucket (`bucket/peroun.json`) were filled at 1.1.1 from the release's `SHA256SUMS` and committed; the owner pushes them. The apt repository and winget stay owner-run |

## The owner's steps after the merge

1. Merge `release/1.1.1` into `main` by a fast-forward or a merge commit, never a squash or a
   rebase, and the `mark-latest` job marks v1.1.1 latest. The merge makes v1.1.0 and v1.1.1
   ancestors of `main`; the job marks v1.1.1 only, the newest, and v1.1.0 stays a pre-release.
2. Then, on the owner's word, the controller applies the ready commit on `post/1.1.1` (the tap,
   the bucket, the README's download links and install commands at 1.1.1).

## Open: maintainer

- The activity bar's checklist shows no tick for a shown button, so it does not say which are
  hidden. A tick on each shown button is for a later release (the owner, 2026-12-30).

- The P2-T16 "Release 1.1.1 (1.1.1)" rows on a real desktop, on each system, and the "Release 1.1
  (1.1.0)" rows not yet run.
- The owner's steps above, after the manual test.
- From this round: the guide's place on narrow and wide windows; the run of `references` with the
  maintainer's private word list.
- After 1.1.1: account connections for other agents
  ([P11-T10](../tasks/P11-T10-account-connections-for-other-agents.md), 1.2.0), each after a probe
  of its sign-in; 1.1.0's list in [P10-T20](../tasks/P10-T20-after-1-1.md).
