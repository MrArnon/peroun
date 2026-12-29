# Release 1.1 Implementation Plan (Plan 10)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** fix the four bugs the owner found in 1.0.0 at their causes, build source control in the
Changes view and terminal drops, take in file operations (Plan 5b) and sign-in and sign-out (Plan
6b), six small fixes, working file links in replies, a release badge that follows the tag,
readable session groups and a clean-up of leftovers, and release it all as **1.1.0** after one test
round, under the owner's release rule.

**Architecture:** the core gains `editor/scm.rs` over new `peroun-git` modules (`stage`, `step`,
`commit`, `branch`) that run git by argument list in process groups, `editor/files.rs` over a new
`peroun-edit::files` (names, no-replace renames, the system's Trash), Save As in `editor/save.rs`,
one native consent module for discards, deletes and sign-in terminals, `agents/signin.rs`, and a
quoting word in `pty_list`; the sidecar gains three short-lived account requests and declares
terminal sign-in. The UI adds lazy chunks for source control, file actions and the plugin watcher,
parks terminal objects across moves, and changes the Changes view, the tree, the editor, the plan
card, the tool rows, the tasks bar, the message box and Settings in place.

**Tech stack:** as before, plus the `trash` crate (MIT) in `peroun-edit`; `process-wrap`, `libc`
and `windows-sys` from the lock join `peroun-git` and `peroun-edit`. No new UI or sidecar
dependency.

**Base:** `lane/p10-design` (this design, on `main` at `9310764b`, 1.0.0 released and merged).
P10-S1 commits on it; `lane/p10-int` is made from it after P10-S1; every lane and P10-T19 start from
`lane/p10-int`. Local `main` stays at `9310764b`.

**Spec:** `docs/specs/2027-01-05-release-1-1.md` (decided under the owner's delegation, with its
[Research](../specs/2027-01-05-release-1-1.md#research) giving each bug's cause,
[Decisions](../specs/2027-01-05-release-1-1.md#decisions),
[Limits](../specs/2027-01-05-release-1-1.md#limits),
[Budgets](../specs/2027-01-05-release-1-1.md#budgets) and the
[Plan 5b and Plan 6b tasks taken
over](../specs/2027-01-05-release-1-1.md#plan-5b-and-plan-6b-tasks-taken-over)).

**The release rule (the owner's, binding).** P10-T19 tags v1.1.0 on a remote branch
`release/1.1.0` and runs the release workflow there, which publishes a tag off `main` as a
pre-release. The remote `main`, the tap, the bucket and the README's download links stay on 1.0.0
until the owner merges; P10-T19 does not push `main` or update them. The owner is asked to look only
once everything is checked and on `release/1.1.0`.

## Global Constraints

The Global Constraints of Plans 1 to 9 hold unchanged, plus:

- **Initial JS: one cap, 173,610 B** by the gate's measure (Plan 9's, kept; 1.0.0 measures
  172,851 B). P10-T02 moves the Markdown syntax after the first paint and spends at most 800 B on its
  wires (P10-S1, P1) and records its own measure; lanes E 150 B, H 100 B,
  I 200 B, J 100 B, K 120 B and L 100 B on top of it; every other lane 0 B. New IPC wrappers and
  constants live beside the lazy code that uses them (spec, Budgets, "Room first"); P10-S1 M1
  prototypes every first-chunk part and P10-T02 makes the room M1 names, with 1.5 KB of reserve.
  A lane that needs more reports it, and the orchestrator spends the reserve or moves the next
  candidate on the integration branch.
- Lazy chunks and budgets as the spec's Budgets table gives them; P10-T02 writes every budget file.
  A lane whose change makes another new chunk reports it.
- Git runs only through `peroun-git`'s runners, by argument list, never a shell, in a known folder's
  repository; hooks run as git runs them (no `--no-verify`, no `core.hooksPath` override for commit,
  push, pull or switch); no force of any kind; `GIT_TERMINAL_PROMPT=0` and no askpass of Peroun's;
  writing steps in their own process group or job object.
- Discards and deletes: the core's native question first, "Cancel" first, then the current file (or
  a copy, for a hunk) to the Trash, then the change; no Trash, no discard or delete.
- Peroun never stores, reads, logs or asks for a password, token or passphrase; git's output shown
  on failure is masked with Plan 8's masking.
- Tests never touch the owner's home, config, keychain, Trash, git configuration or credentials:
  git under a temporary `HOME`, `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL` with
  `GIT_CONFIG_NOSYSTEM=1`; local bare remotes; the credential test against a fake server on
  `127.0.0.1`; `SystemTrash` tests only where `PEROUN_SYSTEM_TRASH_TESTS=1` (the hosted runners and
  the Linux gate's container; P10-T02 sets it there).
- Only P10-S1 runs the installed agents, with temporary homes and config folders, a made-up key and
  the fake model service on `127.0.0.1` (Plan 8's P8-S1 rules); no paid model is reached.
- Windows-only tests are `#[cfg(windows)]`, built by `cargo xtask windows-check` on the Mac and run
  on the hosted Windows runner; their results go in the verification record.
- No lane edits a file the "Frozen after P10-T02" list names, nor a file another lane owns.
- Each feature task adds the changelog fragment its task file names.
- Commits: `test(<id>): …`, then `feat(<id>): …`; signed off (`-s`) with the `Co-Authored-By`
  trailer the orchestrator's instructions name; identity MrArnon `<max.polyakov.vrn@gmail.com>`
  only. Never `git stash`, never amend, never `--no-verify` (test authors in sparse trees excepted),
  always explicit pathspecs. Full SHAs in task front matter.
- Comments say why, briefly; no task ids in code, comments or test names.
- Hosted runners are slow: every timing assertion allows at least five times the measured time, and
  none is under 2 s, except the limits under test, which use injected clocks (the park, the
  rechecks, the step note, the status line).
- The owner's window rule holds for every check: no app window, no visible browser, no `open -a`,
  no built app binary run; browser checks headless; anything needing a real desktop is a P2-T16
  row.

## Review Focus

1. Each bug is fixed at its cause and a test shows the cause: the plan card's send and Enter
   (P10-T14
   `typed_feedback_sends_and_keeps_planning`, `enter_sends_shift_enter_breaks`); the plugin
   watcher's asks and the panel's problem rows (P10-T16 `a_reconnect_asks_every_problem_session`,
   `problems_list_servers_without_a_configured_row`, `the_marker_clears_when_all_reconnect`); the
   terminal kept across a move (P10-T10 `a_moved_terminal_keeps_its_object_and_screen`); the diff's
   line boxes (P10-T05 `lines_span_the_longest_line`, and the headless round's widths).
2. Git never runs through a shell, never forces, never skips a hook, never prompts: P10-T03
   `steps_run_by_argument_list`, P10-T04 `push_never_forces`,
   `hooks_run_and_their_failure_is_named`,
   `a_needed_prompt_fails_with_the_sign_in_line`, `no_step_overrides_hooks_path`.
3. A hunk step applies exactly the hunk the owner saw: P10-T03 `a_changed_file_refuses_the_hunk`,
   `hunks_keep_the_no_newline_marker`, `the_page_never_sends_patch_text`.
4. Nothing is lost: a discard or a delete asks first and sends the current file (or a copy) to the
   Trash before anything changes, and refuses without a Trash: P10-T03
   `discard_asks_then_trashes_then_restores`, `hunk_discard_trashes_a_copy_first`,
   `no_trash_refuses_the_discard`; P10-T08 `delete_asks_and_cancel_keeps_the_file`,
   `no_trash_refuses_the_delete`, `links_are_trashed_as_links`.
5. File operations stay inside the known folder and never replace: P10-T08
   `paths_must_stay_inside`, `git_components_are_refused`, `config_paths_are_refused`,
   `rename_never_replaces_a_file`, `rename_never_replaces_a_folder`,
   `known_and_session_folders_are_never_moved_or_deleted`, `nested_repositories_are_never_deleted`.
6. Tabs follow a rename or a move, unsaved text included: P10-T02
   `retarget_moves_tabs_by_file_and_folder`; P10-T09 `rename_retargets_open_tabs`; P10-T19
   `a_move_retargets_an_open_editor_end_to_end`.
7. A sign-in terminal runs only the consented program with the method the core recorded, after a
   native question, and refuses trust and loader variables: P10-T12
   `terminal_sign_in_uses_the_recorded_method`, `trust_variables_refuse_the_method`,
   `the_question_shows_the_command_word_for_word`, `cancel_starts_nothing`; Windows
   `cmd_shims_follow_the_character_rule`.
8. A drop on a terminal only types text: P10-T11 `drops_insert_quoted_paths`,
   `quoting_per_shell`, `cmd_refuses_double_quotes`, `a_terminal_drop_opens_nothing`.
9. Every new limit is a named constant tested at N and N + 1 (P10-T02
   `release_limits_match_the_spec`, and each task's cap tests).
10. Nothing new loads at start and initial JS ends within the cap (P10-T02
    `new_slots_are_lazy`; P10-T19's fresh-load check and bundle table).
11. A reply's file link opens only a file inside a known folder, and never navigates: P10-T17
    `outside_paths_stay_text`, `other_schemes_stay_inert`, `escaped_separators_refuse_the_target`.
12. No test writes into the owner's agent history, and the session list deletes nothing: P10-T18
    `agent_tests_are_isolated`, `agent_env_refuses_the_real_home`, `nothing_is_deleted`.
13. Housekeeping never deletes `main`, a tag, a `release/*` branch or unmerged work (P10-T21's
    keep list; the ruleset "Protect main and release branches" backs it on the remote).
14. The release follows the owner's rule: nothing reaches remote `main`, the tap, the bucket or the
    README's download links, and the release is published as a pre-release (P10-T19's steps).
15. Nothing of a sign-in passes through Peroun and no test signs in: the hidden login's output is
    capped, dropped and never logged, an unrecognised prompt falls back to a tab, "Use my settings"
    never signs in when it routes elsewhere, an account connection's folder starts empty
    (P10-T24 `output_is_capped_and_never_logged`, `an_unknown_prompt_falls_back_to_a_tab`,
    `use_my_settings_routed_elsewhere_refuses_sign_in`, `an_account_folder_is_private_and_empty`;
    P10-T25 `nothing_secret_is_kept`).
16. Plan limits come only from what the agent already sends, and unknown stays unknown: P10-T27
    `nothing_is_requested`, `malformed_events_give_nothing`, the end-to-end test's request count;
    P10-T28 `unknown_fields_say_not_reported_yet`, `usage_based_says_no_plan_limit`.

## Owner decisions

The owner approved the scope on 2026-12-29: the four bugs, the two features, file operations and
Save As from Plan 5b, sign-in and sign-out from Plan 6b, the six small fixes; "implement it until
the end; ask me to take a look only when everything is checked and merged to the release branch".
Every other call is the coordinator's under that delegation, recorded in the spec's
[Decisions](../specs/2027-01-05-release-1-1.md#decisions); its
[Not in this plan](../specs/2027-01-05-release-1-1.md#not-in-this-plan) and
[What is left](../specs/2027-01-05-release-1-1.md#what-is-left) go to `P10-T20`. P10-S1's rulings
amend the spec, this plan and the task files before the lanes start.

## Lanes

The lanes run in parallel worktrees after P10-T02. No two lanes edit the same file; tasks within a
lane run in the order listed, and `depends_on` records that order.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| 0 — probe and interfaces | P10-S1 → P10-T02; P10-S2 (beside P10-T02) → P10-T26 (on `lane/p10-int` right after P10-T02) | `docs/spikes/{s13-release-1-1-probe,s14-plan-limits-probe}.md`, `fixtures/release-1-1/**`, `spike/p10/**` (ignored); then the files P10-T02 lists, then exactly the files P10-T26 lists |
| A — git in the core | P10-T03 → P10-T04 | `crates/peroun-git/src/{stage,step,commit,branch,status,changes,hunks}.rs`, `app/src-tauri/src/editor/scm.rs`; tests: new `crates/peroun-git/tests/{stage,hunk_steps,step,commit,branch,sync}.rs`, `app/src-tauri/tests/{scm_steps,scm_commit}.rs`; deletes `app/src-tauri/tests/stubs_10_a.rs` |
| B — the Changes view | P10-T05 → P10-T06 → P10-T07 | `app/ui/src/changes/**` (with the new `changes/scm/**`), `app/ui/src/ui/diff.css`; tests: new `app/ui/tests/{p10-diff,p10-stage,p10-scm}/**`; deletes `app/ui/tests/interfaces-10/lane-b.test.ts` |
| C — file operations in the core | P10-T08 | `crates/peroun-edit/src/files.rs`, `app/src-tauri/src/editor/{files,save}.rs`; tests: new `crates/peroun-edit/tests/files.rs`, `app/src-tauri/tests/{editor_files,editor_save_as}.rs`; deletes `app/src-tauri/tests/stubs_10_c.rs` |
| D — the tree and Save As | P10-T09 | `app/ui/src/explorer/**` (with the new `explorer/actions/**`), `app/ui/src/workspace/treeDrag/**`, `app/ui/src/editor/{EditorView.tsx,editor.css}`, new `app/ui/src/editor/files/**`; tests: new `app/ui/tests/{p10-file-actions,p10-save-as}/**`; deletes `app/ui/tests/interfaces-10/lane-d.test.ts` |
| E — terminals | P10-T10 → P10-T11 | `app/ui/src/{TerminalTab.tsx,terminalAttach.ts}`, new `app/ui/src/terminalDrop.ts`, `app/ui/src/workspace/drop/**`, `app/src-tauri/src/{pty,shell}.rs`; tests: new `app/ui/tests/{p10-terminal,p10-terminal-drop}/**`, `app/src-tauri/tests/pty_quoting.rs`; deletes `app/ui/tests/interfaces-10/lane-e.test.ts` |
| F — sign-in in the sidecar and the core | P10-T12 | `sidecar/src/acp/**`, `app/src-tauri/src/agents/signin.rs`; tests: new `sidecar/tests/{acp-account,acp-terminal-auth}.test.ts`, `app/src-tauri/tests/agents_signin.rs`; deletes `app/src-tauri/tests/stubs_10_f.rs` and `sidecar/tests/stubs-10.test.ts` |
| G — sign-in in the UI | P10-T13 | `app/ui/src/agents/{AgentSettings,SignInCard,SignInSlot}.tsx`, `app/ui/src/agents/{authSeen.ts,agent-settings.css,chat.css}`; tests: new `app/ui/tests/p10-sign-in/**`; deletes `app/ui/tests/interfaces-10/lane-g.test.ts` |
| H — plan feedback, tool details, task chips | P10-T14 | `app/ui/src/chat/{PlanCard,ToolCard,ToolGroup,MessageList}.tsx`, new `app/ui/src/chat/toolFold.ts`, `app/ui/src/chat/{tool-card,chat-extras}.css`, `app/ui/src/chat/tasks/**`, `app/ui/src/workspace/SettingsView.tsx`; tests: new `app/ui/tests/{p10-plan-card,p10-tools,p10-chips}/**` |
| I — the message box and the model list | P10-T15 | `app/ui/src/chat/{Composer.tsx,slashMatch.ts,composer-extras.css}`, `app/ui/src/agents/AgentOptions.tsx`, `sidecar/src/claude/backend.ts`; tests: new `app/ui/tests/p10-composer/**`, `sidecar/tests/models-sooner.test.ts` |
| J — the plugins marker | P10-T16 | `app/ui/src/workspace/{mcpWatch,mcpProblems}.ts`, new `app/ui/src/workspace/mcpRecheck.ts`, `app/ui/src/workspace/ActivityBar.tsx`, `app/ui/src/extensions/ExtensionsView.tsx`, `app/ui/src/extensions/mcp/**`; tests: new `app/ui/tests/p10-mcp/**` |
| K — file links in replies | P10-T17 | `app/ui/src/MarkdownText.tsx`, `app/ui/src/chat/{links.ts,FileLink.tsx}`, `app/src-tauri/src/{links,commands}.rs`, `app/src-tauri/src/ipc.rs` (its `resolve_path` only); tests: new `app/ui/tests/p10-links/**`, `app/src-tauri/tests/chat_links.rs` |
| L — sessions from other folders | P10-T18 | `app/ui/src/{grouping,groupPrefs}.ts`, `app/ui/src/SessionSidebar.tsx`, `app/ui/src/workspace/session-menu/**`, new `app/ui/src/workspace/otherFolders.tsx`, new `sidecar/tests/helpers/isolated-env.ts`, new `app/src-tauri/src/session_folders.rs`, new `crates/peroun-test-tools/src/agent_env.rs`, `app/src-tauri/tests/e2e_agent.rs`, new `xtask/src/agent_tests.rs`; tests: new `app/ui/tests/p10-sessions/**`, `app/src-tauri/tests/session_folders.rs`, `crates/peroun-test-tools/tests/agent_env.rs`, `xtask/tests/agent_tests.rs` |
| M — agents in terminals notify | P10-T22 → P10-T23 | `crates/peroun-notify/src/**` (new crate: the helper and the line format), new `app/src-tauri/src/notify_channel.rs`, new `app/src-tauri/src/config/notify_hooks.rs`, new `app/ui/src/workspace/terminalNotify.ts`, new `app/ui/src/workspace/TerminalNotifySettings.tsx`; tests: new `crates/peroun-notify/tests/**`, `app/src-tauri/tests/{notify_channel,notify_hooks}.rs`, `app/ui/tests/p10-terminal-notify/**` |
| N — the default agent's sign-in | P10-T24 → P10-T25 | `app/src-tauri/src/agents/account.rs`, `app/src-tauri/src/profiles.rs`, `sidecar/src/claude/accountSignal.ts`, `app/ui/src/profiles/**` (with the new `AccountSignIn.tsx`, `accountApi.ts`, `account.css`), `app/ui/src/workspace/NewSessionDialog.tsx`; tests: new `app/src-tauri/tests/{account_sign_in,account_connections}.rs` and `helpers/fake_agent_login.rs`, `sidecar/tests/account-signal.test.ts`, `app/ui/tests/p10-account/**`; deletes `app/src-tauri/tests/stubs_10_n.rs` and `app/ui/tests/interfaces-10/lane-n.test.ts` |
| O — plan limits | P10-T27 → P10-T28 | `sidecar/src/claude/planLimits.ts`, `app/ui/src/chat/planLimits/PlanLimits.tsx`, new `app/ui/src/chat/planLimits/{lastKnown.ts,planLimits.css}`; tests: new `sidecar/tests/plan-limits.test.ts`, `app/src-tauri/tests/plan_limits_end_to_end.rs`, `app/ui/tests/p10-plan-limits/**`, the fake model service's header sets in `app/src-tauri/tests/e2e/fake-model-service.mjs`; deletes `sidecar/tests/stubs-10-o.test.ts` and `app/ui/tests/interfaces-10/lane-o.test.ts` |
| — (controller, early; remote part in P10-T19) | P10-T21 | none in the repository but `docs/publishing.md` (the CI branch step); the record's housekeeping section in `docs/verification/plan-10.md` is written by P10-T19 from its notes |
| — (after the lanes) | P10-T19 | `app/src-tauri/tests/release_1_1_end_to_end.rs`, `app/ui/tests/p10-release/**`, `app/ui/src/demo/**`, `app/ui/tests/demo/**`, `docs/verification/plan-10.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`, `README.md` (not its download links), `docs/images/**`, `CHANGELOG.md`, `changelog.d/**`, version files, `docs/tasks/**` front matter |

Each feature task also adds its own `changelog.d/<name>.<kind>.md`; the names differ.

P10-T02 creates one stub test file per lane whose stubs it makes
(`app/ui/tests/interfaces-10/lane-{b,d,e,g}.test.ts`, `app/src-tauri/tests/stubs_10_{a,c,f}.rs`,
`sidecar/tests/stubs-10.test.ts`). Each belongs to its lane: the lane's first test author deletes it
in the `test(<id>)` commit, before any stub is filled. Lanes H, I, J and K have no stub to fill.

Order: P10-S1 runs on `lane/p10-design` (its rulings amend these documents there); P10-T02 after
P10-S1 on an integration branch `lane/p10-int` made from `lane/p10-design`. P10-T21's local part
runs right after P10-S1, before the lanes build. Then lanes A to O start at once from P10-T02. Each
lane merges into `lane/p10-int` after its own final `cargo xtask check` on a rebase onto it.
**Hosted runs:** after a lane's last `feat` commit the orchestrator pushes it as
`ci/p10-<lane>` (lanes may be batched into one push), watches the run by REST polls shared across
runs at most one every 2 minutes, records the Windows-only and real-Trash results in the task file,
and deletes the branch by its full ref once the run has ended; a task whose Steps name a hosted
result is marked done only after that run. P10-T19 starts after all
lanes have merged and releases from `lane/p10-int` pushed as `release/1.1.0`; local and remote
`main` stay as they are until the owner merges.

Frozen after P10-T02: `app/src-tauri/src/{lib,state,menu}.rs`, `app/ui/src/editor/types.ts`,
`app/ui/src/viewer/ViewerView.tsx`, `app/ui/src/explorer/ContextMenu.tsx` (its props, with `hint?`
and `disabled?` added by P10-T02), `app/src-tauri/src/editor/mod.rs`,
`app/src-tauri/src/editor/consent.rs`, `app/src-tauri/src/agents/mod.rs`,
`app/src-tauri/src/agent/host.rs`, `app/src-tauri/capabilities/**`,
`crates/peroun-git/src/lib.rs`, `crates/peroun-edit/src/lib.rs`,
`app/ui/src/{api,agent-types,releaseLimits,keyboard,terminalTargets}.ts`,
`app/ui/src/editor/{editorApi,dirty}.ts`, `app/ui/src/agents/agentsApi.ts`, `app/ui/src/{main,App}.tsx`,
`app/ui/src/App.css`, `app/ui/src/workspace/{Workspace.tsx,store.ts,Pane.tsx,repoSignal.ts,
terminalOpener.ts}`, `app/ui/src/chat/ChatView.tsx`,
`sidecar/src/{protocol,server,backend}.ts`, `fixtures/release-1-1/**`,
`xtask/src/{check,docker,main}.rs`, `.github/workflows/ci.yml`,
`crates/peroun-test-tools/src/lib.rs`, every `Cargo.toml`, `Cargo.lock`, every
`package.json`, `package-lock.json`, `deny.toml`, `typos.toml`, `THIRD_PARTY_NOTICES.md` and every
lazy-chunk budget file, and the signature of `PtyHub::open_command` (lane F calls it while lane E
owns `pty.rs`). P10-T26, by the controller's ruling, is the one later change to these files: it
adds only what its task file lists (two event kinds in `protocol.ts` and `agent-types.ts`, the
`planSeen` store, the listener's call in `Workspace.tsx`, the slot in `ChatView.tsx`), plus one
call in lane I's `sidecar/src/claude/backend.ts` and one slot per row in lane N's
`ProfilesPanel.tsx`; the lanes rebase onto it and keep those lines. A lane that needs a change
there reports it, and the orchestrator makes it
on
`lane/p10-int` and rebases the lanes.

Cross-lane facts that hold without shared files:

- Every new IPC command exists from P10-T02, registered in `lib.rs`, and answers `NOT_AVAILABLE`
  until its lane replaces the stub (`git_*` lane A; `files_*`, `editor_save_as` lane C; `agents_*`
  and `agent_sign_in_terminal` lane F); the UI lanes test against mocks of `api.ts`,
  `editor/editorApi.ts` and `agents/agentsApi.ts`.
- The Trash and the consent: `peroun_edit::files::{Trash, SystemTrash}` (types from P10-T02,
  `SystemTrash` from lane C) and `editor/consent.rs` (real from P10-T02). Lane A's discards take a
  `&dyn Trash` and a `&dyn EditConsent` and test with fakes; production passes `SystemTrash` and
  `NativeConsent`, which meet first in P10-T19's `a_discard_uses_the_system_trash_end_to_end` (on
  the hosted runners).
- P10-T02 wires every call another lane's stub answers, so no lane edits a caller:
  - `Workspace.tsx` keeps the marker's rows in `workspace/mcpWatch.ts` (moved unchanged; lane J
    grows it), passes the explorer slot `onRetarget(from, to)` (`dirty.move` first, then the
    store's `retargetViewer`, both real; spec, Amendments from the design review, A15) and the
    editor `onRetargetTab(from, to)` through `ViewerView`, calls `releaseTerminal(ptyId)` (lane E)
    when a terminal tab closes,
    passes every agent event to `noteAuth(agentId, event)` (lane G), and passes the Changes slot
    `onOpenTerminal(cwd)` (its "Open a terminal here");
  - `Workspace.tsx` provides `TerminalOpener` (open a pty's tab, focused), which lane G's Settings
    row and card use; `ChatView.tsx` gives the sign-in card `onSignInTerminal(methodId)` over
    `agentSignInTerminal(key, methodId)`, passed by `MessageList.tsx` (lane H keeps the pass);
  - `explorer/useFolders.ts` refreshes on `onRepoChanged` for its root (lane B calls
    `repoChanged` after every step); `explorer/ExplorerPanel.tsx`'s drop targets include
    `terminalTargets` (lane E registers them), and `treeDrag.ts` handles the terminal kind
    ("Insert path");
  - `PtyHub::open` sets `PEROUN_TERMINAL_TAB` to the pty id for every pty, and the name joins
    `NESTED_SESSION_VARS` (lane M reads it; lane E keeps it in `pty.rs`); `Workspace.tsx` loads
    `workspace/terminalNotify.ts` after the first paint and handles the store's real
    `terminalAttention { tab, kind }` action (a tab marker, the status bar's counts, cleared when
    the tab is shown); `SettingsView.tsx` renders the lazy `TerminalNotifySettings` in its
    Notifications group (lane H keeps the slot); `crates/peroun-notify/Cargo.toml` and the bundle's
    helper list name the new binary;
  - the `account_*` commands over stubs, `ProfileKind::Account` refused on save,
    `config_dir_for` and `account_roots` (empty) wired into a session's start (`configDir`), its
    resume and the index's roots; `accountSignal` called by the claude backend (lane I keeps the
    call); `SignInCard.tsx` renders the lazy `AccountSignIn` for an `authRequired` with `account`
    (lane G keeps the branch) with `ChatView.tsx`'s `onSignedIn` (restart, then the returned first
    message), and `ProfilesPanel.tsx` renders it on its rows (lane N owns it after);
    `profiles_default_get` and `profiles_default_set` over stubs;
  - `setup` starts `notify_channel::start` on its own thread with the `others` flag `AppState` loads
    from `notify.json`; `agentEnv` sets `PEROUN_SESSION=1` for every agent the sidecar starts, and
    `PtyHub::open` drops an inherited one; ptys opened with `Runs::Agent` quote as A58 says;
  - `keyboard.ts` and `menu.rs` give `saveAs` (⇧⌘S, Ctrl+Shift+S; File → Save As…), sent to the
    focused editor's `EditorHandle.saveAs` (lane D answers it);
  - `sidecar/src/server.ts` routes `agent/authStatus`, `agent/signIn` and `agent/logout` to
    `sidecar/src/acp/account.ts` (lane F; stubs answer `{ state: "notDeclared" }`, an error,
    `{ supported: false }`);
  - `pty_list` answers `quoting: "posix"` until lane E.
- P10-T02 moves the `.diff*` rules out of `App.css` byte for byte, in order, into
  `app/ui/src/ui/diff.css`, imported by `App.tsx` right after `App.css`, so lane B owns
  them; the computed styles of the `chat` and `changes` scenes are equal before and after.
- P10-T02 makes real and tested: `Hunk.id` in both diff answers; `retargetViewer` and `dirty.move`;
  `repoSignal.ts`; `terminalTargets.ts`; `editor/consent.rs`; the moved `mcpWatch.ts`; the
  `AuthMethod` and `AgentDescription` fields with their defaults; the constants.
- `fixtures/release-1-1/**` (P10-S1: git output of failing hooks and refused pushes, a plugin
  server's status frames, the protocol's account answers) is read-only for every lane; a fixture a
  lane needs and lacks is reported, and the orchestrator adds it.

## Shared files

- `app/ui/src/explorer/ContextMenu.tsx` (lane D's) is called by lane B for the rows' menus, never
  edited by it.
- `app/ui/src/chat/tasks/**` is lane H's; `TasksPanel.tsx` keeps its own Stop.
- Release files: `CHANGELOG.md`, `changelog.d/**`, version files, `README.md`, `docs/images/**`,
  `CONTEXT.md`, `docs/architecture.md`, `docs/tasks/README.md` (the progress table `cargo xtask
  tasks` writes), `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `app/ui/src/demo/**` and
  `app/ui/tests/demo/**` (new scene ids only, prefixed `p10-`): P10-T19 only.

---

### P10-S1: Release 1.1 probe (lane 0, first)

Measurements first, on `main`: the first chunk and the chunks the Budgets table names, then again on
a scratch build with P10-T02's wires in place (M1, M2). Then, in scratch folders with temporary
homes: the `trash` crate on macOS and in the Linux container, links included (E1); git's output for
failing hooks, refused and diverged pushes and pulls, `pull.rebase` with `--no-rebase --ff-only`,
a credential prompt refused, `git apply` of a hunk with "\ No newline", process-group stops (E3);
the installed default agent's plugin server statuses and reconnects (E4); the protocol's account
schema (E5); the terminal library's element move in both headless engines (E6); the drop events
over a terminal (E7); key and menu checks (E8); rows for a real desktop (E9). Done: the spike
document, the fixtures with their README, the rulings applied.

### P10-T02: Interfaces and room (lane 0, after P10-S1)

Commands, types, constants, stubs, wires, the CSS move, the consent module, the registries, the
manifests and budgets, the trash test switch. **Tests:** `release_limits_match_the_spec` (three),
`new_commands_are_registered`, `new_wrappers_invoke_their_commands`, `hunks_carry_an_id`,
`retarget_moves_tabs_by_file_and_folder`, `dirty_move_keeps_text_and_parked_state`,
`repo_signal_reaches_its_listeners`, `terminal_targets_register_and_leave`,
`tree_drag_offers_insert_path_over_a_terminal`, `consent_texts_mark_hidden_characters`,
`discard_text_names_ten_then_more`, `delete_text_counts_to_the_cap`, `mcp_rows_moved_unchanged`,
`auth_fields_default`, `save_as_reaches_the_focused_editor`, `moved_diff_css_keeps_its_order`,
`new_slots_are_lazy`, `system_trash_switch_is_set_where_it_runs`, `linux_volume_is_capped`, and
the per-lane stub tests.

### P10-T03: Staging and discarding in the core (lane A)

**Tests:** `steps_run_by_argument_list`, `stage_adds_untracked_and_deleted`,
`unstage_before_the_first_commit_uses_rm_cached`, `discard_asks_then_trashes_then_restores`,
`cancel_changes_nothing`, `no_trash_refuses_the_discard`,
`a_refused_trash_midway_names_what_was_done`,
`folders_are_refused`, `submodules_are_never_discarded`, `step_paths_are_capped`,
`ignored_paths_are_refused`, `paths_must_stay_inside`, `hunk_stage_applies_exactly_that_hunk`,
`hunk_unstage_reverses_it`, `hunk_discard_trashes_a_copy_first`,
`hunks_keep_the_no_newline_marker`, `a_changed_file_refuses_the_hunk`,
`the_page_never_sends_patch_text`, `a_busy_repository_says_so`,
`a_step_past_its_time_ends_its_process_group`, `a_left_lock_is_named`,
`output_is_masked_and_capped`.

### P10-T04: Commit, branches, push and pull in the core (lane A)

**Tests:** `commit_sends_the_message_on_stdin`, `amend_replaces_the_last_commit`,
`an_empty_message_is_refused`, `commit_message_is_capped`, `hooks_run_and_their_failure_is_named`,
`no_step_overrides_hooks_path`, `repo_state_reads_branch_upstream_and_counts`,
`repo_state_names_an_operation_in_progress`, `detached_and_unborn_heads`,
`branches_are_listed_and_capped`, `switch_refuses_over_local_changes_with_git_s_output`,
`create_branch_checks_the_name`, `names_starting_with_a_dash_are_refused`,
`push_pushes_to_the_upstream`, `push_never_forces`, `publish_sets_the_upstream`,
`a_rejected_push_says_why`, `pull_fast_forwards_only`, `a_diverged_pull_says_so`,
`fetch_updates_the_counts`, `a_needed_prompt_fails_with_the_sign_in_line`,
`stop_ends_a_running_hook`; on the hosted Windows runner `windows_hooks_run_through_git`.

### P10-T05: Diff lines and scroll in Changes (lane B, first)

**Tests:** `the_diff_column_spans_the_longest_line`, `a_new_file_starts_at_the_left`,
`a_width_change_scrolls_to_the_left`, `chat_diffs_share_the_rule`; the widths in P10-T19's headless
round.

### P10-T06: Stage, unstage and discard in the Changes view (lane B)

**Tests:** `rows_offer_the_actions_their_side_allows`,
`conflicted_rows_offer_mark_as_resolved_only`,
`keys_stage_unstage_and_discard`, `list_actions_send_every_shown_row`,
`list_actions_disable_without_rows`, `hunk_buttons_follow_the_side`, `all_shows_no_hunk_buttons`,
`hunk_actions_send_index_and_id`, `a_running_step_holds_the_other_actions`,
`cancelled_steps_change_nothing`, `done_refreshes_and_signals_the_repository`,
`errors_show_as_an_alert_with_the_output`, `row_buttons_are_siblings_not_nested`,
`unsaved_files_are_not_discarded`, `button_names_include_the_file`.

### P10-T07: The commit box, branches, push and pull in the Changes view (lane B)

**Tests:** `commit_box_commits_with_mod_enter`, `commit_disabled_without_staged_changes`,
`amend_fills_and_restores_the_message`, `an_operation_in_progress_disables_commit`,
`branch_menu_lists_and_switches`, `create_branch_validates_inline`, `counts_and_their_tooltip`,
`publish_when_no_upstream`, `several_remotes_ask_which`,
`push_pull_fetch_call_the_core_and_refresh`,
`a_long_step_shows_stop_after_two_seconds`, `stop_cancels_the_step`,
`a_hook_failure_names_the_hook_and_shows_output`, `a_sign_in_failure_offers_a_terminal`,
`a_diverged_pull_offers_a_terminal`, `the_scm_chunk_loads_with_the_view`,
`uses_tokens_in_both_themes`.

### P10-T08: File operations and Save As in the core (lane C)

**Tests:** `names_follow_every_rule`, `windows_names_follow_their_rules`,
`rename_never_replaces_a_file`, `rename_never_replaces_a_folder`,
`rename_moves_into_another_folder`, `rename_falls_back_without_the_flag`,
`folders_are_unsupported_without_the_flag`, `cross_device_moves_are_refused`,
`create_folder_never_replaces`, `count_items_stops_at_the_cap`, `count_items_finds_a_nested_git`,
`system_trash_holds_the_file`, `system_trash_takes_a_link_not_its_target`,
`create_makes_an_empty_file`, `create_never_replaces`, `create_needs_a_known_folder`,
`paths_must_stay_inside`, `git_components_are_refused`, `config_paths_are_refused`,
`rename_answers_both_canonical_paths`, `case_only_renames_work_where_case_folds`,
`the_folder_itself_is_never_moved`, `known_and_session_folders_are_never_moved_or_deleted`,
`nested_repositories_are_never_deleted`, `delete_asks_and_cancel_keeps_the_file`,
`delete_counts_a_folder_to_the_cap`, `delete_goes_to_the_trash`, `no_trash_refuses_the_delete`,
`links_are_trashed_as_links`, `save_as_creates_the_target_and_grants_it`,
`save_as_replaces_after_the_dialog_asked`, `save_as_refuses_a_dirty_target`,
`save_as_refuses_git_and_config_targets`, `save_as_outside_known_folders_is_picked`,
`cancelled_save_as_writes_nothing`; on the hosted Windows runner
`windows_reserved_names_are_refused_by_the_host`, `a_held_file_says_it_is_in_use`.

### P10-T09: File operations in the tree and Save As in the editor (lane D)

**Tests:** `menus_offer_new_rename_move_delete`, `keys_have_no_single_letter`,
`name_field_checks_as_you_type`, `enter_creates_and_opens_a_new_file`, `escape_cancels`,
`rename_selects_up_to_the_last_dot`, `rename_retargets_open_tabs`, `a_drag_onto_a_folder_moves`,
`move_to_lists_folders`, `delete_stops_on_unsaved_text`, `delete_cancelled_changes_nothing`,
`core_refusals_show_in_place`, `save_as_retargets_this_tab_only`, `cancelled_save_as_does_nothing`,
`the_actions_chunk_loads_on_first_use`, `focus_returns_to_the_tree`.

### P10-T10: Terminals that keep their screen when moved (lane E, first)

**Tests:** `a_moved_terminal_keeps_its_object_and_screen`,
`a_parked_terminal_is_disposed_after_the_limit`, `closing_a_tab_releases_at_once`,
`the_host_has_the_terminal_background_from_the_start`, `a_taken_terminal_fits_and_sends_its_size`;
the move in P10-T19's headless round.

### P10-T11: Dropping files on a terminal (lane E)

**Tests:** `drops_insert_quoted_paths`, `quoting_per_shell`, `cmd_refuses_double_quotes`,
`drops_are_capped`, `a_terminal_drop_opens_nothing`, `hidden_terminals_take_no_drop`,
`tree_drags_insert_the_path`, `the_core_reports_the_quoting`.

### P10-T12: Sign-in state, sign-in and sign-out in the sidecar and the core (lane F)

**Tests:** `initialize_declares_terminal_auth`, `terminal_methods_keep_args_and_env`,
`terminal_method_args_are_capped`, `auth_status_answers_where_declared`,
`undeclared_status_answers_not_declared`, `unknown_states_read_as_unknown`,
`sign_in_authenticates_and_stops`, `logout_where_declared`, `logout_undeclared_is_unsupported`,
`short_lived_processes_always_stop`, `terminal_sign_in_uses_the_recorded_method`,
`a_method_not_in_the_event_is_refused`, `the_launch_is_resolved_again`,
`method_args_follow_the_launch`, `trust_variables_refuse_the_method`,
`hidden_characters_refuse_the_method`, `the_question_shows_the_command_word_for_word`,
`cancel_starts_nothing`, `run_opens_a_titled_terminal_in_the_session_folder`,
`settings_sign_in_runs_in_the_home_folder`; on the hosted Windows runner
`cmd_shims_follow_the_character_rule`.

### P10-T13: Sign-in and sign-out in Settings and the start card (lane G)

**Tests:** `settings_shows_each_agent_s_state`, `declared_status_is_asked_on_open`,
`seen_outcomes_fill_the_rest`, `sign_in_lists_the_methods`,
`own_method_signs_in_with_progress_and_stop_waiting`, `terminal_method_opens_a_focused_tab`,
`exit_zero_restarts_the_session`, `another_exit_offers_try_again`,
`card_offers_sign_in_in_a_terminal`, `sign_out_confirms_then_signs_out`,
`undeclared_sign_out_explains`, `texts_name_no_brand`.

### P10-T14: Plan feedback, tool details and task chips (lane H)

**Tests:** `typed_feedback_sends_and_keeps_planning`, `the_button_label_follows_the_box`,
`enter_sends_shift_enter_breaks`, `composing_enter_does_not_send`,
`the_hint_names_where_text_goes`, `the_setting_unfolds_every_row`,
`turn_action_unfolds_and_folds_its_turn`, `groups_follow_the_turn_action`,
`permission_cards_unchanged`, `a_chip_stops_its_task`, `the_chip_body_still_opens_the_panel`,
`a_failed_stop_says_so`, `stop_buttons_are_named`.

### P10-T15: The message box and the model list (lane I)

**Tests:** `the_list_shows_before_a_pending_pick_applies`,
`the_pending_pick_is_current_in_the_list`,
`a_failed_pick_returns_the_applied_value`, `descriptions_match_after_names`,
`every_word_must_appear`, `rows_stay_capped`, `tight_row_below_300_px`,
`effort_joins_the_model_menu_when_tight`, `the_mode_pill_keeps_its_name_when_icon_only`,
`a_hidden_box_is_measured_when_shown`, `a_width_change_measures_again`,
`paste_keeps_text_and_image`, `paste_of_names_only_attaches`; the row at 180 to 300 px and four
panes at 900×700 in P10-T19's headless round.

### P10-T16: The plugins marker explains itself (lane J)

**Tests:** `a_reconnect_asks_every_problem_session`,
`ready_frames_are_asked_again_after_three_seconds`,
`problems_are_asked_every_thirty_seconds_and_stop`, `asks_are_capped_at_eight_sessions`,
`an_older_ready_frame_does_not_overwrite_an_answer`, `focus_asks_again`,
`the_tooltip_names_the_servers`, `the_marker_opens_the_mcp_tab`,
`problems_list_servers_without_a_configured_row`, `the_marker_clears_when_all_reconnect`,
`configured_rows_use_the_watcher_s_rows`, `the_recheck_chunk_loads_with_the_first_problem`.

### P10-T17: File links in replies (lane K)

**Tests:** `markdown_links_with_file_targets_open`, `labels_stay_the_link_text`,
`file_urls_in_text_link`, `percent_escapes_are_decoded_once`,
`escaped_separators_refuse_the_target`,
`angle_targets_keep_spaces`, `line_suffixes_are_taken_off`, `names_with_double_dots_link`,
`tilde_paths_expand_in_the_core`, `absolute_paths_in_any_known_folder_resolve`,
`outside_paths_stay_text`, `other_schemes_stay_inert`, `windows_file_urls_with_drives_and_shares`
(hosted Windows runner), `the_link_menu_works_on_target_links`.

### P10-T18: Sessions from other folders (lane L)

**Tests:** `agent_env_stays_under_its_root`, `agent_env_refuses_the_real_home`,
`agent_tests_are_isolated` (xtask, over the test files), `real_model_tests_need_the_key_variable`,
`folder_states_are_known_temporary_gone_or_elsewhere`, `folder_states_are_capped`,
`other_folders_group_collects_the_rest`, `other_folders_sit_below_and_start_collapsed`,
`old_no_folder_prefs_still_match`, `pinned_sessions_stay_pinned`, `a_session_hides_and_shows_again`,
`hide_all_hides_the_group`, `hidden_sessions_are_capped`, `nothing_is_deleted`.

### P10-S2: Plan limits probe (lane 0, beside P10-T02)

L1 the limit events in the stream (the fake service sending the limit headers; the scale,
freshness and shape of `rate_limit_event`; the retry message), L2 the kind of access
(`accountInfo()` per access, whether it makes a request), L3 anything else free and local. Rules:
P10-S1's isolation; a made-up token only against the fake service. Record
`docs/spikes/s14-plan-limits-probe.md`, fixtures `fixtures/release-1-1/limits/`; its rulings are
the spec's Q1 to Q7 (events for a subscription only, the windows from `unifiedWindows` on a share
of 1, changes only, the retry routed by `usage_limit`, the access from four fields).

### P10-T26: Plan limits interface addendum (lane 0, after P10-T02 and P10-S2)

**Tests:** `plan_events_are_typed`, `limit_messages_reach_the_decoder`,
`account_info_never_holds_the_first_prompt`, `plan_seen_keeps_the_latest_per_session`,
`the_plan_slot_is_lazy`.

### P10-T27: Plan limits from the agent's reports (lane O)

**Tests:** `each_window_is_decoded`, `the_scale_is_p10_s2_s`,
`per_model_windows_keep_the_agent_s_word`, `a_retry_on_a_limit_reads_reached`,
`malformed_events_give_nothing`, `access_is_plan_usage_or_unknown`, `nothing_is_requested`; the
end-to-end test over the fake service's limit headers, under a made-up subscription token (Q1).

### P10-T28: Plan limits in the chat view and Connections (lane O)

**Tests:** `usage_based_says_no_plan_limit`, `the_line_shows_the_tightest_limit`,
`the_popover_lists_every_window`, `unknown_fields_say_not_reported_yet`,
`nearly_used_warns_in_words_and_colour`, `a_reached_limit_names_its_reset`,
`reset_times_carry_the_day_when_not_today`, `the_row_shows_last_known_values`,
`refused_storage_shows_not_reported_yet`, `last_known_is_capped`, `the_line_is_accessible`,
`both_themes_have_tokens`.

### P10-T22: The notify helper, its channel and the hook entries (lane M)

**Tests:** `the_helper_sends_kind_and_tab_only`, `the_helper_exits_zero_without_peroun`,
`the_helper_prints_nothing`, `the_helper_gives_up_after_200_ms`, `the_channel_is_the_user_s_only`,
`the_channel_refuses_unknown_kinds_and_tabs`, `the_channel_caps_size_time_and_rate`,
`other_terminals_count_only_when_allowed`, `hook_entries_preview_exactly_two`,
`off_removes_only_peroun_s_entries`, `a_moved_helper_is_still_found_and_removed`,
`read_only_levels_are_refused`; on the hosted Windows runner `the_pipe_admits_only_the_user`.

### P10-T23: Terminal attention and the settings switches (lane M)

**Tests:** `the_switch_shows_the_entries_and_asks`, `off_removes_them`,
`the_other_terminals_switch`,
`a_waiting_call_marks_the_tab_and_notifies`, `finished_marks_and_clears_when_shown`,
`notices_carry_no_agent_text`, `the_listener_loads_after_the_first_paint`.

### P10-T24: The default agent's sign-in in the core (lane N)

**Tests:** `status_reads_the_ruled_fields`, `use_my_settings_routed_elsewhere_refuses_sign_in`,
`choices_follow_the_ruled_versions`, `sign_in_opens_the_address_once_and_waits`,
`an_unknown_prompt_falls_back_to_a_tab`, `a_paste_code_prompt_falls_back`,
`silence_falls_back_after_20_s`, `cancel_stops_the_process_group`,
`output_is_capped_and_never_logged`, `a_bad_address_falls_back`, `sign_out_asks_first`,
`an_account_folder_is_private_and_empty`, `account_runs_get_their_folder_and_blanks`,
`deleting_signs_out_then_trashes`, `account_sessions_are_indexed_with_their_connection`,
`macos_refuses_the_kind_when_the_keychain_is_shared`, `the_default_is_stored_and_survives`,
`the_first_sign_in_becomes_the_default`, `the_ruled_error_names_the_connection`,
`other_errors_name_nothing`. Every run uses a fake program; nothing signs in or opens a browser.

### P10-T25: The default agent's sign-in in Settings and the start card (lane N)

**Tests:** `the_row_shows_state_and_kind`, `a_routed_default_offers_an_account`,
`the_panel_lists_the_choices`, `no_choices_go_straight_to_a_terminal`,
`the_address_shows_with_copy_and_open_again`, `done_closes_and_refreshes`,
`failed_shows_the_message_and_try_again`, `cancel_stops_the_sign_in`, `fallback_focuses_the_tab`,
`the_card_signs_in_and_restarts`, `the_form_offers_the_account_kind`, `sign_out_reads_signed_out`,
`first_run_opens_the_choices_in_the_card`, `first_run_sends_the_kept_message_after_sign_in`,
`configured_sessions_keep_the_error`, `the_default_is_marked_and_changed`,
`new_session_starts_on_the_default`,
`nothing_secret_is_kept`, `the_panel_is_lazy`.

### P10-T21: Housekeeping (the controller; local part after P10-S1, remote part in P10-T19)

No blind tests: the controller runs the spec's Section 19 with its keep and delete rules, every
`release/*` branch kept; records the inventory before and after; changes `docs/publishing.md`'s CI
branch step to delete a `ci/*` branch once its run ends. The Linux volume's cap is P10-T02's
(`linux_volume_is_capped`).

### P10-T19: Verification and 1.1.0 (after the lanes)

- [ ] Gates on `lane/p10-int`; the cross-lane tests (`a_discard_uses_the_system_trash_end_to_end`
  on the hosted runners, `commit_and_push_with_a_failing_hook_end_to_end`,
  `a_move_retargets_an_open_editor_end_to_end`, and on the hosted Windows runner
  `windows_commit_with_a_hook_end_to_end`); bundle and binary tables against 1.0.0.
- [ ] Demo scenes `p10-*`; headless checks at three sizes in both themes with the served policy
  (the diff widths, the moved terminal, the tight row, four panes at 900×700, the marker's tooltip
  and the problem rows, the commit box, the file actions); no bare control; no new chunk at start;
  no request outside the app; findings fixed in one wave.
- [ ] README feature lines checked; stale screenshots taken again headless; links left on 1.0.0.
- [ ] `docs/verification/plan-10.md` with the owner's steps after the merge; P2-T16 rows;
  `CONTEXT.md`, architecture.
- [ ] The `mark-latest` workflow (`.github/workflows/latest.yml`) and its test
  `latest_job_marks_the_newest_merged_prerelease`; the owner's "mark latest" step gone from the
  records.
- [ ] After the dry run, P10-T21's remote part: finished `ci/*` and `release-dry/*` branches
  deleted; every `release/*` branch kept, under the ruleset "Protect main and release branches";
  the inventory after, in the record.
- [ ] Changelog `[1.1.0]`; version 1.1.0; the dry run, `release/1.1.0`, the tag, the release
  workflow watched by REST polls at most every 2 minutes, published as a pre-release; remote `main`,
  the tap, the bucket and the README's links left on 1.0.0. Report to the owner.

## Deferred

`P10-T20` (planned): the spec's What is left. Plans 5b (`P5-T20`) and 6b (`P6-T14`) keep the tasks
the spec's [Plan 5b and Plan 6b tasks taken
over](../specs/2027-01-05-release-1-1.md#plan-5b-and-plan-6b-tasks-taken-over)
does not name; `P4-T38`, `P8-T27` and `P9-T17` keep their rows.
