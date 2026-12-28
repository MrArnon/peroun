# Plan 8b verification (0.12.0 agent configuration follow-up)

- Date: 2026-12-28
- Machine: an Apple-silicon Mac (macOS arm64); Linux in the `cargo xtask linux` container and on
  the hosted runner; the Windows build through `cargo xtask windows-check`, and the Windows-only
  tests on the hosted Windows runner; the demo build in the test browser driver's headless engine,
  with no visible browser and no app window
- Commit range: `TBD`, from the design (`95174bf`, on `lane/p8b-design`) through the probe
  (`lane/p8b-s2`), the interfaces (`lane/p8b-0`), lanes A to F, the final-review fix wave and the
  verification lanes, merged at `lane/p8b-int` `TBD`, then into `main`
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
against them. Each lane's first test author retired its lane's stub tests.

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
   runner's E1 answer: `TBD`.
5. E2: git 2.54.0 and 2.39.5 agree on the hunk-header rule for all 16 fixture pairs (17 headers):
   the nearest earlier line of the old text that starts with an ASCII letter, `_` or `$`, at most
   80 bytes, a cut character dropped whole.
6. E3: every plugin item is offered as `<plugin>:<name>`, beside a level's item of the same name;
   the listing run with the folder as `cwd` reads `enabled: true` exactly for the plugins a
   session there loads; manifest paths replace the default folders and manifest hooks add to
   `hooks/hooks.json`; a plugin's `CLAUDE.md` is not read.
7. E4: imports go four hops below the importing file, anywhere after a space and never in code;
   a backslash keeps a space; any text file loads, but Peroun reads Markdown imports only.
8. E5: the job object and `taskkill /T /F` design stands; the hosted runner's answer: `TBD`.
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
| `cargo xtask check` (macOS) | `TBD` | `TBD` (result, duration, coverage floors) |
| `cargo xtask linux` | `TBD` | `TBD` (result, duration) |
| `cargo xtask windows-check` | `TBD` | `TBD` (result, duration) |
| Hosted CI, Windows-only tests (P8-T17's and `windows_test_run_end_to_end`) | `TBD` | `TBD` |
| Hosted CI, Linux, Windows and macOS | `TBD` | `TBD` |
| Private-word `references` | merged `main` | `TBD` |
| Product-name sweep of lines added since 0.11.0 | merged `main` | `TBD` |

## Bundle and binary

| Part | Budget | 0.11.0 | 0.12.0 |
| --- | --- | --- | --- |
| Initial JavaScript, gzip -9 | plan cap `TBD` B (0.11.0's first chunk plus 128 B) | `TBD` | `TBD` |
| Initial CSS, gzip -9 | none | `TBD` | `TBD` |
| `OtherAgentsTab` | 4 KiB (new) | — | `TBD` |
| `ConfigView` / `ConfigForms` / `HookEditor` / `ConfigDiff` | 14 / 10 / 6 / 4 KiB | 6.7 / 6.3 / 4.3 / 1.1 KB | `TBD` |
| `ConfigDiffSlot`, `configApi`, `text` | 2 KiB each | 456 / 487 / 686 B | `TBD` |
| Other changed or new chunks | their budgets | `TBD` | `TBD` |
| `target/release/peroun` (macOS arm64) | none | 15,599,984 B | `TBD` |

The gate reports no lazy chunk without a budget: `TBD`.

## Browser checks

On the demo build served on `127.0.0.1`, headlessly in the test browser driver: the six new
scenes (`config-plugin-items`, `config-imports`, `config-other-agents`, `config-run-session`,
`config-move-key`, `config-deleted`) plus `config-settings`, `config-hooks` and `chat`, light and
dark, at 1280×800, 900×700 and 1280×1200, with synthetic names (`alpha/`, `beta-project/`,
`demo-tools@demo-market`, `reviewer.md`) served by the demo's mocked core.

- `TBD` of 54 loads pass: no page scroll, nothing past its box (in `config-other-agents` and
  `config-move-key` too), no text cut, no console errors.
- Fresh loads fetch none of `ConfigView`, `OtherAgentsTab`, `ConfigForms`, `HookEditor` or
  `ConfigDiff`: `TBD`.
- No request leaves the app's origin with each new scene open, nor while expanding a row, opening
  an other agent's file, choosing a session sample, "Review" in the key move and restoring a
  deleted file: `TBD`.
- Fixed in one wave and shot again: `TBD`.

## Cross-lane tests

`app/src-tauri/tests/config_follow_up_end_to_end.rs` checks what no single lane could, with a
temporary config directory and project, a fake `Consent`, `ProfileKeys` over
`peroun_secrets::MemoryStore`, Plan 8's fake sidecar (`fake-sidecar-config.mjs`) and an
`AgentHost` on it with two open default-agent sessions, one in the project and one elsewhere.
Results: `TBD`.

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

`TBD` reviewers on `TBD`: `TBD` Critical, `TBD` Important and `TBD` Minor. They were fixed in one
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

The other fixes: `TBD`.

## Rulings

Recorded in the plan's ledger; the binding ones:

- The release is 0.12.0, the minor after 0.11.0 (Decision 33), and the plan cap is 0.11.0's first
  chunk plus 128 B.
- P8-S2's rulings amended the spec, plan and task files before the lanes, and the final review's
  amendments after them; the task texts were brought in line with the latter (`7bca9cb`).
- Lane stub tests were retired by each lane's first test author.
- `TBD`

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
| Dry run on `release-dry/0.12.0` | `TBD` |
| Release workflow publishes "Peroun 0.12.0" | `TBD` |
| Attestations | `TBD` |
| The tap, the bucket and the README's download links | `TBD` |

## Open: maintainer

- The P2-T16 "Agent configuration follow-up (0.12.0)" rows and the P8-S2 rows on a real desktop,
  on each system.
- What is left (P8-T27): the two parts moved out of the plan when their conditions hold, other
  agents' files edited and merged into effective values, plugin hooks test-run, session samples
  for the other events and notices for changes that apply at once, as the owner asks after using
  0.12.0.
