# Release 1.2.0 Implementation Plan (Plan 12)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** close the 1.1.1 final review's left items in the sign-in (core and page), add a tick to
the activity bar's checklist and folded categories to Settings, and release it all as **1.2.0**
after one test round, under the owner's release rule, by 18:00 EET on 2026-12-31.

**Architecture:** `agents/account.rs` drops a code's echo at the tap, drains before a tab's
Ctrl+C, opens one tab per connection under a lock, shares an in-flight status and stamps at the
answer; `extensions/core.rs` gains `open_login`, which answers a live MCP login tab again. The
sign-in page keeps a live region mounted, clears a stale alert, refocuses the code field and keeps
asking an ended-signed-in tab's state. `ContextMenu` draws a tick on checked checkbox items;
`SettingsView` wraps its sections in folds stored like the session groups.

**Tech stack:** as 1.1.1; no new dependency.

**Base:** `lane/p12-design` (this design, from `main` at `8af320bc`, 1.1.1). After the design
review, `lane/p12-int` is made from it; every lane (`lane/p12-a`, `lane/p12-b`, `lane/p12-c`),
its test branch and P12-T05 start from `lane/p12-int`. Local `main` stays where it is.

**Spec:** `docs/specs/2026-12-31-release-1-2-0.md` (Decisions and later Amendments binding).

**The release rule (the owner's, binding).** P12-T05 tags v1.2.0 on a remote branch
`release/1.2.0` and runs the release workflow there, which publishes a pre-release. The remote
`main`, the tap, the bucket and the README's download links stay on 1.1.1 until the owner checks
and merges; P12-T05 does not push `main` or update them, and never touches another `release/*`
branch.

## Global Constraints

Plan 1's and Plan 2's Global Constraints apply unchanged (`/tmp/peroun-briefs/global-constraints.md`
holds them), plus the owner rules:

- Identity MrArnon <max.polyakov.vrn@gmail.com> only; no employer or organisation names anywhere.
- No brand or product names in UI text or docs prose; agent programs only as commands in code spans.
- Never take focus from the owner's browser: headless browser checks only, never a built app
  binary, no `open -a`, no `qlmanage -p`, no `cargo tauri dev`.
- Never install anything globally; never push, stash or amend from an agent; `--no-verify` only
  for test authors in sparse trees.
- Tests never touch the owner's real config or home; fixtures are synthetic, fake values obviously
  fake; no real agent CLI and no paid model.
- Windows-only tests run on the hosted Windows runner, with margins in seconds.
- Rust lanes never edit crate roots and run `cargo clippy --workspace --all-targets -- -D warnings`.
- Load rule: implementers run `cargo xtask check --fast`, `cd app/ui && npx vitest run && npx tsc
  --noEmit`, targeted cargo tests and, for Rust, `cargo xtask windows-check`; never the full
  `cargo xtask check` (the controller runs it after merges).
- Edits in hunks of at most 80 lines; comments minimal and free of task ids.

## Review Focus

- **No code copy survives** (A1, A6): the tap drops the echo before it is stored; the base64 string
  is zeroed; no error, event or `Debug` output holds a code.
- **Drain and atomicity** (A2 to A5): no Ctrl+C before 2,000 ms after the first `signedIn` answer,
  none off the same prompt appearance; two concurrent sign-ins answer one tab; never two status
  runs for one folder; spacing and drain measured from the answer.
- **B4 and A2 together**: the follow-up is what makes the drained Ctrl+C happen; bounded to 12
  calls or 60 s; no timer left after `ended`.
- **Accessibility**: the ended live region is mounted empty; focus after a failed send is on the
  field; fold toggles are buttons with `aria-expanded` and `aria-controls` inside `h3`; the tick is
  `aria-hidden` and `aria-checked` is unchanged.
- **Settings folds keep state**: an opened, then folded body stays mounted (a running sign-in in
  Connections survives a fold); an unopened body is not rendered.
- **Budgets**: first chunk +0 B; `SettingsView` within 6 KiB; others kept.
- **Blind tests unchanged**: `git diff <test_commit> HEAD -- <test paths>` is empty per lane.

## Lanes and file ownership

Lanes are file-disjoint. A lane edits only its files; a needed change elsewhere is a concern to
the controller.

| Lane | Task | Files (implementation) | Tests |
| --- | --- | --- | --- |
| A | P12-T02 | `app/src-tauri/src/agents/account.rs`; `app/src-tauri/src/extensions/core.rs` (`open_login`, the `logins` field and its constructor line); `app/src-tauri/src/extensions/commands.rs` (`ext_mcp_login` only); `app/src-tauri/src/extensions/mcp.rs` (`LoginOpened` derives only) | `app/src-tauri/tests/account_native.rs` (new tests beside its `Rig`; one named test changed); `app/src-tauri/tests/mcp_sign_in.rs` (harness and new tests); `app/src-tauri/tests/helpers/account_harness.rs` (additions) |
| B | P12-T03 | `app/ui/src/profiles/SignInGuide.tsx`, `app/ui/src/profiles/AccountSignIn.tsx`, `app/ui/src/workspace/otherFolders.tsx`, `app/ui/src/profiles/signInGuide.css` | new `app/ui/tests/p12-sign-in/**` |
| C | P12-T04 | `app/ui/src/explorer/ContextMenu.tsx`, `app/ui/src/explorer/explorer.css`, `app/ui/src/workspace/activityMenu.tsx`, `app/ui/src/workspace/SettingsView.tsx`, new `app/ui/src/workspace/settingsFolds.tsx`, `app/ui/src/editor/lsp/LanguageSettings.tsx` and `app/ui/src/agents/AgentSettings.tsx` (outer wrapper only), `app/ui/src/App.css` (the fold rules), `app/ui/src/demo/**`, `app/ui/lazy-chunks.d/SettingsView.json` | new `app/ui/tests/p12-settings/**`, `app/ui/tests/p12-activity/**`, `app/ui/tests/demo/**` (the two scenes) |
| — | P12-T05 | after the merges: version files, `CHANGELOG.md`, `README.md`, `docs/images/**`, `docs/verification/plan-12.md`, `docs/tasks/P2-T16-*.md`, task front matter | new `app/ui/tests/p12-release/**` |

**Shared files:** none is edited by two lanes. Changelog fragments are per lane:
`changelog.d/sign-in-core-hardening.fixed.md` (A), `changelog.d/sign-in-page-fixes.fixed.md` (B),
`changelog.d/activity-bar-ticks.added.md` and `changelog.d/settings-folds.added.md` (C).
`app/ui/src/api.ts` and the IPC signatures do not change (B4 calls the existing
`accountSignInTabState`); `lib.rs` and crate roots do not change. Lanes merge into `lane/p12-int`
in the order A, B, C; each merge is followed by the controller's full gate. Lane A's branch runs
on the hosted runners (`ci/p12-a`, Windows among them) before its merge.

Lane C's test author changes two 1.1.1 tests whose item text the tick changes (spec D1):
`app/ui/tests/p11-activity/checklist.test.tsx` and `app/ui/tests/demo/release111-scenes.test.tsx`;
both are named in P12-T04 and owned by lane C for this plan.

No probe and no interfaces task: every item lives in code read for this design, and no lane calls
an entry point another lane adds (B4 relies on A2 only in behaviour; each lane's tests stand alone).

## Estimate

Design review 20 min; blind tests 30 min (three in parallel); lanes 60 min (in parallel); merges and
gates 30 min; P12-T05 (final review, one fix wave, dry run, pre-release) 120 min. Done by 17:30 EET.

### P12-T02: The sign-in in the core (lane A)

- [ ] Blind tests in `account_native.rs` and `mcp_sign_in.rs`; one named test in
  `account_native.rs` changed by the test author.
- [ ] A1 to A6 in `account.rs`; A3's `open_login` and `ext_mcp_login`.

### P12-T03: The sign-in page (lane B)

- [ ] Blind tests in `app/ui/tests/p12-sign-in/`.
- [ ] B1 to B4; B5's order pinned.

### P12-T04: The tick and Settings categories (lane C)

- [ ] Blind tests in `app/ui/tests/p12-activity/`, `p12-settings/`, demo scenes.
- [ ] C1, C2, C3; `SettingsView` budget 6 KiB.

### P12-T05: Verification and 1.2.0 (after the lanes)

- [ ] Gates on `lane/p12-int`; cross-lane tests; bundle and binary tables against 1.1.1.
- [ ] Demo scenes `p12-*` headless in both themes at three sizes; no new chunk at start; no request
  outside the app.
- [ ] README line and shot; `docs/verification/plan-12.md`; P2-T16 rows.
- [ ] Final review (UI, core, spec), one fix wave, re-review.
- [ ] Changelog `[1.2.0]`; version 1.2.0; dry run; `release/1.2.0`, the tag, the workflow watched;
  pre-release; the owner asked to check.

## Deferred

- UI M5 (spec, Not in this plan).
- Account connections for other agents:
  [P11-T10](../tasks/P11-T10-account-connections-for-other-agents.md),
  Plan 13, 1.3.0.
