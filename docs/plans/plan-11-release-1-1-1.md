# Release 1.1.1 Implementation Plan (Plan 11)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** make the default agent's sign-in native on any agent version (out of sight, closing on
its own, a code given in Peroun with a guide when one is needed, the stuck sign-in fixed at its
cause), let an MCP server that needs sign-in sign in from its problem row and keep that list
current, bring a hidden "Other folders" group back in one step, start a fresh machine calmly, let
the owner hide activity bar buttons, and release it all as **1.1.1** after one test round, under
the owner's release rule.

**Architecture:** the core's `agents/account.rs` decides the sign-in route by the agent's own help
instead of a version list, reads the status by its fields, polls it while a sign-in waits, takes a
pasted code into the waiting run's input or a sign-in tab's pty, and restarts a run for "Open
again"; `extensions/core.rs` picks the agent's `mcp login` or the agent itself for a server's
sign-in; `state.rs` sets no error while the projects folder is missing. The UI adds two lazy
chunks (`SignInGuide`, `activityMenu`), a checkbox kind in `ContextMenu`, and changes the sign-in
panel, the connection form, the MCP problem rows and watcher, the Other folders part of the session
list, Settings and the activity bar in place.

**Tech stack:** as 1.1.0; no new dependency.

**Base:** `lane/p11-design` (this design, from `release/1.1.0`'s head `5eec7046`, which is
`lane/p10-int`). P11-S1 commits on it; `lane/p11-int` is made from it after P11-S1; every lane and
P11-T09 start from `lane/p11-int`. Local `main` stays where it is.

**Spec:** `docs/specs/2027-01-12-release-1-1-1.md` (decided under the owner's delegation, with its
[Research](../specs/2027-01-12-release-1-1-1.md#research),
[Decisions](../specs/2027-01-12-release-1-1-1.md#decisions),
[Limits](../specs/2027-01-12-release-1-1-1.md#limits),
[Budgets](../specs/2027-01-12-release-1-1-1.md#budgets) and
[Interfaces](../specs/2027-01-12-release-1-1-1.md#interfaces)).

**The release rule (the owner's, binding).** P11-T09 tags v1.1.1 on a remote branch
`release/1.1.1` and runs the release workflow there, which publishes a tag off `main` as a
pre-release. The remote `main`, the tap, the bucket and the README's download links stay on 1.0.0
until the owner merges; P11-T09 does not push `main` or update them and never touches
`release/1.1.0`. The owner is asked to look only once everything is checked and on
`release/1.1.1`.

## Global Constraints

The Global Constraints of Plans 1 to 10 hold unchanged, plus:

- **Initial JS: one cap, 173,610 B** by the gate's measure (kept; 1.1.0's head measures
  169,600 B on `65e088d3`; P11-S1 M1 measures `5eec7046`). Allowances: P11-T02 100 B, lane E
  300 B; every other lane 0 B; the reserve is the cap less M1's figure and those 400 B, at least
  3,000 B (spec A25). A lane that needs more reports it, and the orchestrator spends the reserve.
- Lazy chunks and budgets as the spec's Budgets table gives them; P11-T02 writes every budget file.
  A lane whose change makes another new chunk reports it.
- Every agent program run in a test is a fake program under a temporary home, configuration
  folder and credential store (1.1.0's `isolated_agent_env*` and the agent-tests gate); nothing
  signs in, opens a browser or reaches the owner's home, configuration, keychain or credential
  store. Only P11-S1 runs the installed agent, under its own rules.
- A sign-in code passes only from the page's field, in one IPC call, into the waiting run's input
  or a `login: true` sign-in tab's pty the core opened, and only while that run or tab sits at the
  agent's paste prompt, once per prompt; it is checked for its shape and bound to its run's state
  first (spec A1 to A3); it is never kept, put in an event, an error, the kept output, a fixture
  or the page's storage. A password or token never passes. Peroun never opens an address (A7).
- Windows-only tests are `#[cfg(windows)]`, built by `cargo xtask windows-check` on the Mac and
  run on the hosted Windows runner; the account and MCP sign-in tests run on the hosted macOS,
  Windows and Linux runners (as 1.1.0's A71).
- No lane edits a file the "Frozen after P11-T02" list names, nor a file another lane owns.
- Each feature task adds the changelog fragment its task file names.
- Commits: `test(<id>): …`, then `feat(<id>): …`; signed off (`-s`) with the `Co-Authored-By`
  trailer the orchestrator's instructions name; identity MrArnon `<max.polyakov.vrn@gmail.com>`
  only. Never `git stash`, never amend, never `--no-verify` (test authors in sparse trees
  excepted), always explicit pathspecs. Full SHAs in task front matter.
- Comments say why, briefly; no task ids in code, comments or test names.
- Hosted runners are slow: every timing assertion allows at least five times the measured time,
  and none is under 2 s, except the limits under test, which use injected clocks (the status poll,
  the reconnect spacing).
- The owner's window rule holds for every check: no app window, no visible browser, no `open -a`,
  no built app binary run; browser checks headless; anything needing a real desktop is a P2-T16
  row.
- Pre-Plan-11 tests that pin what Plan 11 deliberately changes (1.1.0's version list, the silence
  fallback, the "Copy" button, the plain fallback notice, "Reconnect" on every problem row, the
  "projects directory not found" line) are updated by the lane that changes it to the spec's new
  behaviour, each named in its report; a Plan 11 blind test's assertion is never weakened.

## Review Focus

1. The sign-in is native on any version: the route comes from the agent's help, the status from
   its fields, and a waiting run ends on the first signed-in answer (P11-T03
   `the_help_decides_the_route`, `versions_are_not_listed`, `status_reads_logged_in_on_any_version`,
   `a_waiting_run_ends_when_the_status_says_signed_in`).
2. Item 3 is fixed at the cause P11-S1 names, and a test shows that cause (P11-T03 or P11-T04, the
   test the ruling names).
3. A code goes only where the owner meant it: the waiting run's input or the core's own live
   sign-in tab, once, checked first, never logged or kept (P11-T03 `a_code_reaches_the_input_once`,
   `a_code_is_checked_first`, `a_code_is_never_logged_or_sent_as_an_event`,
   `tab_codes_only_reach_live_sign_in_tabs`, `a_tab_code_is_refused_before_its_prompt`,
   `a_tab_code_is_refused_at_an_unknown_question`, `a_login_false_tab_takes_no_code`,
   `a_code_before_the_prompt_is_refused`, `a_code_bound_to_another_state_is_refused`,
   `a_code_without_a_seen_address_is_refused`; P11-T04
   `the_code_is_never_stored`, `the_field_keeps_nothing`).
4. "Open again" never opens the code page, and Peroun opens no address at all (P11-T02
   `new_commands_are_registered`, without `account_sign_in_open`; P11-T03
   `open_again_starts_a_new_run`, `the_opener_is_never_called`; P11-T04
   `open_the_page_again_restarts`, `no_copy_on_the_waiting_line`).
5. The owner sees what the spec writes, word for word (P11-T04 `the_panel_reads_as_the_spec_says`,
   `the_guide_reads_as_the_spec_says`).
6. A new account connection runs nothing until "Sign in…" (P11-T03
   `a_fresh_account_connection_runs_nothing`; P11-T04 `saving_an_account_starts_no_sign_in`).
7. An MCP server's sign-in is the agent's own, and the problem list follows a sign-in made anywhere
   without opening pages or a flood of reconnects: automatic reconnects stay off until P11-S1 E8
   shows a reconnect opens no browser (P11-T05 `the_login_route_when_the_agent_has_it`,
   `no_mcp_login_opens_the_agent`; P11-T06 `a_finished_login_reconnects_everywhere`,
   `automatic_reconnects_are_off_by_default`, `the_rows_clear_after_a_sign_in_elsewhere`,
   `reconnects_are_capped_per_server_and_session`).
8. Hiding never deletes and always comes back in one step (P11-T07 `show_all_brings_the_group_back`,
   `settings_show_brings_it_back`); a hidden activity bar button never hides Settings or a problem
   (P11-T08 `settings_cannot_be_hidden`, `plugins_shows_while_it_has_a_problem`).
9. Every new limit is a named constant tested at N and N + 1 (P11-T02
   `release_1_1_1_limits_match_the_spec`, and each task's cap tests).
10. Nothing new loads at start and initial JS stays within the cap (P11-T02
    `the_new_parts_are_lazy`; P11-T09's fresh-load check and bundle table).
11. The release follows the owner's rule: nothing reaches remote `main`, the tap, the bucket or the
    README's download links; `release/1.1.0` is untouched; 1.1.1 is published as a pre-release
    (P11-T09's steps).

## Owner decisions

The owner approved the scope on 2026-12-30, items 1 to 12
([P11-T01](../tasks/P11-T01-release-1-1-1.md) lists them): sign-in "as native as possible", the
terminal only as a last resort with a guide that says where the code is found, how it is given and
what happens next; full account connections for other agents in a later release; "do not stop until
my review is needed and everything is ready". Every other call is the coordinator's under that
delegation, recorded in the spec's [Decisions](../specs/2027-01-12-release-1-1-1.md#decisions).
P11-S1's rulings amend the spec, this plan and the task files before the lanes start.

## Lanes

The lanes run in parallel worktrees after P11-T02. No two lanes edit the same file; tasks within a
lane run in the order listed, and `depends_on` records that order.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| 0 — probe and interfaces | P11-S1 → P11-T02 | `docs/spikes/s15-release-1-1-1-probe.md`, `fixtures/release-1-1-1/**`, `spike/p11/**` (ignored); then the files P11-T02 lists |
| A — the sign-in in the core | P11-T03 | `app/src-tauri/src/agents/{account,signin}.rs`; tests: new `app/src-tauri/tests/account_native.rs`, `app/src-tauri/tests/helpers/{fake_agent_login,account_harness}.rs`, 1.1.0's `app/src-tauri/tests/{account_sign_in,account_connections}.rs` where they pin what Plan 11 changes; deletes `app/src-tauri/tests/stubs_11_a.rs` |
| B — the sign-in in the page | P11-T04 | `app/ui/src/profiles/{AccountSignIn,SignInGuide,ProfileForm,ProfilesPanel}.tsx`, `app/ui/src/profiles/account.css`, new `app/ui/src/profiles/signInGuide.css`; tests: new `app/ui/tests/p11-sign-in/**`, 1.1.0's `app/ui/tests/{p10-account,p10-fx-ui}/**` where they pin what Plan 11 changes; deletes `app/ui/tests/interfaces-11/lane-b.test.ts` |
| C — MCP sign-in and a current problem list | P11-T05 → P11-T06 | `app/src-tauri/src/extensions/{core,mcp,commands}.rs` (the login's spec and answer only), `app/ui/src/extensions/mcp/{ProblemRows,McpList,McpPanel}.tsx`, `app/ui/src/extensions/mcp/mcp.css`, `app/ui/src/workspace/mcpRecheck.ts`; tests: new `app/src-tauri/tests/mcp_sign_in.rs` (a fake `Runner`, as `ext_login.rs` has), new `app/ui/tests/p11-mcp/**`, 1.1.0's `app/src-tauri/tests/ext_login.rs` and `app/ui/tests/{p10-mcp,extensions/mcp}/**` where they pin what Plan 11 changes; deletes `app/src-tauri/tests/stubs_11_c.rs` |
| D — Other folders and the first start | P11-T07 | `app/ui/src/workspace/otherFolders.tsx`, `app/ui/src/workspace/SettingsView.tsx`, `app/src-tauri/src/state.rs` (its `wait_for_dir` only); tests: new `app/ui/tests/p11-sessions/**`, new `app/src-tauri/tests/index_first_start.rs`, 1.1.0's `app/ui/tests/p10-sessions/**` where they pin what Plan 11 changes |
| E — the activity bar | P11-T08 | `app/ui/src/workspace/{ActivityBar.tsx,activityPrefs.ts}`, new `app/ui/src/workspace/activityMenu.tsx`; tests: new `app/ui/tests/p11-activity/**`, 1.1.0's activity bar and marker tests where they pin what Plan 11 changes; deletes `app/ui/tests/interfaces-11/lane-e.test.ts` |
| — (after the lanes) | P11-T09 | `app/src-tauri/tests/release_1_1_1_end_to_end.rs`, `app/ui/tests/p11-release/**`, `app/ui/src/demo/**`, `app/ui/tests/demo/**`, `docs/verification/plan-11.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`, `README.md` (not its download links), `docs/images/**`, `CHANGELOG.md`, `changelog.d/**`, version files, `docs/tasks/**` front matter |

Each feature task also adds its own `changelog.d/<name>.<kind>.md`; the names differ.

P11-T02 creates one stub test file per lane whose stubs it makes
(`app/ui/tests/interfaces-11/lane-{b,e}.test.ts`, `app/src-tauri/tests/stubs_11_{a,c}.rs`). Each
belongs to its lane: the lane's test author deletes it in the `test(<id>)` commit, before any stub
is filled. Lane D has no stub to fill.

**Order and branches.** P11-S1 runs on `lane/p11-design` (its rulings amend these documents there);
P11-T02 after P11-S1 on `lane/p11-int`, made from `lane/p11-design`. Then lanes A to E start at once
from P11-T02, each on `lane/p11-<letter>`. Each lane merges into `lane/p11-int` after its own final
`cargo xtask check --fast` on a rebase onto it; the controller runs the full `cargo xtask check`
after each merge wave. **Hosted runs:** after a lane's last `feat` commit the orchestrator pushes it
as `ci/p11-<lane>` (lanes may be batched into one push), watches the run by REST polls shared across
runs at most one every 2 minutes, records the hosted results in the task file, and deletes the
branch by its full ref once the run has ended; a task whose Steps name a hosted result is marked
done only after that run. P11-T09 starts after all lanes have merged and releases from
`lane/p11-int` pushed as `release/1.1.1`; local and remote `main` stay as they are until the owner
merges.

**Frozen after P11-T02:** `app/src-tauri/src/{lib,menu}.rs`, `app/src-tauri/src/agents/mod.rs`,
`app/src-tauri/src/agent/host.rs`, `app/src-tauri/src/extensions/mod.rs`,
`app/src-tauri/capabilities/**`, `app/ui/src/{api,agent-types,releaseLimits,keyboard,groupPrefs,
grouping}.ts`, `app/ui/src/profiles/accountApi.ts`, `app/ui/src/extensions/api.ts`,
`app/ui/src/explorer/ContextMenu.tsx`, `app/ui/src/workspace/{Workspace.tsx,store.ts,mcpWatch.ts,
terminalOpener.ts}`, `app/ui/src/{main,App,SessionSidebar,StatusBar}.tsx`, `app/ui/src/App.css`, `app/src-tauri/src/pty.rs`
(P11-T02 adds `open_command_tapped`),
`sidecar/src/**`, `fixtures/release-1-1-1/**`, `xtask/src/**`, `.github/workflows/**`,
`crates/**`, every `Cargo.toml`, `Cargo.lock`, every `package.json`, `package-lock.json`,
`deny.toml`, `typos.toml`, `THIRD_PARTY_NOTICES.md` and every lazy-chunk budget file. A lane that
needs a change there reports it, and the orchestrator makes it on `lane/p11-int` and rebases the
lanes. P11-T09 runs after the lanes and is bound by this list only where its task file says.

Cross-lane facts that hold without shared files:

- Every new IPC command exists from P11-T02, registered in `lib.rs`, and answers "Not available
  yet" until lane A replaces its stub (`account_sign_in_code`, `account_sign_in_tab_code`); the
  new answer fields (`TerminalOpened.login`, `LoginOpened.via`, the `codeRefused` phase) exist with
  their stub values (`true`, `"login"`, never sent). The UI lanes test against mocks of
  `profiles/accountApi.ts` and `extensions/api.ts`.
- `AccountSignIn.tsx` (lane B) loads `SignInGuide` lazily; the guide opens the sign-in tab through
  1.1.0's `TerminalOpener`, focuses it through the `focus(ptyId)` P11-T02 adds (spec A19), reads
  the tab through `accountSignInTabState`, and starts a waiting session through the `onSignedIn`
  the card already passes.
- Lane A opens every sign-in tab through `PtyHub::open_command_tapped` (P11-T02, A1), which hands
  the tab's output to lane A's bounded tail as well as to the page.
- Where a rule waits on a P11-S1 measure (the code's binding, the no-browser sign, automatic MCP
  reconnects), P11-T02 freezes the spec's safe default (fail closed, or the owner's own action),
  and the probe's ruling replaces it only as the spec's A33, A35, A39 and A41 say.
- `ActivityBar.tsx` (lane E) reads `mcpWatch.problems()` (frozen, unchanged) for the "shows while
  it has a problem" rule, and opens the checklist through the frozen `ContextMenu` with
  `kind: "checkbox"` (P11-T02 makes it real).
- `mcpRecheck.ts` (lane C) keeps 1.1.0's asks and adds the reconnects of Section 6; the window's
  focus listener it already has is the trigger.
- `otherFolders.tsx` (lane D) exports what `SettingsView.tsx` (lane D too) reads; no other lane
  imports either.
- `fixtures/release-1-1-1/**` (P11-S1: the agent's help texts of the versions probed, the login's
  lines in pipes and in a pty, a refused code's lines, the status answers, `mcp` help and refusals,
  every address replaced by `https://example.invalid/…`) is read-only for every lane; a fixture a
  lane needs and lacks is reported, and the orchestrator adds it.

## Shared files

- `app/ui/src/explorer/ContextMenu.tsx` (frozen) is called by lane E, never edited by it.
- Release files: `CHANGELOG.md`, `changelog.d/**` (each task adds only its own fragment), version
  files, `README.md`, `docs/images/**`, `CONTEXT.md`, `docs/architecture.md`,
  `docs/tasks/README.md` (the progress table `cargo xtask tasks` writes),
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `app/ui/src/demo/**` and
  `app/ui/tests/demo/**` (new scene ids only, prefixed `p11-`): P11-T09 only.

## Estimate

From Plan 10's run (26 tasks in about 32 hours of wall time, lanes in parallel): P11-S1 about 3
hours; P11-T02 about 2 hours (the design review added the pty tap, the focus call and the tab
state); the five lanes in parallel about 5 to 7 hours (lane A the longest: blind tests,
implementation, review, hosted runs; about two more if P11-S1 rules a pty for the hidden run);
merges, the full gates and P11-T09's checks, final review and fixes about 4 hours; the dry run and
the release about 2 hours, mostly hosted runner time. About 16 to 18 hours of wall time in all, if
the hosted macOS runner is acquired;
each missed acquisition adds about an hour (Plan 9's and Plan 10's lesson).

---

### P11-S1: Release 1.1.1 probe (lane 0, first)

Measurements first, on `lane/p11-design`: the first chunk and the chunks the Budgets table names,
then a scratch build with each first-chunk part prototyped (M1, M2). Then, with temporary homes,
configuration folders and `CLAUDE_CODE_TMPDIR`, the keychain and the security server denied by the
sandbox P10-S1 used, the launch services denied, `BROWSER` a recorder and outbound connections
denied but `localhost` (in the container `--network none`; spec A5, A11): the login's two addresses
and when each goes where (E1); the paste prompt
in pipes and in a pty (E2); the stuck sign-in's cause among the spec's H1 to H4 by a fake hand-back
and a fake code, never a real sign-in (E3); the status's fields (E4); the help's words across
three versions (E5); an account connection's status in an empty folder (E6); `mcp login` with a
configured, a plugin's and a stdio server (E7); whether a reconnect picks up a sign-in stored by
another process, and whether such a reconnect opens a browser (E8); clipboard reads in both
headless engines and the P2-T16 rows (E9). E3's ruling names item 3's fix for both routes, the
hidden run and the sign-in tab; the spec's A18 says what each other result changes. Done: the
spike record, the fixtures with their README, the rulings applied.

### P11-T02: Interfaces and room (lane 0, after P11-S1)

Commands, types, constants, stubs, the checkbox kind, the stub modules, the budget files; the pty
tap, `OpenTerminal.focus`, `ext_mcp_login`'s `agent` argument; `account_sign_in_open` removed.
**Tests:** `release_1_1_1_limits_match_the_spec` (Rust and the UI's tests),
`new_commands_are_registered`,
`new_wrappers_invoke_their_commands`, `checkbox_items_are_menuitemcheckbox`,
`radio_items_stay_radio`, `the_tap_sees_what_the_page_sees`, `focus_activates_an_open_tab`,
`the_new_parts_are_lazy`, and the per-lane stub tests.

### P11-T03: The sign-in in the core (lane A)

**Tests:** `the_help_decides_the_route`, `versions_are_not_listed`,
`no_login_in_help_goes_to_the_terminal`, `choices_follow_the_login_help`,
`the_help_is_cached_per_program`, `status_reads_logged_in_on_any_version`,
`status_kind_from_its_fields`, `unreadable_status_is_unknown`,
`a_waiting_run_ends_when_the_status_says_signed_in`, `exit_zero_and_signed_in_is_done`,
`silence_never_falls_back`, `the_paste_prompt_waits`, `an_unknown_question_falls_back`,
`a_code_reaches_the_input_once`, `a_code_is_checked_first`,
`a_code_is_never_logged_or_sent_as_an_event`, `a_refused_code_reads_code_refused`,
`tab_codes_only_reach_live_sign_in_tabs`, `open_again_starts_a_new_run`,
`a_fresh_account_connection_runs_nothing`, `a_terminal_without_a_login_runs_the_agent`,
`a_tab_code_is_refused_before_its_prompt`, `a_tab_code_is_refused_at_an_unknown_question`,
`a_login_false_tab_takes_no_code`, `a_code_before_the_prompt_is_refused`,
`a_second_code_before_the_next_prompt_is_refused`, `a_code_bound_to_another_state_is_refused`,
`the_opener_is_never_called`, `cancel_ends_the_run_while_a_status_hangs`,
`open_again_gets_a_new_id_with_a_status_in_flight`, `signed_in_lets_the_run_finish_first`,
`a_help_without_options_offers_the_plain_login`, `a_help_time_out_is_asked_again`,
`the_help_limit_holds_at_n_and_n_plus_one`, `the_help_runs_as_the_owner`,
`the_status_runs_during_a_sign_in`, `a_sign_in_starts_only_when_signed_out`,
`the_tab_state_names_the_printed_address`, `the_tab_state_reads_a_refused_code`,
`the_tab_state_reads_the_end_and_forgets`, `an_unknown_pty_is_an_error`,
`a_resize_does_not_rearm_the_prompt`, `the_tail_drops_the_code_line`,
`a_code_without_a_seen_address_is_refused`, `a_code_for_another_page_is_named`,
`the_progress_after_a_code_is_no_question`, `the_status_during_a_sign_in_always_runs`,
`cancel_stops_a_status_in_flight`, `a_cancelled_run_still_ending_is_named`,
`no_browser_rides_on_the_url_event`, `the_terminal_route_says_the_agent_did_not_answer`, and the
tests P11-S1's E3 ruling names for item 3's cause on both routes.

### P11-T04: The sign-in in the page (lane B)

**Tests:** `the_panel_reads_as_the_spec_says`, `the_code_part_is_folded_first`,
`paste_reads_the_clipboard_and_sends`, `a_refused_clipboard_focuses_the_field`,
`enter_sends_the_typed_code`, `checking_disables_the_field`,
`signed_in_closes_and_starts_the_waiting_session`, `a_refused_code_offers_start_again`,
`not_a_code_sends_nothing`, `open_the_page_again_restarts`, `no_copy_on_the_waiting_line`,
`the_printed_address_is_named_as_the_code_page`, `a_fallback_shows_the_guide_not_the_notice`,
`the_guide_reads_as_the_spec_says`, `the_guide_types_into_its_tab`,
`the_guide_asks_the_status_and_closes`, `an_ended_tab_offers_start_again`,
`an_agent_without_login_gets_the_slash_login_line`, `kinds_name_the_default_agent`,
`saving_an_account_starts_no_sign_in`, `the_code_is_never_stored`, `the_guide_is_lazy`,
`one_choice_starts_at_once`, `the_row_reads_signing_in`,
`the_guide_comes_back_after_the_row_unmounts`, `the_guide_says_a_refused_code`,
`the_guide_names_the_printed_address`, `a_login_false_guide_has_no_field`,
`the_field_keeps_nothing`,
`a_slow_agent_offers_try_again`, `step_four_waits_for_an_address`,
`show_the_terminal_focuses_the_tab`, `a_second_window_follows_the_running_sign_in`,
`a_foreign_code_offers_a_terminal`, `no_browser_opens_step_four`, `the_guide_asks_with_during`,
`the_field_waits_for_the_outcome`, `paste_fills_only_without_a_binding`.

### P11-T05: An MCP server's sign-in in the core (lane C, first)

**Tests:** `the_login_route_when_the_agent_has_it`, `plugin_names_follow_the_ruling`,
`stdio_servers_follow_the_ruling`, `no_mcp_login_opens_the_agent`,
`the_agent_route_has_the_slash_mcp_hint`, `the_tab_runs_in_the_session_folder`,
`names_are_still_checked`, `the_help_is_asked_once`, `the_agent_route_on_request`.

### P11-T06: Sign in from the problem list, and a current list (lane C)

**Tests:** `needs_sign_in_rows_offer_sign_in`, `failed_rows_keep_reconnect`,
`sign_in_opens_the_login_tab_in_the_first_session_folder`, `a_finished_login_reconnects_everywhere`,
`a_failed_login_offers_the_agent`, `the_agent_route_shows_its_hint`,
`focus_reconnects_needs_sign_in_problems`, `check_now_reconnects_them`,
`reconnects_are_capped_per_server_and_session`, `failed_problems_are_not_reconnected_on_their_own`,
`not_checked_yet_hides_under_problems`, `the_rows_clear_after_a_sign_in_elsewhere`,
`automatic_reconnects_are_off_by_default`, `the_list_says_press_check_now`, and with the switch on
`the_tick_reconnects_at_most_every_two_minutes`, `the_periodic_ask_reconnects_nothing_sooner`,
`the_tick_stops_after_five_tries`, `only_the_focused_window_ticks`, `one_spacing_across_causes`;
`sign_in_through_the_agent_forces_its_route`.

### P11-T07: Other folders back in one step, and a calm first start (lane D)

**Tests:** `hide_all_keeps_the_group_s_ids`, `show_all_brings_the_group_back`,
`show_all_counts_the_group_s_hidden`, `kept_ids_are_capped`, `settings_lists_other_folders`,
`settings_show_brings_it_back`, `other_windows_follow`,
`the_hint_shows_only_when_nothing_is_hidden`,
`a_refused_write_keeps_the_list`, `a_missing_projects_folder_is_no_error`,
`indexing_starts_when_the_folder_appears`, `other_index_errors_still_show`.

### P11-T08: Hiding activity bar buttons (lane E)

**Tests:** `right_click_opens_the_checklist`, `the_menu_key_opens_it`, `unticking_hides_a_button`,
`ticking_shows_it_again`, `settings_cannot_be_hidden`, `plugins_shows_while_it_has_a_problem`,
`the_choice_is_stored`, `other_windows_follow`, `unknown_and_unreadable_storage_show_all`,
`a_refused_write_says_so`, `a_hidden_view_stays_open`, `the_menu_is_lazy`,
`the_plugins_item_notes_its_problem`.

### P11-T09: Verification and 1.1.1 (after the lanes)

- [ ] Gates on `lane/p11-int`; the cross-lane tests; bundle and binary tables against 1.1.0.
- [ ] Demo scenes `p11-*`; headless checks in both themes at three sizes with the served policy; no
  new chunk at start; no request outside the app; findings fixed in one wave.
- [ ] README feature lines; stale screenshots taken again headless; links left on 1.0.0.
- [ ] `docs/verification/plan-11.md` with the owner's steps after the merge; P2-T16 rows.
- [ ] Final review, one wave of fixes, re-review.
- [ ] Changelog `[1.1.1]`; version 1.1.1; the dry run, `release/1.1.1`, the tag, the release
  workflow watched by REST polls at most every 2 minutes, published as a pre-release; remote
  `main`, the tap, the bucket, the README's links and `release/1.1.0` left as they are. Report to
  the owner.

## Amendments from P11-S1

The spec's Amendments from P11-S1 (P1 to P15; record `docs/spikes/s15-release-1-1-1-probe.md`)
hold over this plan where they differ:

- **Room (P14):** M1 measures 169,600 B at `5eec7046`; the reserve is 3,610 B. Lane E's 300 B
  holds only with P11-T08's two named trims (284 B measured).
- **Item 3 (P5):** the cause is two logins waiting at once; the fix is one sign-in per connection
  in the core and the status ending a waiting run or tab (P11-T03), and the guide closing on it
  (P11-T04). No change to `pty.rs` or `crates/**`.
- **Fail-closed defaults replaced (P6, P12):** no binding of the code (A33, A41 replaced: the
  shape check with one `#`, Paste fills and Enter sends); automatic reconnects on (A39 replaced).
  **Kept (P8):** no no-browser words, so A35's default stands.
- **MCP (P11):** a plugin's server signs in through the agent (`/mcp`); `mcp login` for
  configured servers.
- **Limits (P2):** `ACCOUNT_HELP_MS` 21,000 ms.
- Review Focus 7 reads: automatic reconnects are on, since P11-S1 E8 saw no opener on a reconnect;
  `automatic_reconnects_are_off_by_default` runs with the switch set off.

## Deferred

[P11-T10](../tasks/P11-T10-account-connections-for-other-agents.md) (planned, Plan 13, 1.3.0):
account connections for other agents. 1.1.0's [P10-T20](../tasks/P10-T20-after-1-1.md) keeps its
list.
