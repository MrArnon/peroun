# Plan 10 verification (1.1.0 release)

The gates, measurements and browser checks are filled in from `lane/p10-int`; the rows marked "to
be filled at release" come from the release gates, the dry run, the tag and the release workflow.

- Date: 2026-12-29 to 2026-12-30, and the release
- Machine: a macOS arm64 machine; Linux in the `cargo xtask linux` container and on the hosted
  runner; the Windows build through `cargo xtask windows-check`, and the Windows-only and
  real-Trash tests on the hosted runners; the demo build in the test browser driver's headless
  engine, served with the framework's served page policy, with no visible browser and no app
  window
- Commit range: `v1.0.0..v1.1.0`, Plan 10's own commits `git log 9310764b..v1.1.0`: the design on
  `lane/p10-design` (`9310764b..853dea8c`, the review fix round `853dea8c..dc302633`, the
  re-review's fixes to `4be8f45d`), the probes P10-S1 (`8aad30fd`, `5c31bc58`, `e9dc299d`) and
  P10-S2 (`e164b95e..ae515315`), the interfaces (P10-T02, clean at `25ac74be`), the design merged
  into `lane/p10-int` (`53ddd4bc`), lanes A to O merged into it, the integration fixes, and P10-T19's
  four parts (latest `a264df5b`, integ `29b2bd47`, xlane `7dbfc23c`, demo `2012ecfd`), the final
  review's fix wave (to `3dc52e3e`), the Windows, Linux gate and coverage fixes (to `cc60173e`),
  the release commit `65e088d3`, two test fixes (`e4f4a455`, `84dc014c`) and this record's
  commit; the tag follows
- Plan: [plan-10-release-1-1.md](../plans/plan-10-release-1-1.md); spec:
  [release 1.1](../specs/2027-01-05-release-1-1.md); tasks P10-S1, P10-S2, P10-T02 to P10-T19 and
  P10-T21 to P10-T28 under the umbrella [P10-T01](../tasks/P10-T01-release-1-1.md), with
  [P10-T20](../tasks/P10-T20-after-1-1.md) holding what comes after 1.1.0
- Version: 1.1.0, on top of 1.0.0, unsigned
- The release rule (the owner's, binding): v1.1.0 is tagged on the remote branch `release/1.1.0`
  and published by the release workflow as a pre-release that is not the latest; the remote
  `main`, the tap, the bucket and the README's download links and install commands stay on 1.0.0
  until the owner merges. Every `release/*` branch is kept, under the ruleset "Protect main and
  release branches".
- The owner's rule held throughout: the active window stays where it is. No app binary was run,
  no browser window opened and no `open -a` used; checks that need a real window are rows of
  [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md). The agent program ran only in
  P10-S1 and P10-S2, with a temporary home and config folder, made-up keys and tokens and the
  local fake model service, and in P10-T27's end-to-end test against that service; every other
  test uses synthetic files, fake agents, fake git remotes on the machine, a fake consent, a fake
  Trash and a fake notifier, and no test shows a notification or a dialog. Since lane L's gate,
  every test that starts the agent runs under the isolation helper's temporary home.

## Features

The owner's four bugs and two features from a day on 1.0.0, the two leftovers from Plans 5b and
6b, six small fixes and the owner's seven later items, each bug fixed at the cause the spec's
Research found.

| Group | Tasks | What the user gets |
| --- | --- | --- |
| Plan feedback, tool details and task chips | P10-T14 | "Send and keep planning" on the plan card once text is typed, Enter sends and Shift+Enter adds a line, a hint under the box; "Show tool details unfolded" in Settings, "Unfold all tool details" and "Fold all tool details" per turn; a stop button beside each running task chip |
| The message box and the model list | P10-T15 | One toolbar row down to 180 px (below 300 px the mode pill shows its icon and the effort levels join the model menu); the box measured when its width changes or its tab is shown; the model list as soon as the agent answers, a pending pick shown as pending; slash commands matched by their descriptions after their names; a paste of text and an image keeps both |
| The plugins marker | P10-T16 | The marker's tooltip names each failed server and how many sessions it failed in, a click opens the MCP tab with "Problems in open sessions", servers a plugin or the agent added among them, one Reconnect reaches every problem session, and the marker clears once they all reconnect |
| Terminals | P10-T10, T11 | A terminal moved to another split or tab keeps its screen, prompt and colours at once; files dropped on a terminal, from the system or the tree, type their paths quoted for its shell (POSIX shells, fish, PowerShell, cmd), a control character refused; drops land where they were dropped on high-density displays |
| Diff lines | P10-T05 | Line colours across the longest line at every width; the Changes diff starts at the left when the file, the side or the width changes |
| Source control in Changes | P10-T03, T04, T06, T07 | Stage, unstage and discard by file, list and hunk (a discard first sends the version to the Trash); commit, amend, "Stage all and commit", "Commit and push"; branches listed, switched and created, a remote's too; push, publish, pull (fast-forward only) and fetch with ahead and behind counts; a step past two seconds shows "Stop"; a failure names its hook with its output, and a needed sign-in offers "Open a terminal here" |
| Files and folders, Save As | P10-T08, T09 | New file, new folder, rename, move (a drag onto a folder or "Move to…") and delete from the tree, by menu and keys; nothing replaced, `.git` and agent configuration paths refused, known and session folders and nested repositories never moved or deleted; a delete asks and goes to the system's Trash; open tabs and unsaved text follow; Save As (⇧⌘S, Ctrl+Shift+S) through the system's save dialog |
| Sign-in for the other agents | P10-T12, T13 | Settings → Agents shows each agent's sign-in state and signs in or out; "Sign in in a terminal" for agents whose method runs there, after a native question showing the exact command; a start card that signs in and starts again |
| The default agent's sign-in | P10-T24, T25 | Settings → Connections and the start card show "Use my settings"' sign-in state and sign in or out from a panel that runs the agent's own login hidden and finishes in the browser, with a terminal tab as the fallback; "Subscription account" and "Organization account (SSO)" connections with their own private folder; a default connection ("Default", "Make default"); a first run with nothing configured signs in from the start card and sends the first message after |
| File links in replies | P10-T17 | Labelled Markdown links to absolute, `~/` and `file://` targets, bare `file://` addresses, and names with `..`, spaces and several dots open in Peroun's viewer with the link menu, when the file is inside a known folder; others stay text, and "(outside your folders)" says why |
| Sessions from other folders | P10-T18 | Sessions from temporary, removed or unopened folders in one collapsed "Other folders" group, each with its folder's name; a session stays with the folder it started in; "Hide from the list", "Hide all" and "Show hidden sessions"; Peroun's own agent tests under a temporary home, enforced by a gate step |
| Agents in terminals notify | P10-T22, T23 | "Also notify for agent sessions in terminals" in Settings → Notifications writes two hook entries, shown with their file and backup first, that run the bundled `peroun-notify`; a tab whose agent waits or finished is marked "Needs you" or "Finished", counted in the status bar and noticed; "Also from other terminals" as a second switch |
| Plan limits | P10-S2, T26, T27, T28 | On a subscription the chat shows the limit with the least left beside the message box, warns when nearly used or reached, and lists every limit with its reset; Connections shows each connection's last values or "Usage-based: no plan limit"; only what the agent already reports, no request of Peroun's |
| The release badge | P10-T19 | A `latest.yml` job marks the newest published pre-release whose tag is on `main` as the latest, so the badge and `releases/latest` follow a merge |
| Housekeeping | P10-T21 | Merged local branches and worktrees gone, old build folders and scratch files removed, the Linux gate's build volume capped at 40 GB; the remote part at release |

P10-T02 added every interface before the lanes started: the core's commands over stubs, the
consent module and the Trash's types, the shared types and their defaults, `retargetViewer` and
`dirty.move`, the repository signal, the terminal targets, the moved `mcpWatch.ts`, the wires
through the frozen files, the limits files and budgets, and the move of the Markdown syntax out of
the first chunk (P10-S1 M1). P10-T26 was the only addendum to the frozen interfaces (the
plan-limit event kinds and their store). By ruling, lanes K, M, F and N each changed named lines in
frozen files: K re-exported the path seam in `app/src-tauri/src/lib.rs` (R14, `c4d987a6`), M added
the helper tests' JSON dev-dependency to `crates/peroun-notify/Cargo.toml` (R16, `5dae1bcf`), F
put the sign-in record into `agent/host.rs` and `agent/commands.rs` (R17, `77f40156`), and N
registered `account_sign_in_open` in `lib.rs` (R25, `9a639534`).

## Tasks

Blind tests came first for P10-T02 to P10-T18 and P10-T22 to P10-T28, each from its task file, on
a `tests/P10-*` branch merged before the lanes built against them; each lane's first implementer
retired its lane's stub tests. Commits are listed in the order made.

| Task | Lane | Blind tests | Feature | Fixes in review |
| --- | --- | --- | --- | --- |
| P10-S1 Release 1.1 probe | 0 | — | `8aad30fd` (fixtures), `5c31bc58`, `e9dc299d` | — |
| P10-S2 Plan limits probe | 0 | — | `e164b95e` (fixtures), `c7f3e6a1`, `610576d9`, `2f0f596e`, `ae515315` | — |
| P10-T02 Interfaces and room | 0 | `6774fb32`, `f347ce0e`, `cc42aeab`, `9c2e591c`, `c7366a83` (merged `08700377`) | `a9d38894` to `b9308023` (13 commits), `2f1c655b` (R8's test updates), `a97c19d0`, `a2a7aac2`, `25ac74be` | `8bd8dd56` to `bb41c10c` (10 commits, three rounds); `f188b790` and `ad91fad3` at integration |
| P10-T03 Staging and discarding in the core | A | `7f4ae0ad` (merged `9342c422`, stubs retired `6c00b3bb`) | `50d8eb58`, `de6a5de7`, `32feef3c` | `cc4353aa`, `2e7d7148`; `378344bd` at the final review |
| P10-T04 Commit, branches, push and pull in the core | A | `d079576f` (merged `f9d965c7`) | `3918e8ae`, `5dd28f21`, `d7f0df4a` | — |
| P10-T05 Diff lines and scroll in Changes | B | `755e1233` (merged `4098ebca`, stubs retired `0feac80d`) | `e1020a60`, `d712c05c` | — |
| P10-T06 Stage, unstage and discard in the Changes view | B | `c53fb8f6` (merged `97286a0a`) | `da6546de`, `54b82271`, `b2da09c8` | — |
| P10-T07 The commit box, branches, push and pull in the Changes view | B | `734594d1` (merged `4d583cdf`) | `e33927e3`, `e14e8efa`, `d9e47d59` | `4223d6eb` (two blind tests' mechanics), `5b397c4a`, `d642590d` |
| P10-T08 File operations and Save As in the core | C | `67dbc451` (merged `80227b35`, stubs retired `25916e78`) | `e9e103c4`, `d0ac7007`, `b7f8346b`, `39d47962` (the ADR) | `9a52fcaf`; `f41560b5` (ADR 0020) and `0cc8514a` at integration |
| P10-T09 File operations in the tree and Save As in the editor | D | `51b6d390` (merged `6e435aee`, stubs retired `8142da1e`) | `36c55c95`, `3270b41c` | `7e96373b`, `34ace057` |
| P10-T10 Terminals that keep their screen when moved | E | `3720398d` (merged `af2f7a76`, stubs retired `67d7cfe0`) | `beed3877cfa53589011fe247068ac1fe88fae270`, `6eb0c86a` (a harness release) | `41f9dc84`, `64d388af` (Windows, R27) |
| P10-T11 Dropping files on a terminal | E | `450d7830` (merged `c6abdcf6`) | `29dbe627c4c488fccc892fbd9831c5cbb8a2e892`, `ece71478`, `c334bd48` | `a70454be`, `351e122b` (fixture and harness mechanics) |
| P10-T12 Sign-in state, sign-in and sign-out in the sidecar and the core | F | `48b0accb` (merged `cb250ebd`, stubs retired `22f7df64`) | `fa4e44df`, `204ab7d3`, `98792448` | `652474fa`, `40995adc`, `77f40156` (three rounds, R17's host record); `d77b7cdf` at integration (R28); `ae312a8e` (Windows, R30) |
| P10-T13 Sign-in and sign-out in Settings and the start card | G | `40c963c7` (merged `e8600daaccc1caed70b19df778add31a5d222031`, stubs retired `4551abbd`) | `44417887`, `7439a0ce`, `849a3737` | — |
| P10-T14 Plan feedback, tool details and task chips | H | `f174947d`, `0a3312a8`, `ee738769` (merged `acdba2e8`) | `24018af2`, `9f6a94c4`, `8bfb1771`, `71e7fcde` | `d327a660` |
| P10-T15 The message box and the model list | I | `77da5382` (merged `21a4cd85`) | `f8808694`, `39693134`, `1407694f`, `705c220a`, `d567b352` | `bf69f75d`, `73195631` |
| P10-T16 The plugins marker explains itself | J | `3f8a7d68` (merged `af474f20`) | `12828ed6`, `85101410`, `a8c7e140`, `1c64d5c4` | `2ccf279b`, `574bf500`, `24bd33a5`, `b0edb5a6` |
| P10-T17 File links in replies | K | `02f36b92`, `0e05a054` (merged `8547a426`) | `2d48e127`, `0fd3b60f` | `c4d987a6`, `d9cbcd01`, `28369210`; `e66918e4` (Windows, R30) |
| P10-T18 Sessions from other folders | L | `0b4dff85`, `e335e7d4`, `35d2cd41` (merged `44a5e84c`) | `49a8bf06`, `c7d01d2f`, `3c80935e`, `55216c32`, `dfadb949`, `3b675010`, `5f901d78` | `a4153b1d` to `4f130cad` (7 commits, two rounds, R18's gate); `c873e2ee`, `e05a5ddf` at the final review |
| P10-T19 Verification and 1.1.0 | — | the latest job's tests (`ec017967`), the cross-lane tests (`076c12cd`, `dd4b98c1`) | the latest-release job (`147211e8`, merged `a264df5b`); the integration part (`9f360f95`, `37109746`, `64192770`, merged `29b2bd47`); the demo scenes (`f4ba596fbe4a3d3f46f3c71f87b24967acf94a53`) and the README screenshots (`80065024`), merged `2012ecfd`; the Windows coverage tests (`f7c4d68c` to `11539156`, 12 commits, merged `cc60173e`); the release commit `65e088d3`; this record | `30752e3f`, `fb89fdae`, `dc49ec5e`, `3dffc022` at integration; `2de3face` (xlane, merged `7dbfc23c`); `269797e3` and `2efc89e6` (demo); the final review's fixes (see [Final review](#final-review)); `7bb47f2b` and `0b3ff452` (the Linux gate); `84dc014c` (the demo test's teardown) |
| P10-T21 Housekeeping | — | — | the local part (no commit; see [Housekeeping](#housekeeping)); the remote part at release | — |
| P10-T22 The notify helper, its channel and the hook entries | M | `4e8a8129` (merged `f02554cd`) | `694aba15`, `c29628c9`, `d29b3b15`, `31df6245`, `62ae72c5` | `c09a26d6`, `85611cf2` (test mechanics), `5dae1bcf` to `12977344` (8 commits, R16's Windows pipe among them); `bb37c99c` at integration; `b36bad3d`, `965e645a` at the final review |
| P10-T23 Terminal attention and the settings switches | M | `5d33dc73` (merged `03ab121a`) | `b7b9cd08`, `7e38dad7`, `9a8e0c2c` | `225da5a7` (harness), `5d271589`, `3bda9a8c`, `3edf504c` |
| P10-T24 The default agent's sign-in in the core | N | `05127628`, `47199ef5` (merged `33ed25c6`, stubs retired `34f84258`) | `855459ad`, `66d62532` | `905669b5` (a test string), `195eed92`, `73808708`; `e4f4a455` at integration (R32) |
| P10-T25 The default agent's sign-in in Settings and the start card | N | `3732f4fe` (merged `d154d417`) | `67f88892`, `57792017`, `d5dc8971`, `c235c4ef` | `dfc8c09f`, `866e8ac8` (harness), `cbcec14b` to `d4704050` (7 commits, two rounds, R25) |
| P10-T26 Plan limits interface addendum | 0 | `f58d4ed2` (merged `6e42d731`) | `85b4868c`, `0a64e703`, `39e45ace`, `a8f3b809`, `74fe33b2` | `3bf0fd46`, `7c3dd479` |
| P10-T27 Plan limits from the agent's reports | O | `45566d38` (merged `0d9b5acf`, stubs retired `409550c9`) | `24b32f27`, `d2805536` | — |
| P10-T28 Plan limits in the chat view and Connections | O | `b5caf0a8` (merged `2bf4b25b`) | `73227934`, `f7cc4b92` | `eb6a926d` |

The lanes merged into `lane/p10-int` after `53ddd4bc` (the design merged into it): lane T26
`fc11f40b`, A `e409ad59`, C `99a7261c`, B `5ce621c3`, D `85038e06`, F `47800c4f`, G `49b996b4`, H
`a8843ff0`, J `1b234cb0`, K `232451c2`, L `7405bf7c`, I `72cc7d7c` and O `f598320f` in the first
wave (done at `f188b790`), then E `9fb74309`, M `105e7143` and N `cba27695`. P10-T01 is the
umbrella: the spec, plan and tasks and the design review rounds on `lane/p10-design`.

## Probe facts

P10-S1 ran before any lane, on macOS arm64 and in the Linux gate's container, with the agent in
temporary folders under a sandbox profile that denied every outbound connection but the local fake
model service, git under a temporary home and configuration, and the `trash` crate only in the
container ([spike S13](../spikes/s13-release-1-1-probe.md)). P10-S2 ran beside P10-T02 under the
same rules, with a recorder on `127.0.0.1` refusing every request meant elsewhere
([spike S14](../spikes/s14-plan-limits-probe.md)). Their rulings, in short:

1. M1: the gate's encoder measures the first chunk on `main` at 172,851 B, so the room under the
   173,610 B cap was 759 B, not 939 B; P10-T02 moved the Markdown syntax extensions after the first
   paint (−6,122 B), which left about 5,890 B with every planned wire and lane prototype in.
2. M2: four new budget files (`ContextMenu` 2 KiB, `agentsApi` 1 KiB, `markdownGfm` 8 KiB,
   `targetLink` 3 KiB) and `dirty` raised to 2 KiB; `turnFold` and `otherFolders` need budgets of
   2 and 3 KiB.
3. E1: `trash` 5.4.2 with its default features; on macOS through `NsFileManager` (no automation
   prompt, no "Put Back"); a link is trashed as a link on every system; on Windows the Recycle Bin
   refuses what it cannot keep and nothing is deleted outright; on Linux "Put Back" works from the
   `.trashinfo` files.
4. E2: `RENAME_EXCL` on APFS and `RENAME_NOREPLACE` in the container refuse an existing file or
   folder; a case-only rename succeeds; no change to the design.
5. E3: git never names a failing hook, so Peroun names it from the step; `pull --no-rebase
   --ff-only` only fast-forwards whatever the configuration; `GIT_TERMINAL_PROMPT=0` and a new
   session with input closed fail a needed sign-in at once, which gives the sign-in line;
   `git apply --cached` must run in the top folder (from a subfolder it skips the path and exits
   0); a process group stopped after 2 s ends git, the hook and its child and leaves no lock.
6. E4: the agent starts a plugin's server twice at a session's start and never again; asking the
   status again never clears a failure, only a reconnect in that session does; so a reconnect
   reaches every problem session.
7. E5: the protocol's `auth/status`, `logout`, the agent's `auth` capability and the terminal
   sign-in method are all stable; the account shown is the active one's label.
8. E6: a terminal's element moved into another parent, parked 10 s off-screen and moved back keeps
   its rows and colours with no redraw, in both headless engines.
9. E7: drop positions are CSS pixels on macOS and Linux and need dividing by the pixel ratio on
   Windows only; the terminal library brackets a paste; the renderer's address filter turns
   `file:///…` and drive letters into an empty `href`, so file links are read before it.
10. E8, E8b: the new keys are free (⌥⌘N, ⇧⌥⌘N, F2, ⇧⌘S and their Ctrl forms); every system's save
    dialog asks before replacing a file.
11. E10: the agent's `Notification` and `Stop` hooks run for a permission prompt, an idle wait and
    each turn's end, with Peroun's two variables unchanged; Plan 8's editor writes and removes the
    two entries leaving the file byte for byte as before.
12. E11: Peroun's own index on this machine, counts and folder kinds only: 328 sessions in 172
    groups, 141 in temporary folders, 40 started elsewhere than their folder; the new grouping
    explains every group the owner reported.
13. E12: the default agent signs in, out and reports its state by its own `auth` commands with no
    menu; its folder follows `CLAUDE_CONFIG_DIR`, and on macOS its keychain entry is named per
    folder (read from the shipped code, about 85 % sure), so account connections stay on macOS; a
    session that is not signed in answers before any model request and keeps the first message.
14. S2 L1: limit events come only under a subscription sign-in; the windows come from the event's
    `unifiedWindows` as shares of 1, the top level adds the claimed window; an event means a
    change; `rejected` is the limit-reached signal; per-model weekly limits carry no share.
15. S2 L2 and L3: the kind of access reads from the account answer (`apiProvider`, `apiKeySource`,
    `tokenSource`, `subscriptionType`), which makes no request; nothing free gives the windows
    before the first reply, and the experimental usage method stays unused.
16. E9: the rows that need a real desktop are P2-T16's "Release 1.1 (1.1.0)" list.

## The owner's bugs: causes and fixes

| Bug | Cause (the spec's Research) | Fix |
| --- | --- | --- |
| 1. The plan card's feedback box had no send | "Keep planning" already sent the typed text, but nothing said so, Enter added a line and "Approve" dropped the text without a word (R1) | P10-T14: the button reads "Send and keep planning" once text is typed and sends the trimmed text; Enter sends (not while an input method composes), Shift+Enter adds a line, an empty box sends nothing; a hint under the box says where the text goes |
| 2. A red dot on the plugins icon that nothing explained, and stayed after a reconnect | Nothing asked a server's status again after the session's start, and a reconnect asked again only its own session; the MCP tab listed only configured servers, so a plugin's or the agent's own server had no row to mark; the tooltip named no server (R2); and the agent never restarts a failed server by itself (E4) | P10-T16: `mcpWatch.ts` keeps each session's rows; the lazy `mcpRecheck` asks again 3 s after each start frame, every 30 s while a problem remains and on focus, at most 8 sessions at once; Reconnect reaches every problem session; the tooltip names the servers ("Plugins and MCP: plugin:notes-kit:search failed in 2 sessions"), a click opens the MCP tab, whose "Problems in open sessions" rows list servers added by a plugin or the agent |
| 3. A terminal moved to another split stayed blank and lagged | A moved tab mounts again in its new pane; the terminal object was disposed on unmount and a new one made, and the core sends a pty's output once, so the new terminal had nothing to show until the shell printed again (R3) | P10-T10: one live terminal per pty in `terminalAttach.ts`; on unmount its element is parked in an off-screen holder for `TERMINAL_PARK_MS` (10 s) and the new pane takes it back with its buffer and colours, resizing only when the size differs; the host has the theme's background from the first render. On Windows the console's start-up cursor query is answered once in the core (`41f9dc84`, `64d388af`) |
| 4. Diff line colours in a fixed band, and the code scrolled sideways | The diff's grid column `minmax(100%, max-content)` is exactly as wide as the visible area, so text past it overflows its line box; the figure kept its sideways scroll when the file or the width changed (R4) | P10-T05: `minmax(max-content, 1fr)` in `ui/diff.css`, so every line box is as wide as the longest line (the chat's diffs too); the Changes diff resets its scroll on a new file or side, and a resize observer resets it when the width changes |

The owner's later items had causes of their own too: a reply's `file://` link and a drive letter
reached the page as an empty address because the renderer's default filter drops schemes it does
not allow, and a bare `file://` address was never a link (E7; P10-T17 keeps file targets with its
own address rule and resolves them in the core over the known folders); 126 session groups of
temporary folders came from end-to-end tests that started the agent with the owner's own home
(P10-T18's isolation helper and the gate's `agent tests` step, and grouping by the folder a
session started in); and the badge reads the latest release, which skips pre-releases, while
nothing marked a merged pre-release latest, so 1.0.0 stayed a pre-release and the badge on 0.12.0
(R12; P10-T19's `latest.yml`, also dispatched by the release job, since a release published with
the workflow's own token starts no other workflow).

The verification round found causes of its own, each fixed on `lane/p10-int`:

- The start card's sign-in for a session that is not signed in never showed: the default agent's
  backend (`sidecar/src/claude/backend.ts`) called `signalAccount` with mapped error events, which
  never carry the raw frame's type, instead of each raw message (`9f360f95`, with a test over the
  recorded frames).
- `peroun-notify` measured 0 % and then 60.5 % in the coverage step: the helper's tests clear its
  environment, which dropped the coverage profile variable, so none of the helper's runs counted
  (`64192770`, R29; 95.3 % after).
- On Windows the helper's tests failed because every nextest process shares the user's one pipe
  name; they run one at a time in a nextest test group (`bb37c99c`).
- A Linux-only failure of `terminal_sign_in_uses_the_recorded_method`: the test went on after the
  first of two sign-in events the fake sends at once (R28, `d77b7cdf`).
- Three lazy chunks shared by two lanes had no budget (`repoSignal`, `accountApi`,
  `terminalTargets`; `30752e3f`, `3dffc022`); the session bus library moved to its fixed releases
  for RUSTSEC-2026-0740 and RUSTSEC-2026-0724, and its exception left `deny.toml` (`fb89fdae`,
  notices `dc49ec5e`); a file operation test module built where it
  has no test failed the Linux gate's lint (`0cc8514a`).
- In four panes at 900×700 the chat header's actions ran past the pane (`269797e3`), and the demo's
  branch switch dropped a local branch's prefix (`2efc89e6`).
- On the hosted Windows runner `agents_describe` failed when the known-folder lookup answered
  nothing for a missing roaming folder (`ae312a8e`), and a file opened through the administrative
  share keeps the share's form as its canonical path (`e66918e4`) (R30). Then `app/src-tauri`
  measured 79.6 % and 79.7 % on Windows, under its 80 % floor, because many of its tests ran on
  Unix only; the coverage tests made 19 test files reach that code on every system (merged
  `cc60173e`, no floor lowered and no source changed; 81.3 % on macOS after).
- The Linux gate: `cargo metadata --offline` in the reader's tree test missed a crate only other
  targets build, absent from the container's registry (`7bb47f2b` fetches every target's crates
  first), and the container's home is the temporary folder itself, where the isolation rule
  refuses a root on purpose (`0b3ff452` sets `TMPDIR` inside it).
- On the hosted Ubuntu runner `account_sign_in::a_bad_address_falls_back` failed once: the
  harness copied the fake agent program while other test threads forked, and Linux refuses to run
  a file a child holds open for writing (ETXTBSY; 451 of 3,000 in a probe, 0 with a link); the
  harness hard-links it (R32, `e4f4a455`).
- Also there, the demo scenes' test removed the fake event host while a parked terminal's 10 s
  release was still due (`84dc014c`).

## Gates

| Check | Commit | Result |
| --- | --- | --- |
| `cargo xtask check` (macOS) | `29b2bd47`, `c7bc2467`, `65e088d3` | Pass in 907.4 s on the release commit `65e088d3`: nextest 2,390 passed, 54 skipped, then 166 passed, then the page policy run's 3; Vitest 685 files, 2,353 tests; sidecar 83 files (1 skipped), 522 passed, 6 skipped; bundle budget ok; `agent tests` ok; coverage floors met (`app/src-tauri` 81.3 %, `peroun-git` 92.8 %, `peroun-edit` 86.3 %, `peroun-notify` 95.3 %, `peroun-tables` 89.6 %, `peroun-winproc` 100 %, `app/ui` 95.5 % and `sidecar` 97.7 % of lines; `peroun-reader` has no coverage data and is not gated, `peroun-test-tools` and `xtask` are reported, not gated). After it only tests changed: `e4f4a455` (R32; `cargo xtask check --fast`, clippy and `cargo xtask windows-check`, its test binary 20 of 20 on macOS and 10 of 10 in the Linux container under load) and `84dc014c` (one UI test file; the commit hook's `cargo xtask check --fast`). Before it, `c7bc2467` (the final review's fixes merged) passed in 855.4 s with `app/src-tauri` at 80.6 %, and `29b2bd47` in 796.2 s (every lane, P10-T19's latest and integ parts): nextest 2,341 passed, 54 skipped, then 166 passed, then the page policy run's 3; Vitest 672 files, 2,306 tests; sidecar 81 files (1 skipped), 518 passed, 6 skipped; bundle budget ok; the new `agent tests` step ok; coverage floors met (`app/src-tauri` 80.6 %, `peroun-git` 92.4 %, `peroun-edit` 86.3 %, `peroun-notify` 95.3 %, `peroun-tables` 89.6 %, `peroun-winproc` 100 %, `app/ui` 95.5 % and `sidecar` 97.7 % of lines; `peroun-reader` has no coverage data and is not gated, `peroun-test-tools` and `xtask` are reported, not gated). The runs before it on the integration branch each failed one step, fixed before the next: `ad91fad3` a lazy chunk without a budget (`repoSignal`, `30752e3f`); `30752e3f` `cargo deny` (the session bus library's advisories, `fb89fdae`); `fb89fdae` stale notices (`dc49ec5e`); `dc49ec5e` coverage, `peroun-notify` 0.0 %; `bb37c99c` a lazy chunk without a budget (`accountApi`, `3dffc022`); `3dffc022` coverage, `peroun-notify` 60.5 % < 80 % (`64192770`, R29). The xlane and demo parts merged after `29b2bd47` passed `cargo xtask check --fast` and their own targeted runs |
| `cargo xtask linux` | `3dffc022`, `0cc8514a`, `c7bc2467`, `7bb47f2b` (twice), `0b3ff452` | Pass in 1,338.7 s on `0b3ff452`: nextest 2,366 passed, 54 skipped, then 167 passed, then the page policy run's 3; Vitest 685 files, 2,353 tests; sidecar 522 passed, 6 skipped; every coverage floor met (`app/src-tauri` 80.7 %, `peroun-notify` 95.6 %, `peroun-edit` 87.9 %); the real-Trash tests ran (below). The coverage tests merged after it (`cc60173e`) ran on the hosted Ubuntu runner instead (runs 52693415462 and 52700078384, both green); the release commit changes versions and the changelog only. The runs before it each failed one step, each fixed before the next. `3dffc022`: clippy refused an unused import in a file operation test module built where it has no test (`0cc8514a`). `0cc8514a`: nextest 2,322 passed, 1 failed, 54 skipped; the one failure, `agents_signin::terminal_sign_in_uses_the_recorded_method`, was the test's wait (R28, `d77b7cdf`), which then passed 20 of 20 in the container and 20 of 20 on macOS. `c7bc2467`: the reader's `reader_tree_has_no_network_crate` failed, since `cargo metadata --offline` could not find `jiff-static`, which only other targets build, in the container's registry (`7bb47f2b`). `7bb47f2b`: the first run stopped at the coverage build's linker on a full disk (the Windows check's cached build volume, 57 GB, was removed); the second failed the sidecar's coverage run, whose isolation helper refused roots under `/tmp`, the container's home (`0b3ff452`). Its builds keep line tables only (Plan 9's R17) and the build volume is capped at 40 GB (`LINUX_TARGET_VOLUME_MAX`) |
| `cargo xtask windows-check` | `3dffc022`, `65e088d3` | Pass, 1 min 08 s on the release commit `65e088d3` and 38 s on `3dffc022`; also passed in each P10-T19 part (latest 1 min 42 s, integ, xlane twice), in every Rust lane, in the fix wave's account, git and platform groups, the coverage tests and `e4f4a455` |
| Hosted Windows runner, Windows-only tests | lane branches; `7dbfc23c`, `ae312a8e`, `faee54d4`, `5b3732c7`, `11539156`, `65e088d3` | Lane E: `ci/p10-e` run 52640421262 failed `release_1_1_terminals` (no file written: the console's start-up cursor query went unanswered); after `41f9dc84` run 52644608056 and after `64d388af` run 52649852515 passed Windows nextest, `pty_hub_portable` and `release_1_1_terminals` included (R27). Lane M: `ci/p10-m` failed the notify helper's tests (no line on the pipe, R22); with the tests one at a time run 52650213636 passed every `peroun-notify` test (`bb37c99c`). `ci/p10-int-7dbfc23c` (run 52664013561) failed two on Windows, `agents_signin::args_and_env_never_reach_the_page` and `chat_links::windows_file_urls_with_drives_and_shares` (R30: `ae312a8e`, `e66918e4`). From run 52674223230 (`ae312a8e`) on every Windows test passed and only the coverage floor failed (`app/src-tauri` 79.6 %, then 79.7 % in run 52679844314 on `faee54d4`, which holds the fix wave's Windows proofs: `stage_long_lists`, the isolation helper's temporary-folder tests and the helper's own pipe); the coverage tests passed on Windows in runs 52693415462 (`5b3732c7`) and 52700078384 (`11539156`). On the release commit `65e088d3` (run 52709077433) the Windows job passed the whole gate with its coverage floors in 52 min, so `windows_commit_with_a_hook_end_to_end`, P10-T08's three Windows tests, `windows_file_urls_with_drives_and_shares`, P10-T11's native-path quoting test, `the_pipe_admits_only_the_user` and `stage_long_lists` passed in its test run. The job logs need the repository's admin rights, so the per-test lines were not read |
| The real-Trash tests (`PEROUN_SYSTEM_TRASH_TESTS=1`) | `0b3ff452` in the Linux gate; the hosted Ubuntu and macOS jobs from `7dbfc23c` on | Pass: in the container on `0b3ff452`, `a_discard_uses_the_system_trash_end_to_end`, lane C's `system_trash_holds_the_file` and `system_trash_takes_a_link_not_its_target`, and the gate's `system_trash_switch_is_set_where_it_runs`; on the hosted runners in every Ubuntu and macOS job that passed, the first in run 52664013561. They run only there; on this machine they skip with a message |
| Hosted CI, Linux, Windows and macOS | `53ddd4bc`, `7dbfc23c`, `ae312a8e`, `faee54d4`, `5b3732c7`, `11539156`, `65e088d3`, `e4f4a455`, `84dc014c` | On `53ddd4bc` `interfaces-10/moved-diff-css.test.tsx` failed on all three: the hosted checkout is shallow, so the file's first commit is the graft (R22; `f188b790` makes the check read the worktree in a shallow clone). `7dbfc23c` (run 52664013561): Ubuntu (30 min) and macOS (39 min) passed the whole gate, the moved-diff check, the real-Trash tests and lane N's two Rust test files among them (A71, the macOS folder check included); Windows failed two tests (see above). `ae312a8e` (52674223230) and `faee54d4` (52679844314): Ubuntu and macOS passed, Windows passed every test and missed its coverage floor. `5b3732c7` (52693415462): all three passed (Ubuntu 30, macOS 41, Windows 46 min). `11539156` (52700078384): Ubuntu and Windows passed; the macOS job got no runner. `65e088d3` (52709077433): Windows passed (52 min); Ubuntu failed `account_sign_in::a_bad_address_falls_back` once (R32, fixed by `e4f4a455`); the macOS job got no runner. `e4f4a455` (52717689696): Ubuntu failed one Vitest file, the demo scenes' test, whose parked terminal outlived the fake host (`84dc014c`); macOS was cancelled with no result and Windows had not finished when this record was written. `84dc014c` (run 52721935571): Linux, Windows and macOS all green |
| Private-word `references` | `65e088d3`; the run with the private list is the maintainer's | The full check on `65e088d3` passed `references` without the private list ("private words: not set"): addresses and home folders had no finding. No run with the maintainer's private list was made before the tag |
| Product-name sweep of every line added since 1.0.0 | `84dc014c` | Pass for app and demo text, the changelog and the README. The four model and agent names, as P3-T18 searches them, hit 519 of the 64,106 lines `git diff v1.0.0..84dc014c` adds (the lock files and the notices left out, as the references step leaves them), none in `app/ui/src`, `CHANGELOG.md` or the README. A wider pass for vendor, model, cloud and agent names finds in `app/ui/src` only the connection kinds' values (`anthropicApiKey`, `bedrock`, `vertex`, as before 1.1), whose labels read "Cloud model service". Every other hit is a code identifier: the sidecar's `claude/` folder and its imports, the agent's own variables (`CLAUDE_CONFIG_DIR`, `CLAUDE_SECURESTORAGE_CONFIG_DIR`, `ANTHROPIC_BASE_URL` and the rest) and commands (`claude auth …`) in code, tests and code spans, the agent library's name in the gate's marker, the window names the agent reports (`seven_day_sonnet`), and the probes' recorded frames in `fixtures/release-1-1/`. Outside code spans, 13 lines of the plan, the spec, the probe records and the task files hit: 8 name the two cloud connection kinds by their providers' product names, 4 name the sidecar's `claude` backend by its folder without code style, and one, in the P10-S1 record, quotes the agent's own sign-in hint (`Run claude auth login`); none is app or demo text, and nothing was changed |

## Bundle and binary

| Part | Budget | 1.0.0 | 1.1.0 |
| --- | --- | --- | --- |
| Initial JavaScript, gate's encoder | Plan 9's cap 173,610 B, kept; allowances P10-T02 900 B (R7), lanes E 150, H 400 (R10), I 300 (R21), J 360 (R19), K 250 (R14), L 300 (R18), M 100 (R24), P10-T26 with lane O 350 B (R20), every other lane 0 B | 172,851 B (P10-S1 M1; `gzip -9` gives 172,671 B) | 169,600 B on the release commit `65e088d3` (`gzip -9` gives 169,395 B): 4,010 B under the cap and 3,251 B below 1.0.0; 169,503 B after the first merge wave (`f188b790`) and 169,598 B on the integ part's head (`64192770`) |
| Initial CSS, `gzip -9` | 20 KiB | 10,365 B (P10-S1 M1) | 10,559 B (+194 B) |
| New lazy chunks | `SourceControl` 8, `FileActions` 4, `ContextMenu` 2, `markdownGfm` 8, `targetLink` 3, `mcpRecheck` 2, `turnFold` 2, `otherFolders` 3, `terminalNotify` 2, `AccountSignIn` 4, `PlanLimits` 3, `agentsApi` 1, `accountApi` 1, `repoSignal` 1, `terminalTargets` 1 KiB | — | `SourceControl` 4,431 B (its CSS 828 B), `FileActions` 2,285, `ContextMenu` 739, `markdownGfm` 7,023, `targetLink` 992, `mcpRecheck` 1,484, `turnFold` 616, `otherFolders` 1,026, `terminalNotify` 1,891, `AccountSignIn` 2,346 (CSS 304), `PlanLimits` 2,064 (CSS 428), `agentsApi` 464, `accountApi` 393, `repoSignal` 250, `terminalTargets` 197 B, each under its budget; `accountApi`, `repoSignal` and `terminalTargets` are shared chunks the integration found without a budget (`30752e3f`, `3dffc022`) |
| Raised budgets | `AgentSettings` 4 → 6, `ExplorerPanel` 7 → 8, `ProfileForm` 3 → 4, `SignInCard` 2 → 3, `dirty` 1 → 2, `terminalAttach` 2 → 3 KiB | — | `AgentSettings` 4,177, `ExplorerPanel` 7,833 (359 B under its line, the closest), `ProfileForm` 2,403, `SignInCard` 1,336, `dirty` 1,205, `terminalAttach` 2,535 B |
| Lazy chunks without a budget | none | — | none on `65e088d3` (`bundle budget` passed; its shared budgets `agentsShared` and `configShared` not built) |
| `target/release/peroun` (macOS arm64), file size only, never run | none | 17,798,128 B | measured from the published installers after release (no `target/release/peroun` was built for the release commit) |
| `peroun-reader`, `peroun-notify` and the installers, per target | none | the published v1.0.0 files ([plan-9.md](plan-9.md#bundle-and-binary)) | The published v1.1.0 files, bytes: `aarch64.dmg` 13,527,485; `x64.dmg` 14,514,624; `amd64.deb` 17,047,354; `arm64.deb` 16,503,146; `x86_64.rpm` 17,053,920; `aarch64.rpm` 16,514,092; `amd64.AppImage` 94,263,800; `aarch64.AppImage` 91,716,104; `x64-setup.exe` 11,081,241; `x64_en-US.msi` 15,667,200; `x64-portable.zip` 15,847,379 (in it `peroun-notify.exe` 205,312 and `peroun-reader.exe` 3,250,176). Each read back holds `peroun-reader` and `peroun-notify` |

The 1.1.0 sizes are `gzip -9` of `vite build app/ui` at `84dc014c`, whose only change after
`65e088d3` is a test: its initial chunk is the same file as the gate's build of `65e088d3`
(`index-rTxLB7v7.js`), and the gate's encoder measures it at 169,600 B (165.6 KB in the gate's
own line).

## Browser checks

On the demo build served headlessly in the test browser driver (its headless engine under `/tmp`,
nothing installed globally) with the framework's served page policy as a response header
(`target/served-policy.txt` from the page policy run): Plan 10's thirteen scenes (`p10-plan-card`,
`p10-plugins-marker`, `p10-terminal-moved`, `p10-diff-wide`, `p10-stage`, `p10-commit`,
`p10-terminal-drop`, `p10-file-actions`, `p10-sign-in`, `p10-tools-unfolded`, `p10-four-panes`,
`p10-links`, `p10-other-folders`), plus `chat`, `settings` and `editor`, in light and dark, at
1280×800, 900×700 and 1280×1200, with synthetic names served by the demo's mocked core. Every load
a fresh browser context.

- 96 of 96 loads pass after the fix (94 of 96 before it): each scene's steps finished, no console
  error, no page scroll, nothing past the window, no text cut, and no button, text field or select
  in the browser's own look.
- `p10-diff-wide`: all five line boxes 3,382 px, as wide as the widest line, at every size, and the
  figure 0 px from the pane's left.
- `p10-terminal-moved`: the second pane's first row starts with the prompt, its first cell has the
  theme's background (light `rgb(246, 244, 240)`, dark `rgb(27, 26, 24)`, as the host's), seven
  coloured cells, and no terminal is left in the first pane (P10-S1 E6's method).
- `p10-four-panes`: each message box's toolbar is one row in all four boxes at every size (boxes of
  225 px at 1280 wide, 130 px at 900×700), and at chat widths of 180, 240 and 300 px.
- The marker's tooltip names the server: "Plugins and MCP: plugin:notes-kit:search failed in 2
  sessions".
- A fresh `chat` load makes 30 requests and fetches none of `SourceControl`, `FileActions` and
  `mcpRecheck`; `SourceControl` loads only in `p10-stage` and `p10-commit`, `FileActions` only in
  `p10-file-actions` and `mcpRecheck` only in `p10-plugins-marker`. Every fresh load fetches
  `otherFolders` (the sidebar asks for the folders' states after each list load), `PlanLimits`,
  `terminalNotify` and `turnFold`, which load after the first paint by design.
- With each scene open and while the checks pressed the new buttons, no request left the app's
  origin: 0 of 3,234. The presses: Stop on a running fetch, then a hunk staged ("Staged 1"); a
  branch switch to `demo/totals`, the branch label reading `demo/totals`, and a second commit; a
  drop of two paths with spaces (the shell shows both, quoted); a sign-in from Settings ("Signed in
  as …") and the start card's "Sign in in a terminal"; "Fold all" and "Unfold all" (three rows
  open); a click on the `file://` link and on the labelled link (each opens a tab); a new file
  from the name field and the tree's menu on a folder (New file…, New folder…, Rename…, Move to…,
  Delete, Copy path, Copy relative path); Reconnect on the problem row. `p10-file-actions` is shown
  in two steps: the scene ends on the name field with its error line, and the menu is checked as a
  press, since the field closes when focus leaves it.
- Fixed in one wave and shot again (`269797e3`, a test in `tests/demo/release11-fixes.test.ts`
  failing on the unfixed CSS): in four panes at 900×700 the chat header's actions ran 4 to 6 px
  past each 130 px pane; under the 400 px container query the title now gives way. The review
  then found the demo's branch switch reading "totals" for the local branch `demo/totals`, its
  mocked core taking the first part for a remote; `2efc89e6` strips a remote only from a remote
  branch, the check asserts the full name, and all 96 loads pass again.
- README shots, headless at 1280×800 and each under 300 KB: `chat-light.png` (158,373 B),
  `chat-dark.png` (158,332 B), `model-menu-light.png` (173,827 B) and `viewer-light.png`
  (138,571 B) taken again; `source-control-light.png` (108,535 B, `p10-commit`) and
  `terminal-light.png` (59,050 B, `p10-terminal-moved`) new. The review shots stay outside the
  repository, in `/tmp/peroun-1-1-shots/`.

The final review found that the thirteen scenes had none of the states Goals 21 to 23 add, and that
the mocked core answered none of their commands, so the round above never covered them. A second
round added three scenes (`6953b163`, `f50500c0`), each with a second view chosen by `?view=` for
the state its first cannot show at the same time, and mocked answers for `account_auth_status`,
`account_sign_in_choices`, the sign-in's run, cancel, "Open again" and sign-out,
`profiles_default_get` and `_set`, `notify_hooks_state`, `_preview`, `_apply` and
`notify_others_set`; the steps send the `planAccess` and `planLimits` events and a
`terminal-attention` event. The same build and served policy, the three scenes in both views, in
light and dark, at the three sizes, every load a fresh browser context:

- `p10-plan-limits`: a chat whose 5-hour limit is nearly used ("5-hour: 6% left · resets … · nearly
  used") beside one whose weekly limit is reached, its popover open with four rows (5-hour,
  Weekly, "Weekly, demo-large" with no share, as the agent sends it, and "Extra usage, weekly"),
  inside its pane and the window at every size; both lines say their state in words, in the
  warning tokens (light `rgb(28, 20, 5)` on `rgb(168, 122, 36)`, dark `rgb(35, 24, 6)` on
  `rgb(226, 178, 87)`), and each connection's last values are kept in the page's storage under
  `peroun.planLimits.<connection>` (A76). `?view=connections`: Settings → Connections with "Use
  my settings" and an account connection showing their last values, the reached one in words, and
  the gateway and cloud rows reading "Usage-based: no plan limit".
- `p10-account-sign-in`: Settings → Connections with "Use my settings" routed elsewhere (A64's
  line and "Add a subscription account"), an account connection marked "Default", "Make default"
  on the four other rows, and a signed-out account's sign-in panel waiting in the browser with its
  address, "Copy", "Open again" and "Cancel", inside the window at every size. `?view=first-run`:
  a session of "Use my settings" that is not signed in, its start card offering the three choices
  with no button first (A69).
- `p10-terminal-notify`: a terminal tab in the background marked "Needs you" and the status bar's
  "1 need you". `?view=settings`: Settings → Notifications after the switch, its review naming the
  file, nine added lines and the two commands of the hook entries, with "Cancel" and "Add".
- 36 of 36 loads pass: each scene's steps finished, no console error, no page scroll, nothing past
  the window, no text cut, and no control in the browser's own look. A fresh load makes 26 to 38
  requests; the Settings views fetch `AccountSignIn` and `accountApi`, the first-run card
  `SignInCard` and `AccountSignIn`.
- With each scene open and while the checks pressed the new controls, no request left the app's
  origin: 0 of 1,327. The presses: Escape on the popover, the first pane's line (its two rows
  open) and a press outside, which closes it; "Cancel" on the sign-in panel, "Sign in…" again, the
  organization choice, "Open again" and "Copy" (no error note), and "Make default" on another
  account, which then reads "Default"; the first-run card's "Subscription account", which waits
  with "Copy" and "Open again"; "Add" in the switch's review (the switch on), the switch again
  (its review offers "Remove"), "Cancel", and "Also from other terminals"; the status bar's count,
  which shows the terminal and clears its mark. No UI bug was found.
- README shot, headless at 1280×800: `plan-limits-light.png` (90,506 B, `p10-plan-limits`,
  `f26e3e6e`). The review shots of the three scenes in both views and themes are in
  `/tmp/peroun-1-1-shots/`.

## Cross-lane tests

Plan 9's `release_end_to_end.rs` and Plan 4b's `follow_up_end_to_end.rs` run as they are. New in
`app/src-tauri/tests/release_1_1_end_to_end.rs`, with temporary repositories, a local bare remote
and homes from the test sandbox, nothing from the owner's home (`076c12cd`, `2de3face`): 5 run, 5
passed on macOS, the Trash test as a skip; it compiles and lints under `cargo xtask windows-check`.
The UI tests in `app/ui/tests/p10-release/` (`dd4b98c1`) run the real App, tree and workspace
store and pass among the gate's Vitest files. No cross-lane bug was found.

- `commit_and_push_with_a_failing_hook_end_to_end`: a failing `pre-commit` named and the head
  unchanged, a commit, a failing `pre-push` named in the answer with the remote unchanged (1 and
  0), then a passing push; the counts read 0 and 0.
- `stage_a_hunk_by_its_shown_id_end_to_end` (A48): the ids the diff shows, with `diff.noprefix`
  and `diff.relative` set; another hunk's id answers "changed" and stages nothing; the shown id
  stages only that hunk; both sides then carry the same ids, and the id again answers "changed".
- `a_link_outside_the_session_in_a_known_folder_opens_end_to_end`: the resolver over a second
  known folder, the remembered path's check naming that folder and the open action; a relative
  `..` path and a path outside every known folder stay text; a removed file answers "not found";
  a link swapped in answers "outside" (Unix). `open_path` itself is not called: it would start the
  system's opener, and exporting a seam would change a frozen file.
- `sign_out_through_the_sidecar_end_to_end` (A48): the sidecar built from its sources into a
  temporary folder under `target/`, run with the keyless isolation helper's variables against
  `sidecar/tests/fake-account-agent.mjs`: a "no" sends nothing, a "yes" sends one logout, and an
  agent without logout answers unsupported and asks nothing. It calls `sign_out_with`, the
  function `agents_sign_out` runs, with a fake consent instead of the native dialog.
- `a_discard_uses_the_system_trash_end_to_end` (`PEROUN_SYSTEM_TRASH_TESTS=1`): lane A's discard
  through lane C's `SystemTrash` and P10-T02's consent with a fake answer; a "no" changes nothing,
  a "yes" asks once with the discard text, the work tree is back at the commit and the file is in
  the system's Trash. Runs in the Linux container and on the hosted runners (see the gates).
- `windows_commit_with_a_hook_end_to_end` (`#[cfg(windows)]`): the commit and push flow, then a
  `pre-commit` hook that writes a marker through git's shell, with a CRLF message and file; on the
  hosted Windows runner (see the gates).
- `a_move_retargets_an_open_editor_end_to_end`: Enter opens a file to edit, text is typed, "Move
  to…" moves it, and the core's answer shape moves the tab and the editor with the unsaved text,
  the dirty mark too; nothing stays parked under the old path.
- `a_tree_drag_onto_a_terminal_inserts_end_to_end`: a tree row dragged over the shown terminal
  reads "Insert path", the drop pastes the quoted path once and focuses the terminal, and no tab
  opens in the pane under it; with the chat shown the terminal takes nothing and the pane opens
  the file.

The latest-release job's tests in `xtask/tests/mark_latest.rs` (the task's seven, plus
`a_newer_merged_prerelease_is_marked` and `only_plain_version_tags_count`, all through the built
binary) and `latest_job_shape` in `xtask/tests/release_workflow.rs` pass; `latest_job_shape` fails
on each mutation tried (a `release:` trigger, an unquoted tag, an extra writing `gh` call, another
checkout pin, a token on the build step, kept credentials).

## Final review

Five reviewers (security, core, UI, spec, platform) on `53b7ca83` against the spec and the plan's
Review Focus: all "Changes needed", with no Critical, 14 Important and 16 Minor, counted per
reviewer (security and core both named the resumed account tab), the message box's drop position
included, which the controller had found as the review started. They were fixed in one wave in
five groups, each re-reviewed once and approved with no Critical or Important left (A45, R31):
account (`68b118e4`, `24269787`, `f9fb8400`, merged at `7bf56e9c`), git (`378344bd`, `1ae0241e`,
merged at `02f53aaa`), platform (`002c1459`, `b36bad3d`, `c873e2ee`, `e05a5ddf`, `965e645a`,
merged at `ddd0149c`), UI (`50582e55`, `97a50cf8`, `7dc4f5ce`, `4c04e672`, `0de03a94`,
`93d31122`, `7162a425`, `c78fa2a7`, merged at `b0d37200`) and demo (`6953b163`, `f50500c0`,
`f064f0a3`, `f26e3e6e`, `18ba08d980a03ebb4c22b343366911a119cac612`, `6cac2525`,
merged at `3dc52e3e`); `c7bc2467` then took the two fixed items out of the known limits and P10-T20.

- Important, fixed: "Open again in a tab" for an account connection's session kept the owner's
  key, token, gateway and provider variables; the tab now blanks every name the account policy
  removes and sets both folder variables, through one helper shared with the sign-in tab
  (security, core; R31(a)). Stage, unstage and discard put up to 2,000 paths on one command line,
  past Windows' 32,767 characters, so "Discard all" could leave the files only in the Trash; git
  reads the paths from standard input, and a 2,000-path test of 60-character names runs on every
  system (core). An account connection could not be deleted on an agent version Peroun does not
  recognise or without the program; it signs out with the stable command, or asks a second
  question before its folder goes to the Trash (core). The portable Windows archive had no notify
  helper; the release workflow copies it, and a test asks for every bundled helper there
  (platform). The hook entries could name a helper in a place that goes away when Peroun quits (a
  disk image, a translocated copy, a temporary mount); the switch is refused there, and when the
  helper is missing (platform). On Windows the agent-test isolation helper refused every root in
  the default temporary folder; a root there is allowed when that folder lies inside the home, in
  the Rust and the sidecar helpers (platform). The demo had no scenes for Goals 21 to 23; three
  scenes with second views were added and checked (see [Browser checks](#browser-checks); spec).
  The sign-in's fallback tab never said why; it raises A61's notice and keeps the core's title
  (spec). The record misstated the frozen-file discipline; it names the four ruled lines (spec).
  "Move to…" acted on another folder once the Files view changed folder; the action keeps its
  folder, and the list closes on a press outside (UI). After a fallback tab the card never learned
  that the sign-in finished; the tab's exit is watched and a signed-in answer ends the flow (UI). A
  keyboard stage, unstage or discard on a row dropped focus to the page; it goes to the row in the
  same place (UI). Message-box drop positions were divided by the pixel ratio on every system;
  now on Windows only, as P10-S1 E7 found, with the old drop tests as the Windows case (R31(b)).
- Minor, fixed: the sign-out question's title shows hidden characters (security); the helper's
  Windows tests bind their own pipe (platform); P10-T20 holds every item the record leaves to it,
  one changelog fragment per change, the CSS budget, and `hunk_steps.rs`'s comment without a task
  id (spec, R31(c), (e)); the account panel keeps only its latest answer, the branch menu opens
  empty and holds its fields in a dialog, hiding a session and "Make default" hand focus on, and
  "Sign in in a terminal" is held while its tab runs (UI); "Hide all" gains a description, its
  name kept as the blind fixture pins it (UI, R31(d)).
- Left as Minor: a deleted account connection's root, watcher and indexed sessions stay, and a
  folder that cannot be read reads as gone in "Other folders" (core); account chat sessions keep
  the owner's `CLAUDE_SECURESTORAGE_CONFIG_DIR` (security); task ids in other blind and probe
  test comments (spec). From the re-reviews: a linked `accounts` folder answers a delete as done
  while the folder stays, and `delete_account`'s routing is untested and keyed on the error text;
  the spec's A63 delete sentence and section 20 lag the code; `--pathspec-from-file` needs git
  2.26, and no git floor is written; `APPIMAGE` alone can refuse a packaged install; "Hide all"'s
  name and the branch button's `aria-haspopup="menu"` over its dialog, both pinned by blind
  fixtures; the create fields open below the remote group; the done task files still name the
  merged fragments.

## Rulings

Made by the controller while the lanes ran and merged, under the owner's delegation, each with
its cost if wrong in the ruling file:

- R1: probe step E11 may read Peroun's own session index on this machine, read-only, counts and
  folder kinds only.
- R2: the design accepted after the scoped re-review's fixes, with no third review round.
- R3: the probe's account runs on macOS before its isolation rule (sandboxed, temporary home,
  keychain denied) recorded and not repeated; the owner's sign-in checked intact.
- R4: P10-T26 adds a keyless variant of the agent-test isolation helper and the test tools'
  dev-dependency, so P10-T27's end-to-end test passes the gate's isolation rule.
- R5: the blind tests for P10-T26 to P10-T28 cut from the design branch; lane O's stubs retired by
  its first implementer.
- R6: P10-T27's end-to-end test counts requests as its report says, allowing by path any extra
  call the agent makes on its own base address.
- R7: P10-T02's first-chunk allowance 900 B, the cap unchanged.
- R8: tests from before Plan 10 that pin what it changes updated by P10-T02, each named; Plan 10's
  blind tests get mechanics-only fixes, never weakened.
- R9: the discard list's tail reads "and N more"; the sign-in shim stays out of the first chunk.
- R10: lane H's first-chunk allowance 400 B.
- R11: on Windows a file is renamed by a hard link and a removal, so no name is replaced; folders
  and links keep the checked rename, with the window recorded in the ADR.
- R12: each lane updates the old tests that pin what it changes per the spec, and may scope a
  blind test where a frozen file adds an element; no assertion weakened.
- R13: lane J trims first, else 300 B.
- R14: lane K's one re-export line in `lib.rs`, its "Copy path" hint in `openWith.ts`, and 250 B.
- R15: P10-T26's first-chunk allowance 320 B.
- R16: lane M's test dependency in the notify manifest, the Windows pipe server in
  `peroun-winproc` with its unsafe-code row, and the helper opening the pipe anonymously.
- R17: lane F applies the reviewed host-record patch to the frozen host and commands files, and
  nothing else there.
- R18: lane L commits its gate patch and adds the isolation helper to three old tests; a blind
  test's read of the session marks fixed by mechanics; 300 B.
- R19: lane J's allowance 360 B, since the named trim breaks a frozen test.
- R20: P10-T26 with lane O 350 B combined.
- R21: lane I tries the effort group's trim once; 300 B either way.
- R22: the moved-diff check reads the worktree in a shallow clone; lane E's and lane M's Windows
  failures go to their follow-ups.
- R23: lane M may change `NoticeSlot.tsx` only so a terminal's notice names its state once; 70 B.
- R24: lane M's allowance 100 B, superseding R23's.
- R25: lane N registers its command in `lib.rs`, deletes an account connection through
  `delete_with`, and has `pty_open_resume` refuse an account connection without its folder.
- R26: P10-T27's blind end-to-end test takes its folders from the keyless helper (setup only).
- R27: lane E's Windows fix accepted on the hosted run without a second review; the dead cursor
  answer left for the integration list.
- R28: the Linux sign-in test waits for both sign-in events before its stale-method check.
- R29: the notify helper's tests keep the coverage profile variable through their cleared
  environment (setup only).
- R30: two Windows fixes accepted: `chat_links.rs`'s last check compares with the record as the
  administrative share names it, since no resolver turns that form into the drive's (mechanics),
  and `agents_describe` takes `%APPDATA%` when the known-folder lookup answers nothing.
- R31: the final fix wave ratified: a second named addendum to `pty_open_resume`, sharing the
  sign-in tab's helper; the old drop tests run as the Windows case; the comment fix in a blind
  test; UI M6 and M7 keep the names the blind fixtures pin; the demo group's merge of the changelog
  fragments and its P10-T20 rows.
- R32: the account test harness hard-links the fake agent program instead of copying it, so no
  child of another test thread holds it open for writing (setup only).
- R33: the dry run of `e4f4a455` stands for `84dc014c`, whose only change is the demo test's
  teardown.

## Manual checks added

One "Release 1.1 (1.1.0)" list in
[P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md), in that file's form, for a release
build on macOS, Windows and Linux, from P10-S1 E9 and the lanes' reports: the rows for every
system first, then each system's own, and "About Peroun shows 1.1.0" once at its end. The rows:
a commit and a push with the owner's own hooks and credential helper, a push that needs a sign-in,
a pull, branch switching, Amend and "Commit and push"; Stop on a slow hook, and a commit signed with
a passphrase; staging and discards by file, list and hunk; a discard and a delete found in the
system's Trash and brought back; the tree's file operations and their refusals; a rename and a move
of a file open with unsaved text, and Save As over an existing file; a terminal moved between panes
and tabs; files dropped on a terminal in each shell, on a 2× display too; sign-in and sign-out of
another agent and a terminal sign-in; the default agent's sign-in with each choice, an account
connection, its delete and the default mark, and a first run with nobody signed in; plan limits on
a real subscription; the plugins marker across two sessions; an agent in a terminal tab notifying,
in front and behind; four panes at 900×700 and a paste of text and an image; the plan card's
Enter with an input method; unfolded tool details on a running turn and a chip's stop; slash
commands by description and the model list on a slow start; a reply's file links of every form;
the owner's own session list with "Other folders" and hidden sessions. macOS: the Trash with no
automation prompt, a removed folder under `/Volumes/`, an account connection's own keychain entry.
Windows: a held file's rename, reserved and short names, the drop refusals of cmd and the quoting
of PowerShell, file links with drive letters, Stop through the job object. Linux: a delete on a
disk with no Trash of its own, and the notify helper with another `TMPDIR`.

## Known limits

- Pull only fast-forwards; a diverged branch says to merge or rebase in a terminal, as do
  merges, rebases, stashes and conflicts beyond "Mark as resolved".
- A hunk is the smallest part staged, unstaged or discarded; no single lines.
- A commit that git signs with a key asking a passphrase fails with "Git could not sign the
  commit; sign from a terminal"; a push or pull that needs a password, a passphrase or a new host
  key fails at once with the sign-in line and "Open a terminal here".
- Without a Trash there is no discard and no delete; on macOS a trashed item has no "Put Back" and
  is dragged back by hand; on Linux a link on a disk without a Trash of its own is refused.
- On Windows a file made at a folder's or a link's target between the check and the rename can be
  replaced (R11; a file is never replaced); on macOS, where the system refuses the no-replace flag,
  a link is renamed by a hard link of the link and a folder answers that it could not be changed;
  on Linux a file system that refuses the flag cannot rename a link or a folder from Peroun.
- One stage step takes at most 2,000 paths; on Windows very long paths can meet the system's
  32,767-character command line first.
- A terminal after a page reload starts empty.
- A drop on a terminal whose shell Peroun does not know types only plain names; cmd refuses names
  holding `"`, `%` or `!`; a name holding a control character is refused everywhere.
- The sign-in state reads "Not checked" for agents that declare no status until a session opens.
- For the default agent, a browser sign-in reads as signed in with no kind named. An account
  connection on an agent version Peroun does not recognise is deleted after its own question, with
  its folder moved to the Trash; once a default connection is kept, 1.0 releases list no
  connections.
- Plan limits show only after the first reply under a subscription, a per-model weekly limit shows
  no share, a reset that has passed reads "Not reported yet" until the next report, and the
  connection's kind reaches the limits only through the agent's own account answer.
- Links outside every known folder stay text, a missing file under an absolute, `~/`, drive or
  share target reads "(outside your folders)" too, and on Windows a Markdown link written with
  backslashes stays inert (forward slashes and `file:///` work).
- Hidden sessions are hidden, not deleted, at most 5,000 kept; on macOS a folder under `/Volumes/`
  is never checked for existence, so a removed one reads as unopened; the known folders are at most
  2,000, and remote and mounted project folders are never resolved.
- A notify call from a hook whose `TMPDIR` differs from the core's cannot reach the fallback socket
  for a data folder too deep for its own; on Windows the helper does not wait on a busy pipe.
- A tool row the list unmounts and mounts again loses a toggle made by hand and follows its turn.

## Housekeeping

P10-T21's local part ran on 2026-12-29 at 19:23 EET, after P10-S1 and before the lanes built
(Plan 10's start taken as its first commit, 15:03 that day); counts and sizes only, no branch
content. Already done that day: the 134 test-session folders (126 end-to-end, 8 probe) moved from
the agent's history to the Trash; nothing else of that history was touched.

| What | Before | After the local part |
| --- | --- | --- |
| Local branches | 347: `lane` 178, `tests` 155, `ci` 4, `plan` 2, `spike` 2, `triage` 2, `ci-src` 1, `main` 1, `release` 1, `scratch` 1 | 19: `tests` 9, `lane` 5, `triage` 2, `ci-src` 1, `main` 1, `release` 1 (329 deleted: 327 merged into `main` with `git branch -d`, 2 whose every commit is in `main` with `-D`; each name and tip in the notes) |
| Remote heads | 77: `ci` 65, `dependabot` 9, `release` 2, `main` 1 | unchanged by the local part; 11 after the remote part (below) |
| Tags | 14 | 14 |
| Worktrees | 17, the largest the merged `lane/p9-int` (35,749,308 KB) | 17: `lane/p9-int`'s cleaned (37.6 GiB) and removed; the new Plan 10 test worktrees took its place in the count |
| `~/Projects/peroun/target` | 79,138,364 KB | 73,806,552 KB: `debug/incremental`, the `release` profile and the bundle's `aarch64-apple-darwin` build removed (no gate uses them); `debug`, `llvm-cov-target`, `llvm-cov`, `bundle-prep`, `ui-dist` and `packages` kept |
| Peroun's items under `/tmp` | 200, 7,086,772 KB | 19, 819,756 KB: 181 items older than Plan 10's start removed; `/tmp/peroun-briefs`, every Plan 10 item and three files a running process held open kept |
| Docker | images `peroun-linux` 3.83 GB, `peroun-windows-check` 4.09 GB and Plan 4b's preview image 1.12 GB; the build volume `peroun-linux-target` 50.19 GB | unchanged: the preview image is named in a spike record, so it stays; the build volume is capped at 40 GB from P10-T02 on (`LINUX_TARGET_VOLUME_MAX`) |
| Free disk | 132 GiB | 172 GiB (about 45.2 GiB freed, while the test worktrees grew) |

Kept unmerged, not deleted, with their tips and the commits `git cherry` finds not in `main`:
`ci-src/p8b-s2-win` (`b6ba265121283e09a1ac8162f938d33a78242195`, 3), `triage/1` (`41a1042b`, 1)
and `triage/2` (`c230bfab`, 1) with their worktrees, `lane/p5b-design` (`bec00865`, 5) and
`lane/p6b-design` (`10cc0881`, 5) until their plans run, and `tests/P10-T05` (`755e1233`) until
its lane merged. Kept by rule: `main`, every tag, every `release/*` branch, Plan 10's branches
until merged, `/tmp/peroun-briefs` and the gate's images and caches.

The remote part ran on 2026-12-30, after the dry run, deleting by full ref only: 78 branches,
the 77 finished `ci/*` branches whose tips are in `main` or `lane/p10-int` and
`release-dry/1.1.0`; never a `release/*` branch, `main` or a tag. Kept and listed, with their
tips: `ci/p10-int-84dc014` (`84dc014c`, its run still going); `ci/p10-m-w2` (`14af7547`),
`ci/p10-m-w3` (`b9996d21`) and `ci/p10-winfix-w1` (`375ce1d6`), throwaway diagnostic tips that
no kept branch holds; `ci/diag` (`10585547`, "ci: leave lint warnings out of the failure
annotation", 2026-12-25), an older branch not in `main`; and `main`, `release/0.5.0` and
`release/1.0.0`. The remote now has 11 heads: those eight and the three dependency branches.
`docs/publishing.md` gained its "CI branches" section (P10-T19's latest part).

The three dependency pull requests were opened against `main` at 1.0.0 on 2026-12-27; each is an
owner step:

- #9 (the cargo group, 9 updates) and #11 (the npm group, 9 updates): 1.1.0 changes `Cargo.lock`
  and `package-lock.json`, so after the merge the bot rebases them onto the new `main` or closes
  them; each can merge once rebased with its checks green.
- #10 (`taiki-e/install-action` 2.91.5 → 2.91.7): the workflows pin their actions by full SHA, so
  the bump would need the new version's full SHA in the pin before it could merge.

## Release

| Step | Result |
| --- | --- |
| Gates on `lane/p10-int`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`, the hosted runners' Windows-only and real-Trash tests | Pass (see [Gates](#gates)): `cargo xtask check` on `65e088d3` (907.4 s), `cargo xtask linux` on `0b3ff452` (1,338.7 s), `cargo xtask windows-check` on `65e088d3` (1 min 08 s); the hosted Windows job's whole gate on `65e088d3` (run 52709077433), the real-Trash tests in the container and on the hosted Ubuntu and macOS jobs; the hosted run on `84dc014c` (52721935571), green on Linux, Windows and macOS |
| Bundle and binary tables, the product-name sweep | Filled from `65e088d3` and `84dc014c` (see [Bundle and binary](#bundle-and-binary) and the sweep's row); the binary and the installers from the published files after release |
| `cargo xtask changelog 1.1.0`, the fragments deleted, version 1.1.0, task statuses | `65e088d3` (`chore(P10-T19): release 1.1.0`): `CHANGELOG.md`'s 1.1.0 section (Added, Changed, Fixed, Security) from 24 fragments, which it deleted; version 1.1.0 in the 18 Rust manifests (the app and 17 crates), `tauri.conf.json` and the page policy control's copy, the UI's and the sidecar's `package.json`, with both lock files; 26 Plan 10 task files set `done` with their test and feature commits, P10-T19 among them, and the progress table (`cargo xtask tasks`: 271 tasks valid) |
| Dry run on `release-dry/1.1.0`, then the branch deleted | Pass on `e4f4a455` (run 52717697253): macOS (19 min), Linux x64, Linux arm64 and Windows (9 to 13 min) built, each build's release-file check and the Windows installer check passed, publishing skipped. It stands for `84dc014c`, whose only change is the demo test's teardown (R33). The first dry run, on `65e088d3` (52711092371), built Linux x64, Linux arm64 and Windows, and its macOS job got no runner. Branch deleted with P10-T21's remote part |
| P10-T21's remote part | Done 2026-12-30: 78 branches deleted, 11 heads left, the three dependency pull requests the owner's steps (see [Housekeeping](#housekeeping)) |
| `release/1.1.0` pushed, `v1.1.0` tagged on it | `release/1.1.0` at `e9fd2e26`, pushed once, never forced; the annotated tag `v1.1.0` ("Peroun 1.1.0") on the same commit. The tag reached the remote a minute before the branch (a shell modifier broke the first branch push); the workflow's pre-release test is the tag's ancestry of `main`, so the order changed nothing |
| Release workflow publishes "Peroun 1.1.0", with `peroun-reader` and `peroun-notify` in each installer | Run 52732106745: the macOS row was not acquired by a hosted runner, publishing skipped; `SHA256SUMS` answered 404, so the tag was deleted and pushed again on the same commit. Run 52735060412: all four builds and the publish job passed. Read back: `SHA256SUMS` checks the `aarch64.dmg`, both `.deb` files and the portable zip; the disk image's app reports 1.1.0 and holds `peroun-notify` and `peroun-reader` (the app was never run); both `.deb` files hold `usr/bin/peroun-notify` and `usr/bin/peroun-reader`; the portable zip holds `peroun-notify.exe` and `peroun-reader.exe` |
| The release is a pre-release and not the latest; `releases/latest` still answers v1.0.0 | Pre-release, not a draft; `releases/latest` answers v1.0.0. Pushing `release/1.1.0` ran `latest.yml` (run 52732158586), which marked v1.0.0 latest, so the badge reads 1.0.0 until the owner merges |
| Attestations | The `aarch64.dmg`'s digest has one build provenance attestation on the hosting service |
| The remote `main`, the tap, the bucket and the README's download links | Left on 1.0.0 until the owner merges |

## The owner's steps after the merge

1. merge `release/1.1.0` into `main` by a fast-forward or a merge commit, never a squash or a
   rebase (A44), and the `mark-latest` job marks v1.1.0 latest;
2. then, on the owner's word, the controller applies the ready commit on `post/1.1.0` (the tap,
   the bucket, the README's download links and install commands at 1.1.0; A46);
3. close or merge the dependency pull requests listed.

## Open: maintainer

- The P2-T16 "Release 1.1 (1.1.0)" rows on a real desktop, on each system.
- The owner's steps above, after the manual test.
- From this round: account connections' kinds for browser sign-ins; the connection's kind sent to
  the sidecar at a session's start, so plan limits know a key, a gateway or a cloud provider
  without the agent's account answer; Markdown links with backslashes on Windows.
- After 1.1.0 ([P10-T20](../tasks/P10-T20-after-1-1.md)): the spec's What is left; Plans 5b
  (P5-T20) and 6b (P6-T14) keep the tasks Plan 10 did not take over; P4-T38, P8-T27 and P9-T17
  keep their rows.
