# Plan 8b verification (0.12.0 agent configuration follow-up)

- Date: 2026-12-28
- Machine: an Apple-silicon Mac (macOS arm64); Linux in the `cargo xtask linux` container and on
  the hosted runner; the Windows build through `cargo xtask windows-check`, and the Windows-only
  tests on the hosted Windows runner; the demo build in the test browser driver's headless engine,
  with no visible browser and no app window
- Commit range: `v0.11.0..1479427`, from the design (`95174bf`, on `lane/p8b-design`) through
  the probe (`lane/p8b-s2`), the interfaces (`lane/p8b-0`), lanes A to F, the final-review fix
  wave and the verification lanes, merged at `lane/p8b-int` `69e0192`, then into `main`
  (`1479427`)
- Plan:
  [plan-8b-agent-configuration-follow-up.md](../plans/plan-8b-agent-configuration-follow-up.md);
  spec: [agent configuration follow-up](../specs/2027-01-03-agent-configuration-follow-up.md);
  tasks P8-S2 and P8-T14 to P8-T26 under the umbrella
  [P8-T13](../tasks/P8-T13-agent-configuration-follow-up.md), with
  [P8-T27](../tasks/P8-T27-agent-configuration-later.md) holding what is left
- Version: the spec's Decision 33 planned 0.15.0, after Plans 4b, 5b and 6b released 0.12.0 to
  0.14.0. None of them had released, so Plan 8b takes the next free minor, 0.12.0, and starts from
  0.11.0: every "0.14.0" in the task texts reads as 0.11.0 here, the plan cap included.
- The owner's rule held throughout: the active window stays where it is. No app binary was run,
  no browser window opened and no `open -a` used; checks that need a real window are rows of
  [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md). The agent program ran only in
  P8-S2, with a temporary home and config folder and the local fake model service; no other
  agent's program ran. Every other test uses synthetic files, fake agents and an in-memory
  keychain.

## Features

| Group | Tasks | What the user gets |
| --- | --- | --- |
| Shared rules | P8-T15 | One list of hidden characters (the tag characters added, the Arabic letter mark shown as `<U+061C>`); one rule for which hooks can be test-run, used by the overview and the run; git's function context in the hunk headers of previews made without git |
| Read-only levels and deleted files | P8-T16 | No write to a level the view shows read-only, from a form, a hook switch, a new file, a delete, a restore, a key move or the editor; deleted configuration files listed from their backups and restored after a restart |
| Test-runs everywhere | P8-T17 | Test-runs on Windows through `git`'s `bash.exe` or `pwsh.exe`, the whole tree ended by a job object; `bash` and `powershell` hooks on macOS and Linux run as the agent runs them; the confirmation names the shell by its full path and the result by its label |
| Session samples | P8-T18 | A test-run's sample built from an open session's last tool call, prompt or answer for the hook's event |
| What the agent loads | P8-T19, T20 | The agents, commands, skills and hooks of the plugins the agent loads for the folder, read-only; a skill's other files; the files an instruction file imports; the keyboard settings |
| Keys and outside changes | P8-T21, T22 | The agent's key moved from a settings file into a new connection profile in the system keychain, and out of the file's backups; open sessions told when a file they read at their start was changed outside Peroun and needs a restart or a new session |
| Other agents | P8-T23 | Other agents' documented configuration files at the system, user and project levels, their text masked and read-only; sign-in files never listed |
| The view | P8-T24, T25 | Plugin rows, skill and import expanders, the Keyboard group and "Deleted files…" in the Files tab; plugin hooks in the Hooks tab; the Other agents tab; read-only lines; the sample source in the test-run panel; "Move to a connection profile" in the Environment form |

P8-T14 added every interface as types, constants, stubs and slots before the lanes started: the
new `peroun-config` modules (`plugins`, `imports`, `others`, `stamps`), the host's new
`config/` files, the eight commands with their closures, `KeyStore` in `ConfigDeps`, the rulings
in `OverviewDeps`, the editor's `refused` line, `walk_paths`, the Other agents slot and the
`OtherAgentsTab` budget, and one stub test file per lane.

## Tasks

Blind tests came first for P8-T14 to P8-T25, each from its task file; the lanes then built
against them. Each lane's first implementer retired its lane's stub tests.

| Task | Lane | Blind tests | Feature | Fixes in review |
| --- | --- | --- | --- | --- |
| P8-S2 Follow-up probe | 0 | — | `df68995`, `98839f9`, `722e6b2` | — |
| P8-T14 Interfaces and room | 0 | `ffc092e` | `9e06507`, `1f87623`, `f939d7c`, `bfc4417` | — |
| P8-T15 Hidden characters, run rule, hunk headers | A | `9bb1626` | `de545c9` | `33c24e1`, `1cb14db` |
| P8-T16 Read-only levels and deleted files | A | `afd4a6a` | `d61fa5d` | `ef75442`; `8757ec0` at integration |
| P8-T17 Test-runs on every system | B | `b44b737` | `940d951` | — |
| P8-T18 Samples from a session | B | `f7f85d2` | `725bdca` | — |
| P8-T19 Plugin items | C | `07ca585` | `d8f93f0` | — |
| P8-T20 Skill files, imports, keyboard settings | C | `e1145ee` | `fd220ce` | — |
| P8-T21 Moving a key into a connection profile | D | `f92b095` | `d1fee99` | `9fd423c` |
| P8-T22 Changes made outside Peroun | D | `4003a7f` | `43c4907` | — |
| P8-T23 Other agents' files | E | `e977ab3` | `d43c24b` | `cf95c4a`, `76aedf1` |
| P8-T24 The view's new rows, the Other agents tab | F | `643b01f` | `7f28203`, `a188a6e` | — |
| P8-T25 Session samples, key moves, the shell in the UI | F | `76346e8` | `93b7a9c` | `d4d2828` |
| P8-T26 Verification and 0.12.0 | — | the cross-lane tests and the scene keys | the final-review fix wave, the scenes and visual fixes, this record | — |

The lanes merged into `lane/p8b-int`: A `589c991`, B `21cb094`, C `49f3b87`, D `38eec6d`,
E `a78e7d3`, F `6b50de5`. P8-T13 is the umbrella: the spec, plan and tasks (`95174bf`) and the
design review rounds (`9b82588`, `01bd6ed`, `c08ffdb`, `41acff0`).

## Probe facts

P8-S2 ran before any lane, on macOS and in the Linux container, with the agent headless under a
temporary home and config folder and the fake model service, and two ci-only tests for the hosted
Windows runner ([spike S11](../spikes/s11-config-follow-up-probe.md)). Its rulings, in short:

1. M1: the plan adds 0 B to the first chunk (P8-T14's graph is −20 B on 0.11.0's 173,178 B);
   `OtherAgentsTab` 270 B, `configApi` 622 B, `text` 671 B; `OtherAgentsTab.json` is the only new
   budget file. The cap is the starting release's first chunk plus 128 B.
2. M2: P8-T14's skeleton costs 80.8 KiB of binary and no crate.
3. M3: Plan 8's walker over 64 folders at the scan's caps takes 1.9 s per poll on macOS, so the
   poll's walk stops at `MAX_WATCHED_FILES` (5,000), which bounds a poll near 44 ms.
4. E1: on macOS and Linux a `bash` hook runs through `/bin/sh -c` whatever `PATH`, `SHELL` or
   `CLAUDE_CODE_SHELL` say (`dash` on Debian), and a `powershell` hook through `pwsh`, else
   `powershell`, on `PATH` with `-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command` and
   the exit-2 suffix. On Windows the bundled library's strings give `CLAUDE_CODE_GIT_BASH_PATH`,
   `git.exe` on `PATH`, `Git\bin\bash.exe` under the two program folders, then `pwsh.exe` on
   `PATH`, the two `PowerShell\7` folders and `powershell.exe` under `SystemRoot`. The hosted
   runner's E1 test (14 shell cases at up to 120 s each) reached the job's time limit after
   34 min without a report; it was not retried, lane B follows rulings 3 and 4 from the bundled
   library's strings, and real Windows `bash.exe` and `pwsh.exe` runs are P2-T16 rows.
5. E2: git 2.54.0 and 2.39.5 agree on the hunk-header rule for all 16 fixture pairs (17 headers):
   the nearest earlier line of the old text that starts with an ASCII letter, `_` or `$`, at most
   80 bytes, a cut character dropped whole.
6. E3: every plugin item is offered as `<plugin>:<name>`, beside a level's item of the same name;
   the listing run with the folder as `cwd` reads `enabled: true` exactly for the plugins a
   session there loads; manifest paths replace the default folders and manifest hooks add to
   `hooks/hooks.json`; a plugin's `CLAUDE.md` is not read.
7. E4: imports go four hops below the importing file, anywhere after a space and never in code;
   a backslash keeps a space; any text file loads, but Peroun reads Markdown imports only.
8. E5: the job object and `taskkill /T /F` design stands; the hosted runner's answer, 20 runs:
   the grandchild is in the job and ends about 20 ms after the job is closed or terminated, none
   is left, and `taskkill` afterwards finds nothing (exit 128), as the probe ruled.
9. E6: history holds a hook's `session_id`, `model`, `effort`, `context_window`,
   `permission_mode`, tool fields, prompt and stop fields; only `prompt_id`, `duration_ms`,
   `is_interrupt` and `permission_suggestions` come from the recorded sample.
10. E7: Plan 3's commands write only `enabledPlugins` and `extraKnownMarketplaces`, so
    `SERVER_KEYS` stays the poll's only filter; the session's own `outputStyle` write applies now.
11. E8: the other agents' files and sign-in names as the spec's table reads; no agent moved out.
12. E9: a running session takes a `keybindings.json` change within 4 s, and no binding is a code
    key.
13. E10 and E0: the real-app rows and a real `pwsh` on macOS or Linux went to P2-T16.

## Gates

| Check | Commit | Result |
| --- | --- | --- |
| `cargo xtask check` (macOS) | `69e0192` | Pass, 560 s: nextest 1,866 passed (52 skipped), Vitest 460 files and 1,651 tests; every coverage floor met (`app/src-tauri` 82.4 %, `peroun-config` 92.2 %, `app/ui` 94.5 % and `sidecar` 97.6 % of lines) |
| `cargo xtask linux` | `69e0192` | Pass, 1,513 s with a cold target: nextest 1,864 passed (52 skipped), every coverage floor met (`app/src-tauri` 82.5 %). The first run stopped at the linker with no space left on the container's disk; the gate's stale build cache was cleared and the run repeated |
| `cargo xtask windows-check` | `69e0192` | Pass, 3 s: only the new cross-lane test target needed checking, the rest was cached from earlier checks of `lane/p8b-int` |
| Hosted CI, Windows-only tests (P8-T17's and `windows_test_run_end_to_end`) | `2449e5f` | Pass on `windows-latest`. The first hosted runs (`7bca9cb`, `eb5e0c0`) failed 8 configuration tests: the core answers plain paths, and the tests expected Windows' `\\?\` form. The tests now build their expected paths in the plain form (a ruled mechanics fix), and other agents' file paths are shown plain too (`189876e`, `36e13c8`) |
| Hosted CI, Linux, Windows and macOS | `2449e5f` | Pass on all three. On Windows the coverage report's command line had grown past the system's limit (one object per test binary); the gate now hands the objects to `llvm-cov` in a response file, with the same numbers on macOS (`2449e5f`) |
| Private-word `references` | `eb5e0c0` | Pass, with the maintainer's private-word list set for the run and removed after it |
| Product-name sweep of lines added since 0.11.0 | merged `main` | Pass: the hits are identifiers (agent ids, the agents' own file, folder and environment variable names, the two key names the key move is offered for, a type name in a task's code block), in code style in prose |

## Bundle and binary

| Part | Budget | 0.11.0 | 0.12.0 |
| --- | --- | --- | --- |
| Initial JavaScript, gzip -9 | plan cap 173,319 B (0.11.0's first chunk plus 128 B) | 173,191 B | 173,198 B (+7 B) |
| Initial CSS, gzip -9 | none | 9,597 B | 9,597 B (no change) |
| `OtherAgentsTab` | 4 KiB (new) | — | 1,301 B |
| `ConfigView` / `ConfigForms` / `HookEditor` / `ConfigDiff` | 14 / 10 / 6 / 4 KiB | 6,766 / 6,287 / 4,282 / 1,083 B | 8,769 / 6,595 / 4,726 / 1,086 B |
| `ConfigDiffSlot`, `configApi`, `text` | 2 KiB each | 456 / 487 / 686 B | 478 / 642 / 889 B |
| Other changed or new chunks | their budgets | `ConfigView` CSS 972 B | `ConfigView` CSS 1,073 B (no budget, as in 0.11.0); no other chunk changed but for the hashes in its imports |
| `target/release/peroun` (macOS arm64) | none | 15,599,984 B | 16,030,032 B (+430,048 B, +2.8 %): the follow-up's configuration code in the crate and the host |

The bundle sizes are gzip -9 of the files `vite build` writes, on `main` for 0.12.0 and on an
export of `v0.11.0` for the lazy chunks of 0.11.0 (its first chunk as recorded at that release; the
export's own differs by 5 B in chunk hashes only). The binary was built with
`cargo build --release -p peroun --features tauri/custom-protocol` after the UI build, as for
0.11.0, in 131 s; only its file size was read. The gate reports no lazy chunk without a budget:
`bundle budget` passed, `OtherAgentsTab` 1.2 KB of 4 KB.

## Browser checks

On the demo build served on `127.0.0.1`, headlessly in the test browser driver: the six new
scenes (`config-plugin-items`, `config-imports`, `config-other-agents`, `config-run-session`,
`config-move-key`, `config-deleted`) plus `config-settings`, `config-hooks` and `chat`, light and
dark, at 1280×800, 900×700 and 1280×1200, with synthetic names (`alpha/`, `beta-project/`,
`demo-tools@demo-market`, `reviewer.md`) served by the demo's mocked core.

- 54 of 54 loads pass, in both rounds: no page scroll, nothing past its box (in
  `config-other-agents` and `config-move-key` too), no text cut, no console errors.
- Fresh loads fetch none of `ConfigView`, `OtherAgentsTab`, `ConfigForms`, `HookEditor` or
  `ConfigDiff`: none on the `empty`, `chat`, `settings`, `editor` and `config-notice` loads;
  `chat` and `settings` fetch `HooksItem` and `editor` fetches `ConfigDiffSlot`, as in 0.11.0.
  Opening the view on the Other agents tab loads `ConfigView`, its CSS and `OtherAgentsTab`.
- No request leaves the app's origin with each new scene open, nor while expanding a row, opening
  an other agent's file, choosing a session sample, "Review" in the key move and restoring a
  deleted file: none, over the scene loads, the fresh loads and the eight interactions; no console
  errors.
- Fixed in one wave and shot again: the view's warning and error lines used the colours meant
  for text on the warning and error backgrounds, so warnings were near black on the dark panel
  and errors near white on the light one. Warnings keep the text colour with a warning bar and
  errors take the alert colour with a danger bar (`398f862`, with a contrast test in both
  schemes). The measurements passed before the fix too; it came from reading the shots. The
  demo's mocked core also answers the plugin listing now, so no configuration scene's status line
  shows the demo's refusal (`fbc5ec7`).

## Cross-lane tests

`app/src-tauri/tests/config_follow_up_end_to_end.rs` checks what no single lane could, with a
temporary config directory and project, a fake `Consent`, `ProfileKeys` over
`peroun_secrets::MemoryStore`, Plan 8's fake sidecar (`fake-sidecar-config.mjs`) and an
`AgentHost` on it with two open default-agent sessions, one in the project and one elsewhere.
Results: 6 of 6 pass on macOS, three runs in a row (about 0.27 s each) and in the full check;
`windows_test_run_end_to_end` is built and linted by `cargo xtask windows-check` and runs on the
hosted Windows runner (passed on `2449e5f`).

- `outside_change_reaches_the_right_session_once`: a project `CLAUDE.md` written by the test,
  then the settle polls of the real `Watch`, gives the session in the project one restart notice
  and the other none.
- `outside_keybindings_change_is_not_announced`: with lanes C and D merged, the stamps list the
  user `keybindings.json`, and a change to it gives no session a notice (Decision 48).
- `own_save_is_announced_once_only`: an editor save of the same file gives Plan 8's notice once,
  and the polls after it give nothing.
- `moved_key_reaches_the_profile_then_leaves_the_file`: the key in the store, the user settings
  without it, no file under the backups folder holding the value, and one environment notice.
- `ruled_level_refuses_forms_hooks_and_editor`: with the provenance naming a user settings file
  outside the config directory, the overview rules the user level, and a form preview, a hook
  switch and an editor save of a user file are refused with the line.
- `plugin_items_from_the_fake_listing`: P8-S2's listing fixture gives the plugin's rows and
  hooks, read-only, with `plg-` ids that delete and the hook switch answer as unknown, and the
  overview's rows unchanged.
- `windows_test_run_end_to_end` (the hosted Windows runner): a project hook's run names
  `bash.exe` or `pwsh.exe`, answers its exit code and leaves no scratch folder.

## Final review

Four reviewers (security, core, UI, spec) on `8757ec0`, all "Ready with fixes": no Critical,
2 Important and 17 Minor. They were fixed in one
wave in three areas (host, configuration crate, UI), merged at `3b480b2`, `22b1d6d` and
`dff6f5e`, then re-reviewed, with three more fixes (`66d5c18`, `57ab25f`, `8cea14c`). Five of
them changed the spec (its "Amendments from the final review"):

1. A same-file ruling covers the recording folder's own files and its `.claude` folder, followed
   through a link, not projects below it; a user ruling covers the config folder as named.
2. A held preview's save is ruled at the level the owner aimed at as well as the routed file's;
   new files, deletes, restores, deleted-file restores and the off-record switch answer a ruled
   line as an error.
3. A skill file linked to another kind of file inside the level is reviewed as that file; an
   import row's path is masked as its name is; a repeated import gets its own id and opens
   nothing.
4. Another agent's file is read only when the listing found it in place and its canonical path
   stays inside its base with no sign-in name, before and after the read.
5. `masked_lines` masks inside a quoted string, so the line keeps its syntax.

The other fixes: the other agents' text pane takes focus so a keyboard can scroll it (Important),
and their file buttons name the level and the agent; a button a ruling disables shows the ruling's
line next to it; a chosen session sample shows while it is read; focus lands in the deleted-file
list after a restore; the profile name field and the move button carry their descriptions; a
masked value is not moved into the keychain; the fixtures README's pair count and P8-T23's
Behaviour text; and the task files' statuses, set here. One finding was ruled instead: the
managed case of a blind key-move test was changed by its lane and stands, with a new test that a
managed target moves no key out of the managed file (`8cea14c`).

Left as Minor, noted in the re-reviews: the Settings tab repeats a ruling's line under each
section when it covers every writable level; when the reload after a restore fails, focus stays
on the page; a base that is a file named by a variable is followed through a link; a skill file
linked to an in-level file shares that file's id, so a linked `CLAUDE.md`'s imports also list
under the skill file; hook edits by hook id and a preview's follow-up still rule at the routed
file's level.

## Rulings

Recorded in the plan's ledger; the binding ones:

- The release is 0.12.0, the minor after 0.11.0 (Decision 33), and the plan cap is 0.11.0's first
  chunk plus 128 B.
- P8-S2's rulings amended the spec, plan and task files before the lanes, and the final review's
  amendments after them; the task texts were brought in line with the latter (`7bca9cb`).
- Lane stub tests were retired by each lane's first implementer, in its own `test` commit;
  mechanics-only fixes to blind tests (imports, names, shapes, `cfg` gates, lints) were allowed
  where a test contradicted P8-T14's interfaces, and a blind test that met P8-T14's edit of the
  same lines kept both.
- Lane A: the diff fixtures are 16 pairs (17 headers), and U+061C joins the shared list of hidden
  characters. Lane D: P8-T14's fake keychain reads back what it stored. Lane E: the word-rule case
  keeps the masked line it expects. Each was a test-contract fix.
- Two Plan 8 UI tests follow the intended changes (`e632ee9`): the Other agents line is gone
  (the tab replaces it), and the `config-files` scene expects seven groups; the demo scenes gave
  the keyboard group its data and restored the check that every group has rows.
- The hosted runner's E1 test is not retried (above); E5 matched the probe.
- Ruled refusals of new files, deletes, restores, deleted-file restores and the off-record switch
  answer an error, as frozen tests assert (spec amendment 2).
- For an agent whose base defaults to the home folder, the base stays the home folder, shown
  masked.
- Switching a hook to the state it is in answers "on already" or "off already" before the ruling:
  nothing is written and the line is true.

## Manual checks added

An "Agent configuration follow-up (0.12.0)" list for
[P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md), in that file's form, for macOS,
Windows and Linux in a release build with the owner's own configuration and plugins, read-only
rows first: plugin rows with the owner's real plugins; a skill's files and an instruction file's
imports; the Other agents tab on a machine with their files, nothing written and values hidden;
a hook test-run on Windows through `bash.exe` and `pwsh.exe`, the confirmation naming the shell;
a session sample from a real session; a key moved to a profile and a session started with that
profile; an outside edit of `CLAUDE.md` with a session open and its notice; a deleted file
restored after a restart; every row of "Agent configuration follow-up probe (P8-S2)" again on
0.12.0; and About Peroun shows 0.12.0. P8-S2's own rows (E10: Windows shells, a real `pwsh` on
macOS or Linux, a key move, an outside `CLAUDE.md` edit and a `keybindings.json` change, the
Other agents tab) were already in the file and are not repeated.

## Known limits

- Other agents' files are read-only text, for the agents whose makers document them: no edit, no
  search and no effective values. A file that appears after the tab's listing reads only after the
  next listing.
- Plugin items are read-only and their hooks are not test-run. Plugin rows can be a Refresh late
  after a change in the Plugins view, and a listing during an install may show a half-installed
  plugin; a plugin folder outside the agent's `plugins/` folder is counted, not read.
- A backup the key move cannot read or rewrite keeps the key, and the save says how many; a
  backup rewritten in place no longer restores the key.
- Only the agent's key (`ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`) moves to a profile; other
  secret-looking values keep Plan 8's warning.
- A session sample is not masked, as the chat already showed its values; it takes its fields from
  Peroun's history (`prompt_id`, `duration_ms`, `is_interrupt` and `permission_suggestions` stay
  as the recorded sample has them, and a tool other than `Bash` gets its result's text as
  `tool_response`), keeps the scratch folder as `cwd` and covers tool, prompt and stop events
  only; other events keep the recorded sample.
- Outside changes are told 5 to 15 s after they settle, only while a default-agent session is
  open, and never for changes that apply at once or for memory. A hand edit of only the plugin
  and marketplace keys gets no notice.
- At most 5,000 files and 64 folders are watched for outside changes; a file past the cap gets no
  notice, and the next overview still shows the change.
- A read-only ruling can be one overview old. A failed provenance call leaves the level writable,
  as in 0.11.0; a `Local` file stays writable under a same-file ruling; a project-level file
  reached some other way through a link is not refused.
- A Windows test-run follows the agent's shell search as P8-S2 read it, and a process that breaks
  away from the job may outlive the run. On macOS and Linux a `bash` hook runs through `/bin/sh`
  (`dash` on Debian) as in a session, so a bash-only hook fails its test-run as it fails there.
- Imports outside the agent's folders and the known folder are listed, neither read nor opened
  from the view; only Markdown imports are read, so an imported `.txt` or `.json` the agent loads
  shows unread.
- A backup of a deleted file under a folder no longer known stays in the data folder, unlisted.

## Release

| Step | Result |
| --- | --- |
| Dry run on `release-dry/0.12.0` | Linux x64, Linux arm64 and Windows builds pass (twice); the hosted macOS runner was not acquired either time, so the full macOS gate on the same commit stands in (534 s) |
| Release workflow publishes "Peroun 0.12.0" | Pass: tag `v0.12.0` on `e4c3682`, run 52272874478, all five build jobs and the publish job green, 12 assets |
| Attestations | 11 of 11 assets in `SHA256SUMS` carry a build attestation |
| The tap, the bucket and the README's download links | Tap `b6c4561`, bucket `48ca084`; the README's Linux lines point at 0.12.0 |

## Open: maintainer

- The P2-T16 "Agent configuration follow-up (0.12.0)" rows and the P8-S2 rows on a real desktop,
  on each system.
- What is left (P8-T27): the two parts moved out of the plan when their conditions hold, other
  agents' files edited and merged into effective values, plugin hooks test-run, session samples
  for the other events and notices for changes that apply at once, as the owner asks after using
  0.12.0.
