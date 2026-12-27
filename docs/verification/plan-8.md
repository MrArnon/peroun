# Plan 8 verification (0.11.0 agent configuration)

- Date: 2026-12-27
- Machine: an Apple-silicon Mac (macOS arm64); Linux and Windows on the hosted runners; the
  Windows build through `cargo xtask windows-check`; the demo build in the test browser driver's
  headless engine, with no visible browser and no app window
- Commit range: from the design (`84dbf3c`, on `lane/p8-design`) through the probe
  (`lane/p8-s1`), the interfaces (`lane/p8-0`), lanes A to F, the final-review fix wave and the
  verification lanes, merged at `lane/p8-int` `979d41b`, then into `main`
- Plan: [plan-8-agent-configuration.md](../plans/plan-8-agent-configuration.md); spec:
  [agent configuration](../specs/2026-12-30-agent-configuration.md); tasks P8-S1 and P8-T01 to
  P8-T12, with [P8-T13](../tasks/P8-T13-agent-configuration-follow-up.md) holding Plan 8b
- The owner's rule held throughout: the active window stays where it is. No app binary was run,
  no browser window opened and no `open -a` used. The agent program ran only in P8-S1, with a
  temporary home and config folder and the local fake model service; every other test uses
  synthetic files and fake agents.

## Features

| Group | Tasks | What the user gets |
| --- | --- | --- |
| Documents and checks | P8-T03 | Settings files edited in place with every other byte kept; checks that match what the agent accepts; secret values masked |
| Scan and overview | P8-T04 | Every level's files listed with stamps, the user, project and local levels side by side |
| Writes, backups and hooks | P8-T05, T06 | One write rule for forms, the editor and restores; ten backups per file; hooks turned off and on; test-runs with sample input |
| Provenance and notices | P8-T07 | The level each value comes from, as the agent decides; restart notices to the sessions a change reaches |
| The view and forms | P8-T08, T09 | Agent configuration in the activity bar: Settings, Hooks and Files tabs; forms per level; the review dialog |
| Hooks panel, editor, restart | P8-T10, T11 | The hook editor and its test-run panel; configuration files in the editor with the same review; Restart session |

## Gates

| Check | Commit | Result |
| --- | --- | --- |
| `cargo xtask check` (macOS) | `979d41b` | Pass, 406 s; every coverage floor met (`app/src-tauri` 81.7 % on `4902c76`) |
| `cargo xtask windows-check` | lanes and fix wave | Pass |
| Hosted CI | `ci/p8-int-525ca74` | Linux, Windows and macOS: every test passed but the env guard, which caught one test reading the real environment; fixed in `fbe5f9b` |
| Hosted CI | `ci/p8-int-979d41b` | Windows coverage of `app/src-tauri` 79.3 % (fixed with Windows run tests, `0b03f26`); Linux ran out of disk in the coverage build (fixed by freeing the runner's disk, `13f2101`) |
| Hosted CI, the release candidate | `59cc725` | Linux and Windows pass; the hosted macOS runner was not acquired twice, so a full local `cargo xtask check` on macOS on the same commit stood in (pass, 612 s). A yanked `field-offset` 0.3.7 was found by an earlier macOS run and replaced by 0.3.8 (`a7a57e7`) |
| Private-word `references` | merged `main` | No finding; the list file was deleted afterwards |
| Product-name sweep of lines added since 0.10.0 | merged `main` | Pass: the hits are identifiers (the agent's own environment variable and file names, read and written as they are; the CSS `cursor` property) |

## Bundle and binary

| Part | Budget | 0.10.0 | 0.11.0 |
| --- | --- | --- | --- |
| Initial JavaScript, gzip -9 | plan cap 173,452 B | 173,590 B | 173,191 B (the permission card and message actions moved to lazy chunks) |
| `ConfigView` / `ConfigForms` / `HookEditor` / `ConfigDiff` | 14 / 10 / 6 / 4 KiB | — | 6.7 / 6.3 / 4.3 / 1.1 KB |
| `ConfigDiffSlot`, `configApi`, `text` | 2 KiB each (added at integration) | — | 456 / 487 / 686 B |
| `target/release/peroun` (macOS arm64) | none | 14,557,984 B | 15,599,984 B (+1,042,000 B, +7.2 %): the configuration crate and the host's configuration module |

## Browser checks

The eight new scenes plus `chat`, `settings` and `editor`, light and dark, at 1280×800, 900×700 and
1280×1200: 66 of 66 loads pass after one fix wave (page never scrolls, nothing sticks out of its
box, no text cut). Fresh loads fetch none of the configuration chunks. No request leaves the app's
origin with any scene open or during the interactions (tab and folder switches, Review, Save,
Cancel, Run, ⌘S). Two UI fixes came from it: lone buttons kept to their width, and a level name
separated from the sentence after it. The editor scene shows `INSTRUCTIONS.md` so no product name
appears.

## Cross-lane tests

`app/src-tauri/tests/config_end_to_end.rs`: six tests over a real host on the fake sidecar with
two open sessions (editor and file-tree saves backed up and announced to the right session only,
hooks off and on, the agent's order, hooks and off records, hook ids), green five runs in a row.

## Final review

Four reviewers on `4902c76` (security, core, UI, spec): all "Ready with fixes", no Critical,
18 Important (several reported twice) and 21 Minor. All were fixed in one wave in three areas,
each re-reviewed clean: a higher `disableAllHooks: false` over a lower `true` now needs the native
confirmation; the test-run dialog is capped like the code confirmation; project search no longer
returns secret values from settings files; previews work without git; fixed file names compare by
case where the system folds it; shell lines anywhere in a command or skill body count as code;
the stamp poll opens no file and reads no keychain item; memory routes at the project level; and
the review dialog, editor saves, Hooks tab and forms states in the UI.

## Rulings

Recorded in the plan's ledger; the binding ones:

- Lane stub tests were retired by each lane's first implementer, and mechanics-only fixes to blind
  tests were allowed where they contradicted the frozen interfaces.
- Frozen-file changes were made by the controller on the lane that needed them (`lib.rs` Debug,
  `AgentHost::sidecar_request`, `typos.toml` entries, the ADR index).
- An unknown `permissions.defaultMode` is confirmed as code, not refused (the agent runs it as the
  default mode).
- Windows hook test-runs stay refused in 0.11.0; the hosted runner's facts are in the probe record
  and P8-T13.
- `memory_dir` names a project's folder from its plain path, so a canonical Windows path finds
  the agent's folder.
- Two harness fixes: the held-output test keeps its child out of the hook's group with `setpgrp`
  on every runner, and the Windows tree tests wait up to 90 s for their grandchild.
- The `zbus` 5 advisory is recorded in `deny.toml`: it has no fixed release and the Tauri plugins
  need it; `zbus` 6 is on 6.9.0.

## Release

| Step | Result |
| --- | --- |
| Dry run on `release-dry/0.11.0` (run 52158326925) | Pass: every build row green, publishing skipped. msi 11,579,392 B, setup.exe 8,023,733 B, portable zip 11,650,865 B; arm64 deb 12,387,938 B, aarch64 AppImage 87,980,552 B, aarch64 rpm 12,393,265 B; x64 dmg 10,576,087 B, aarch64 dmg 9,889,454 B; amd64 deb 12,804,454 B, amd64 AppImage 90,335,736 B, x86_64 rpm 12,807,873 B |
| Release workflow publishes "Peroun 0.11.0" | Published with 12 files: aarch64 dmg 9,889,462 B, x64 dmg 10,576,063 B, setup.exe 8,019,810 B, msi 11,579,392 B, portable zip 11,650,873 B, amd64 deb 12,804,106 B, arm64 deb 12,387,328 B, x86_64 rpm 12,807,478 B, aarch64 rpm 12,393,460 B, amd64 AppImage 90,323,448 B, aarch64 AppImage 88,001,032 B, `SHA256SUMS`; the tap and the bucket point at 0.11.0 |
| Attestations | Pass: the public attestations endpoint answers for all 11 files and `SHA256SUMS` |

## Open: maintainer

- The P2-T16 "Agent configuration (0.11.0)" rows and the P8-S1 rows on a real desktop, on each
  system.
- Plan 8b (P8-T13): Windows test-runs, the tag characters, one run-refusal rule, writes to a
  read-only user level, the git-free diff's hunk headers.
