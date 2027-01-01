# Release 1.3.0 Implementation Plan (Plan 13)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** keep the computer awake while AI sessions work, start Settings folded, guide a missing
Node, add account connections for other agents, ship the updates 1.2.0 held back (parquet 60 with
the guard re-derived, jsdom 31, TypeScript 7), close 1.2.0's known limits, add six researched
features for long unattended runs, and release it all as **1.3.0** under the owner's release rule.

**Architecture:** a new `power.rs` holds one system sleep hold while work counts (core chat turns
plus the window's report); `peroun-paths::node` finds and grades Node, and a lazy Node panel
guides; `settingsFolds.tsx` reads an absent list as all folded; account kinds per agent follow the
probe through an `AccountSpec` on the agent rows; the Parquet guard mirrors 60.3.0; the quit guard
counts sessions beside unsaved editors; `interrupted.rs` keeps a small record per running turn.

**Tech stack:** as 1.2.0; parquet 60.3.0, jsdom 31, TypeScript 7; no new crate (the `windows`
crate gains its `Win32_System_Power` feature).

**Base:** `lane/p13-design` (this design, from `main` at `ce96ff92`, 1.2.0). After the design
review, `lane/p13-int` is made from it. P13-S1 and P13-T02 start from `lane/p13-int`; T02 merges
first; every lane (`lane/p13-a` to `lane/p13-h`), its test branch and P13-T11 start from
`lane/p13-int` after T02's merge (lane C after S1's amendments too). Local `main` stays.

**Spec:** `docs/specs/2027-01-01-release-1-3-0.md` (Decisions and later Amendments binding).

**The release rule (the owner's, binding).** P13-T11 tags v1.3.0 on a remote branch
`release/1.3.0` and runs the release workflow there, which publishes a pre-release. The remote
`main`, the tap, the bucket and the README's download links stay on 1.2.0 until the owner checks
and merges; P13-T11 does not push `main` or update them, and never touches another `release/*`
branch.

## Global Constraints

Plan 1's and Plan 2's Global Constraints apply unchanged, plus the owner rules:

- Identity MrArnon <max.polyakov.vrn@gmail.com> only; no employer or organisation names anywhere.
- No brand or product names in UI text or docs prose; agent programs only as commands in code spans.
- Never take focus from the owner's browser: headless browser checks only, never a built app
  binary, no `open -a`, no `qlmanage -p`, no `cargo tauri dev`.
- Never install anything globally; never push, stash or amend from an agent; `--no-verify` only
  for test authors in sparse trees.
- Tests and probes never touch the owner's real config or home; fixtures are synthetic, fake
  values obviously fake; no real agent CLI sign-in and no paid model.
- **Keep-awake tests never hold the real machine's sleep** except P13-S1's bounded probe
  (at most 10 s per hold, released and checked released); lane tests use the fake backend.
- Windows-only tests run on the hosted Windows runner, with margins in seconds.
- Rust lanes never edit crate roots and run `cargo clippy --workspace --all-targets -- -D warnings`.
- Load rule: implementers run `cargo xtask check --fast`, `cd app/ui && npx vitest run && npx tsc
  --noEmit`, targeted cargo tests and, for Rust, `cargo xtask windows-check`; never the full
  `cargo xtask check` (the controller runs it after merges).
- Edits in hunks of at most 80 lines; comments minimal and free of task ids.

## Review Focus

- **The hold is released**: on the last work's end (after the 2 s settle), on the switch off, at
  exit and on a window reload's reset; never two holds; the Windows hold on its own thread; the
  Linux child killed at exit (no orphan).
- **Nothing downloaded, nothing run** but `node --version` (3 s) and, on "Check again", one login
  shell; no link opened; the copy lines are text.
- **Isolation of other agents' sign-ins**: each kind's folder is Peroun's own, the owner's
  configuration is never read or copied, delete signs out first, no browser opens outside the
  recording opener in tests.
- **The Parquet guard mirrors 60.3.0**: one hostile test per difference; the bool-list skip;
  every struct table checked against 60's Thrift code; the 57 tests unchanged and green.
- **No message text on disk** from Q2; drafts only in window storage; nothing sent by Peroun on
  its own (Q2 fills, C1 sends only what the owner queued, once).
- **Quit never blocked by a shutdown**; the two dialogs in order; Escape keeps working.
- **Accessibility**: the indicator has a name; fold toggles' names without chevrons (L3); the
  quit dialog's default; the Node panel's copy buttons named by what they copy.
- **Budgets** as the spec's table; **blind tests unchanged**: `git diff <test_commit> HEAD --
  <test paths>` is empty per lane.

## Lanes and file ownership

Lanes are file-disjoint after P13-T02. A lane edits only its files; a needed change elsewhere is
a concern to the controller.

| Lane | Task | Files (implementation) | Tests |
| --- | --- | --- | --- |
| — | P13-S1 | none (probe scripts in `/tmp/peroun-p13-probe/`); report to the controller | — |
| — | P13-T02 | the frozen files below, stubs only | `app/ui/tests/interfaces-13/**`, `app/src-tauri/tests/interfaces_13.rs` |
| A | P13-T03 | `app/src-tauri/src/power.rs`, `app/src-tauri/src/node_check.rs`, `crates/peroun-paths/src/node.rs`, `crates/peroun-paths/src/shell.rs`, `crates/peroun-git/src/step.rs` (the wait), `packaging/**`, `app/src-tauri/tauri.conf.json` (`linux.*.recommends` only), `app/src-tauri/Cargo.toml` (the `windows` feature), `xtask/src/**` template renderers if they need it | `app/src-tauri/tests/power_*.rs`, `app/src-tauri/tests/node_status.rs`, `crates/peroun-paths/tests/node_*.rs`, `crates/peroun-paths/tests/login_read_once.rs`, `crates/peroun-git/tests/step_cancel_wait.rs`, `xtask/tests/packaging_templates.rs` |
| B | P13-T04 | `app/ui/src/workspace/settingsFolds.tsx`, `workspace/NodePanel.tsx` + `node-panel.css`, `workspace/settings13/KeepAwakeRows.tsx`, `StatusBar.tsx`, `workspace/activityReport.ts`, `workspace/needYouCycle.ts`, `keyboard.ts`, `chat/ChatView.tsx` (the header only), `App.css`, `demo/release130.ts` | `app/ui/tests/setup.ts` (the seed), `app/ui/tests/p13-settings/**`, `p13-node/**`, `p13-awake/**`, `p13-header/**`, `p13-next/**`, `p13-groups/**`; the named `p12-settings` tests changed |
| C | P13-T05 | `app/src-tauri/src/profiles.rs`, `app/src-tauri/src/agents/account.rs`, `app/src-tauri/src/agents/signin.rs`, `crates/peroun-agents/src/{rows,table,resolve}.rs`, `app/ui/src/profiles/**` except `SignInGuide.tsx` | `app/src-tauri/tests/account_agents.rs`, `app/src-tauri/tests/helpers/agent_accounts.rs`, `crates/peroun-agents/tests/account_rows.rs`, `app/ui/tests/p13-accounts/**` |
| D | P13-T06 | `crates/peroun-tables/**`, `Cargo.lock` | `crates/peroun-tables/tests/parquet_60.rs`; the pin test's one line |
| E | P13-T07 | `package.json`, `app/ui/package.json`, `sidecar/package.json`, `package-lock.json`, `app/ui/src/viewer/pdf/PdfView.tsx` | the 14 failing files (mechanics only, named), `sidecar/tests/plan-events.test.ts`, `app/ui/tests/p13-pdf/**` |
| F | P13-T08 | `app/src-tauri/src/editor/guard.rs`, `app/src-tauri/src/interrupted.rs`, `app/ui/src/workspace/QuitDialog.tsx`, `workspace/edits.ts`, `chat/InterruptedLine.tsx` + `interrupted.css`, `workspace/interruptedMarks.tsx`, `workspace/settings13/QuitGuardRow.tsx`, `demo/release130Quit.ts` | `app/src-tauri/tests/quit_guard.rs`, `app/src-tauri/tests/interrupted.rs`, `app/ui/tests/p13-quit/**`, `p13-interrupted/**` |
| G | P13-T09 | `app/ui/src/chat/planLimits/PlanLimits.tsx`, `chat/limitContinue.ts`, `chat/drafts.ts`, `chat/sessionStore.ts`, `chat/Composer.tsx`, `workspace/draftMarks.tsx`, `workspace/settings13/{DraftsRow,SoundRows}.tsx`, `app/src-tauri/src/notify.rs`, `demo/release130Drafts.ts` | `app/src-tauri/tests/notify_sound.rs`, `app/ui/tests/p13-continue/**`, `p13-drafts/**`, `p13-sounds/**` |
| H | P13-T10 | `app/src-tauri/src/pty.rs`, `app/ui/src/releaseLimits.ts`, `app/ui/src/profiles/SignInGuide.tsx` (the import), `app/ui/src/chat/tool-card.css`, `docs/specs/2026-12-31-release-1-2-0.md`, `docs/tasks/P12-T02-*.md`, `P12-T03-*.md`, `docs/specs/2027-01-12-release-1-1-1.md` (Intent), `docs/tasks/P2-T16-*.md` (one row) | `app/src-tauri/tests/pty_secret.rs`, `app/ui/tests/p13-leftovers/**` |
| — | P13-T11 | after the merges: version files, `CHANGELOG.md`, `README.md`, `docs/images/**`, `docs/verification/plan-13.md`, `docs/tasks/P2-T16-*.md`, task front matter, the bot pull requests' merges | `app/ui/tests/p13-release/**` |

**Frozen by P13-T02** (no lane edits them afterwards): `app/src-tauri/src/activity.rs`,
`app/src-tauri/src/lib.rs` (module lines,
`manage`, command registration, the run events' calls), `crates/peroun-paths/src/lib.rs`,
`app/src-tauri/src/settings.rs` (the new fields), `app/src-tauri/src/agent/host.rs` (the turn
observer), `app/ui/src/api.ts`, `app/ui/src/agent-types.ts`, `app/ui/src/workspace/SettingsView.tsx`
(the row slots and the jsdom names), `workspace/EmptyState.tsx` (the Node panel slot),
`SessionSidebar.tsx` (the row marks slot), `workspace/RowMarks.tsx`, `workspace/Workspace.tsx`
(the report hook's call), `chat/ChatView.tsx` (the
interrupted line's mount; lane B keeps the header), `demo/scenes.ts`, `app/ui/lazy-chunks.d/**`,
the inline-child names in the jsdom 31 test files' production elements, `PtyHub::write_secret`'s
stub in `pty.rs` and its one call in `account.rs`.

**Changelog fragments**, each lane its own: `keep-awake-core.added.md` and
`node-guide-core.added.md` (A), `keep-awake-panel.added.md`, `node-guide-panel.added.md` and
`settings-folded.changed.md` (B), `agent-accounts.added.md` (C), `parquet-60.changed.md` (D),
`deps-jsdom-typescript.changed.md` (E), `quit-and-interrupted.added.md` (F),
`continue-drafts-sounds.added.md` (G), `known-limits.fixed.md` (H).

**Merges** into `lane/p13-int` in the order T02, D, E, A, B, H, F, G, C; each followed by the
controller's full gate. Lanes A, C and H run on the hosted runners (`ci/p13-a`, `ci/p13-c`,
`ci/p13-h`, Windows among them) before their merge; the controller pushes.

## Estimate

Design review 30 min; S1 60 min beside T02 60 min; blind tests 45 min (in parallel); lanes 90 min
(D and C up to 180); merges and gates 90 min; P13-T11 (final review, one fix wave, dry run,
pre-release) 180 min.

### P13-S1: The probe

- [ ] Other agents under isolation; keep-awake per system; Node paths; notification sound.

### P13-T02: Interfaces

- [ ] Stubs and the frozen files; interface tests green.

### P13-T03 to P13-T10: Lanes A to H

- [ ] Blind tests per task file; implementation inside the lane's files.

### P13-T11: Verification and 1.3.0

- [ ] Gates, the bot's pull requests, final review (UI, core, spec, security), one fix wave, the
  pre-release; the owner asked to check.

## Deferred

The spec's [Not in this plan](../specs/2027-01-01-release-1-3-0.md#not-in-this-plan).
