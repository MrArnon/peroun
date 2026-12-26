# Other Providers Implementation Plan (Plan 6)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** any agent program that speaks the Agent Client Protocol runs in Peroun's chat: sessions
start, load and resume; turns stream text, thoughts, tool calls with diffs, plans and usage;
permission requests reach the permission card; interrupt cancels; the agent's modes, models and
options are offered; its listed sessions appear in the sidebar and resume. Programs come from an
agent table on the `PATH`, the core's file dialog or a custom agent the owner confirmed, and each
runs only after consent. Release 0.9.0.

**Architecture:** the sidecar gains a second backend, `acp/`, that starts one agent process per
session and turns it into the existing `AgentSession` interface through a bounded newline reader,
a JSON-RPC table and capped decoders; it maps the protocol's updates onto the chat's events, with
a few new kinds. The Rust core decides which program may run (`peroun-agents`: the table, the
settings file, consent in a native dialog), hands the sidecar a launch, keeps every agent's
process id to end it with the sidecar, and stores the agents' listed sessions in `peroun-index`
behind a new `SessionSource` trait. The UI adds an agent choice to the new session dialog, badges,
lazy cards for plans, sign-in and options, and Settings → Agents.

**Tech stack:** as before; one new Rust crate, `peroun-agents`, with dependencies already in the
lock; nothing new in the sidecar or the UI.

**Spec:** `docs/specs/2026-12-28-other-providers.md` (decided under the owner's delegation, with
its [Decisions](../specs/2026-12-28-other-providers.md#decisions),
[Research](../specs/2026-12-28-other-providers.md#research) and
[Limits](../specs/2026-12-28-other-providers.md#limits)).

## Global Constraints

- In-app and public text names no brand or product; an agent appears only as its command, in code
  style, or as the name the owner gave a custom agent. Tests use synthetic names (`alpha/`,
  `fake-agent`, `beta-agent`) and synthetic content made by the tests or committed under
  `fixtures/acp/` by P6-S1. Package names appear only inside install commands in
  `docs/spikes/s8-acp-probe.md` and `docs/verification/plan-6.md`; in-app hints name the tool.
- Initial JS ≤ 170 KiB gzip -9 and CSS ≤ 20 KiB (the bundle budget gate). The plan adds at most
  1.5 KiB of initial JS (0.5 KiB in P6-T02, 0.4 KiB in P6-T10, 0.6 KiB in P6-T11); as Plans 4 and 5
  ruled, the shares are guidance; the gate and the plan cap are binding: 0.8.0's initial JS after
  P6-T02 moves `PlanCard` and `HooksItem` into lazy chunks (172,344 B, P6-S1's M1) plus 1,536 B,
  that is 173,880 B. Every new view is a lazy chunk with a file in `app/ui/lazy-chunks.d/`, all added
  by P6-T02.
- No network calls or telemetry by the app. Agent programs are the owner's, started only after
  consent; nothing is downloaded. No test sends a prompt to a real agent or reaches a model: tests
  use `fixtures/acp/fake-agent.mjs`; only P6-S1 runs real programs, for `initialize` and
  `session/new`.
- Every program Peroun starts is an argument list with `shell: false`, except the Windows rule for
  `.cmd` and `.bat` (spec Section 2). A program comes from the table on the `PATH`, the core's file
  dialog or a confirmed custom agent; the webview never names one.
- Everything an agent sends is read by bounded code Peroun owns, with the exact limits of the
  spec's Limits table checked before anything grows, each a named constant of
  `sidecar/src/acp/types.ts`; no event passes `MAX_EVENT_BYTES`, and each budget period's bytes
  and events are capped; decoded values are Peroun's own capped types; only Peroun's events reach
  the webview. An agent's standard error and malformed lines never reach a log or a file.
- Text from agents renders as text nodes (replies through the chat's Markdown renderer); hidden
  bidirectional characters show as visible marks.
- Light and dark from existing tokens; AA contrast; colour never the only signal; WAI-ARIA patterns
  for menus, listboxes and dialogs; visible focus; animation only without
  `prefers-reduced-motion: reduce`.
- macOS, Windows and Linux; OS-specific code only in `#[cfg]` modules and `sidecar/src/acp/windows.ts`;
  paths through `Path` and `node:path`; CRLF tolerated.
- The owner's window rule holds for every check: no app window, no visible browser, no `open -a`;
  the browser checks run headless, and anything needing a real window is a P2-T16 row.
- No lane edits a file the "Frozen after P6-T02" list below names.
- Each feature task adds the changelog fragment its task file names.
- Commits: `test(<id>): …`, then `feat(<id>): …`; signed off (`-s`) with the `Co-Authored-By`
  trailer the orchestrator's instructions name; identity MrArnon
  `<max.polyakov.vrn@gmail.com>` only. Never `git stash`, never amend, never `--no-verify`, always
  explicit pathspecs. Full SHAs in task front matter.
- Comments say why, briefly; no task ids in code, comments or test names.

## Review Focus

1. No agent program starts, for a session, a "Check" or a history refresh, before its program path
   is consented in the native dialog; a new path asks again; the webview never names a program
   (P6-T07, P6-T08, `no_agent_starts_without_consent`).
2. A launch comes only from a table row found on the `PATH`, a program chosen in the core's dialog
   or a confirmed custom agent; custom arguments are capped and never pass through a shell (P6-T07).
3. On Windows a `.cmd` or `.bat` program runs through `cmd.exe /d /s /c` only when its path and
   arguments hold no shell syntax (`" & | < > ^ % ! ( )`, CR, LF, a trailing backslash); anything
   else is refused (P6-T03, `shell_syntax_is_refused_on_windows`).
4. A line of 8,388,609 B is refused before it is kept and the agent stopped; one partial line at
   most is buffered; the 100th malformed line stops the agent (P6-T03).
5. An agent that stops reading is stopped at 16,777,216 B waiting, and never blocks a caller
   (P6-T03, `a_full_pipe_stops_the_agent`).
6. Every row of the Limits table is a named constant (`limits_match_the_spec`,
   `rust_limits_match_the_spec`) with a test at N and N + 1 (P6-T04's
   `field_caps_hold_at_n_and_n_plus_one`, P6-T05's
   `request_and_option_caps_hold_at_n_and_n_plus_one`, P6-T06's `listed_titles_are_capped`,
   P6-T02's `common_decoders_cap_their_fields` and `acp_start_needs_an_absolute_program`, P6-T03's
   `agent_errors_are_cut_and_masked`, P6-T07's `custom_names_and_args_are_validated`, P6-T08's
   `login_env_is_all_or_nothing` and `setting_lengths_are_checked`); no event passes
   `MAX_EVENT_BYTES` and the period budgets hold (`no_event_passes_the_byte_limit`,
   `period_budgets_count_what_they_hold_back`); a wrong-typed entry drops that entry only.
   Limits counted in other units (bytes a period, held prompts, tool state) have their own named
   tests in P6-T04.
7. `fs/*`, `terminal/*`, `elicitation/create` and unknown requests answer "method not found";
   Peroun declares no client capability and never runs a command an agent names (P6-T03).
8. A permission is answered only with the option the owner picked; a cancelled turn answers every
   open request `cancelled`; more than 32 open requests are cancelled (P6-T05).
9. A session starts in the agent's default mode; only modes the agent listed are sent (P6-T05).
10. After `session/cancel` an agent that does not answer within 10 s is stopped and the turn ends
    (P6-T04, `a_stuck_cancel_ends_the_turn_and_the_agent`).
11. Stopping a session ends the agent's whole process group (Unix) or tree (Windows); the core ends
    every recorded agent tree, listings' and checks' included, when the sidecar dies and at quit,
    never a pid its guard refuses; at quit `session/close` is skipped and all stop within 3 s
    (P6-T03, P6-T04 `quit_skips_session_close_and_stops_within_3_s`, P6-T08 `pid_guards_hold`).
12. Listed rows of one agent never touch the default agent's rows or another agent's; ids are
    `acp:<agent>:<sessionId>`; ids outside the pattern are dropped (P6-T06, P6-T09).
13. No listing runs at start, on a timer or without consent (P6-T09 `refresh_needs_consent`, and
    end to end P6-T13 `refresh_needs_consent_end_to_end`, `closed_without_consent_lists_nothing`).
14. The default agent's start, events and safety rules are unchanged: `agentId` absent means the
    native backend, its mode list and `drop_disallowed_mode_updates` still apply (P6-T02,
    P6-T08, `default_agent_start_is_unchanged`, `mode_filter_applies_to_the_default_agent_only`);
    its environment gains the login shell's variables on Unix (spec Decision 13).
15. Agent text, tool titles, plan entries, command, mode and option names with `<script>`,
    `<img>`, ANSI and U+202E render as text with visible marks (P6-T11, P6-T12).
16. None of the new chunks loads at start; initial JS ends within 1,536 B over 0.8.0 (P6-T02,
    P6-T11, P6-T13).
17. No test reaches a real agent or a model: the sidecar tests run `fixtures/acp/fake-agent.mjs`
    only (every lane); the probe runs real programs with their home and data folders under
    `/tmp/peroun-p6/<row>` (P6-S1).
18. The native dialogs show exactly what runs: names, arguments and program paths with hidden or
    control characters are refused, each word is shown as it runs, consent shows the canonical
    path, and a secret-looking argument is warned about (P6-T07).
19. No folder an agent names makes the app open a network path: `\\` and `//` folders are refused
    in listings, the store and the host (P6-T06, P6-T09, P6-T08).
20. Prompts typed while an ACP session opens or signs in are held and sent in order, never lost
    (P6-T04 `prompts_before_ready_are_held_in_order`, P6-T05 `prompts_wait_while_signing_in`).
21. An agent started from a GUI launch sees the login shell's variables, and for an ACP session no
    value of them travels in an IPC payload (P6-T08 `login_env_keeps_every_variable_but_peroun_s`,
    P6-S1 E9); no `Debug` output holds a value (P6-T02 `login_shell_debug_shows_names_only`,
    P6-T08 `sidecar_spec_debug_shows_names_only`).
22. Budgets never withhold a control event: `ready`, a permission request, sign-in, an error and
    `closed` always reach the chat, state is coalesced and only bulk updates are dropped, with
    "Some updates from the agent were dropped" (P6-T04 `control_events_pass_every_budget`, P6-T05
    `permission_requests_pass_the_budgets`, `auth_required_passes_the_budgets`).
23. The sidecar keeps at most `MAX_SESSION_KEPT_BYTES` for a session; open tool calls' state is
    capped and freed (P6-T04 `tool_state_is_bounded_and_freed`, `held_prompts_are_capped_in_bytes`,
    P6-S1 E4's peak memory).
24. No secret of the environment leaves the sidecar in an agent's error text or standard error
    tail (P6-T02 `secrets_are_masked`, P6-T03 `the_stderr_tail_is_masked`, P6-T04
    `the_ending_error_carries_the_agent_output`).
25. Peroun's own `node` never runs with a loader variable, and every agent gets them back (P6-T02
    `loader_variables_are_moved`, `default_agent_gets_loader_variables_back`, P6-T03
    `agents_get_loader_variables_back`, P6-T08 `the_sidecar_gets_no_loader_variables`).

## Owner decisions

The owner set the scope (`docs/tasks/P6-T01-other-providers.md` and the original design) and
delegated every other call on 2026-12-26. The spec's
[Decisions](../specs/2026-12-28-other-providers.md#decisions) record each as decision — why —
cost if wrong, with the licence of each agent row. P6-S1's rulings amend the spec, this plan and
the task files before the lanes start.

## Lanes

The lanes run in parallel worktrees after P6-T02, except lane A2, which branches from lane A's
reviewed P6-T03 commit (its listing drives the real connection). No two lanes edit the same file;
tasks within a lane run in the order listed, and `depends_on` records that order.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| 0 — probe and interfaces | P6-S1 → P6-T02 | `docs/spikes/s8-acp-probe.md`, `fixtures/acp/**`, `spike/p6/**` (ignored); then the files P6-T02 lists |
| A — the protocol client | P6-T03 → P6-T04 → P6-T05 | `sidecar/src/acp/{connection,windows,decode,map,backend,requests,options,signin}.ts`, `docs/adr/0016-agent-programs.md`; tests: new `sidecar/tests/acp-{connection,windows,sessions,turns,requests,options}.test.ts` |
| A2 — listing (after P6-T03) | P6-T06 | `sidecar/src/acp/list.ts`; tests: new `sidecar/tests/acp-list.test.ts` |
| B — table and host | P6-T07 → P6-T08 | `crates/peroun-agents/src/{table,rows,settings,custom,resolve}.rs`, `crates/peroun-agents/tests/**`, `app/src-tauri/src/agents/{settings,consent}.rs`, `app/src-tauri/src/agent/{host,commands,acp}.rs`, the `agent_start` function in `app/src-tauri/src/ipc.rs`, `crates/peroun-paths/src/shell.rs`; tests: new `app/src-tauri/tests/{agents_settings,agent_acp_host}.rs`, `crates/peroun-paths/tests/login_env.rs` |
| C — history | P6-T09 | `crates/peroun-index/src/{source,store}.rs`, `app/src-tauri/src/agents/history.rs`; tests: new `crates/peroun-index/tests/listed.rs`, `app/src-tauri/tests/agents_history.rs` |
| D — choosing and settings | P6-T10 → P6-T12 | `app/ui/src/workspace/{NewSessionDialog,TabStrip,Workspace}.tsx` (Workspace: the start and restart paths), `app/ui/src/workspace/useFocusedStatus.ts`, `app/ui/src/{StatusBar,SessionSidebar}.tsx`, `app/ui/src/workspace/session-menu/**`, `app/ui/src/agents/{ListedSession,AgentSettings,AgentBadge}.tsx`, `app/ui/src/agents/agents.css`; tests: new `app/ui/tests/{agents-choice,agent-settings}/**` |
| E — the chat | P6-T11 | `app/ui/src/chat/{reducer,modes,modeCycle}.ts`, `app/ui/src/chat/{ChatView,MessageList,Composer,MessageActions,ContextBar,TasksSlot,ToolCard}.tsx`, `app/ui/src/agents/{AgentPlan,SignInCard,AgentOptions}.tsx`, `app/ui/src/agents/chat.css`; tests: new `app/ui/tests/agents-chat/**` |
| — (after the lanes) | P6-T13 | `app/src-tauri/tests/agents_end_to_end.rs`, `app/ui/src/demo/**`, `app/ui/tests/demo/**`, `docs/verification/plan-6.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`, `README.md`, `CHANGELOG.md`, `changelog.d/**`, version files, `docs/tasks/**` front matter |

Each feature task also adds its own `changelog.d/<name>.<kind>.md`; the names differ.

Order: P6-S1 starts on `main` after 0.8.0 (P5-T19); P6-T02 after P6-S1. Then lanes A, B, C, D and
E start at once; no one of them waits for another: every function a lane calls in another lane's
file exists as a compiled stub from P6-T02. Lane A2 branches from lane A's P6-T03 commit once its
review has passed, and merges after lane A has merged. Each lane merges after its own final
`cargo xtask check` on a rebase onto `main`. P6-T13 starts after all lanes have merged.

Frozen after P6-T02: `sidecar/src/{protocol,backend,server,main,mock-backend,stdio}.ts`,
`sidecar/src/acp/{types,limits,processes,decode-common}.ts`, `sidecar/package.json`,
`fixtures/acp/**`, `app/ui/src/api.ts`, `app/ui/src/chat/outgoing.ts` (frozen since P3-T19),
`app/ui/src/agent-types.ts`, `app/ui/src/agents/agentsApi.ts`,
`app/ui/src/agents/{AgentSettingsSlot,AgentPlanSlot,SignInSlot,AgentOptionsSlot,ListedSessionSlot}.tsx`,
`app/ui/src/workspace/SettingsView.tsx`, `app/ui/vite.config.ts`, `app/ui/tests/helpers/**`,
`app/src-tauri/src/lib.rs`, `app/src-tauri/src/agents/{mod,types}.rs`,
`app/src-tauri/src/agent/mod.rs`, `app/src-tauri/src/commands.rs`, `app/src-tauri/src/state.rs`,
`crates/peroun-agents/src/lib.rs`, `crates/peroun-index/src/lib.rs`,
`crates/peroun-cli/src/text.rs`,
`crates/peroun-paths/src/lib.rs`, `crates/peroun-lsp/src/table.rs`, every `Cargo.toml`,
`Cargo.lock`, `app/ui/package.json`, `package-lock.json`, `deny.toml`, `typos.toml`,
`THIRD_PARTY_NOTICES.md`, `docs/adr/README.md` and every lazy-chunk budget file. A lane that needs
a change there reports it, and the orchestrator makes it on `main` and rebases the lanes.

Cross-lane facts that hold without shared files:

- Every new sidecar method and IPC command exists from P6-T02, answering "Not available yet" until
  its lane replaces the stub; `server.ts` routes the new methods to the optional `AgentSession`
  methods and to `acp/list.ts`'s two functions, so lane A never edits it. UI lanes test against
  mocks of `agents/agentsApi.ts` and `api.ts`, so no UI task waits for the core or the sidecar.
- `sidecar/src/acp/types.ts` holds every capped type the decoders produce, every limit of the
  spec's Limits table as a named constant (`MAX_MESSAGE_BYTES` = 8,388,608 and the rest) and every
  line the sidecar shows (`TEXT`); lanes A and A2 import them, never restate a number or a line.
- `acp/limits.ts` (`cut`, `cutBytes`, `clean`, `maskSecrets`, `agentEnv`), `acp/processes.ts`
  (the shared slot counter of
  `MAX_AGENT_PROCESSES` and the `agent/process` reporter) and `acp/decode-common.ts`
  (`decodeAgentInfo`, `decodeAuthMethods`, `decodeCapabilities`) are real and tested from P6-T02,
  so lanes A and A2 share them without waiting on each other.
- `acp/connection.ts` exists from P6-T02 with its full interface (`openAgent`, `AgentConnection`)
  and a stub that throws; lane A replaces the body, and lane A2's `list.ts` imports it.
- The sidecar's `ready` without `features` means every feature; the default agent's backend is
  not touched by any lane.
- `peroun-agents`' `lib.rs` declares `table`, `rows`, `settings`, `custom` and `resolve` from
  P6-T02, each a stub with its types; `rows()` returns the empty list until P6-T07.
- `peroun_paths::find_program` is real and tested from P6-T02, and `peroun-lsp`'s lookup calls it,
  so lane B's lookup tests have data.
- `SessionRow` carries `agent`, `agentSessionId` and `listed` from P6-T02, filled for the default
  agent's file rows (`agentSessionId` is the id, `listed` false); `ListQuery.agent` filters from
  P6-T02. Lane C adds the listed rows; `get_transcript` answers "LISTED_SESSION" for a listed row
  from P6-T02, which the UI's resume panel reads.
- The host records the `agent/process` notification's pids from P6-T02 (`AgentHost::agent_pids`),
  so lane B's tests of ending them and lane A's `openAgent` meet at one notification shape.
- Lane C calls lane B's `peroun_agents::resolve`, `agents::settings::ensure_consent`,
  `agents::consent::NativeConsent` and `AgentHost::list_agent_sessions`, and lane B calls lane C's
  `agents::history::forget_in`; all exist as compiled stubs from P6-T02, each lane's tests
  inject fakes for the other's, and P6-T13's cross-lane tests check the real composition through
  `refresh_agent`, `after_event_with` and `remove_custom_in`, which the commands call (spec
  Decision 62).
- `peroun_paths::{SIDECAR_LOADER_VARS, AGENT_ENV_PREFIX, sidecar_env}` and the Rust limits
  (`peroun-agents`' custom-agent limits, `agent/acp.rs`'s setting lengths and
  `PID_START_TOLERANCE`) are named in P6-T02; no lane writes a limit as a number.
- `peroun_index::is_plain_local_folder` and the `Indexer`'s `SessionSource` impl are real from
  P6-T02; `AppState::index_path()` gives lane C the file for its own write connection.
- The fake agent `fixtures/acp/fake-agent.mjs` and its scenarios are read-only for every lane; a
  scenario key a lane needs and the agent lacks is reported, and the orchestrator adds it on
  `main`.
- Initial code calls only the five agent wrappers of `api.ts` (`agentSetAgentMode`, `agentsList`,
  `agentsRefreshHistory`, `agentSetConfig`, `agentAuthenticate`); lazy views import every other
  wrapper from `agents/agentsApi.ts`, so
  the first chunk grows only by what P6-T02, P6-T10 and P6-T11 add.
- UI text for agents comes from `AgentInfo.name` and `AgentInfo.command`, shown through
  `agents/AgentBadge.tsx` (lane D) in code style; lane E shows commands only through the props its
  cards receive.

---

### P6-S1: Other providers probe (lane 0, first)

Measurements first: the room in 0.8.0's first chunk and the planned chunks (M1), the protocol
library's size and whether it bounds its input (M2), the binary growth of `peroun-agents` (M3).
Then: each table program installed into `/tmp` and run with its home and data folders under
`/tmp/peroun-p6/<row>`, its licence read and its `initialize` and `session/new` answers recorded
with no prompt (E1); `.cmd` shims on the Windows runner (E2); the
tool card with mapped inputs in the test DOM (E3); a replay of 10,000 updates through the sidecar
and the host (E4); agent process trees on stop (E5); a sidecar crash with agents running (E6);
5,000 listed rows in the sidebar's query (E7); the real-app rows to P2-T16 (E8); the login
environment's capture (E9). Done:
`docs/spikes/s8-acp-probe.md`, `fixtures/acp/**` with `README.md` and the fake agent, and the
rulings applied to the spec, this plan and the tasks.

### P6-T02: Interfaces and room (lane 0, after P6-S1)

Every type, constant, line, stub, method route, command registration, slot and placeholder view,
including the cross-lane stubs; `acp/limits.ts`, `acp/processes.ts` and `acp/decode-common.ts` real;
the `peroun-agents` skeleton; `find_program` in `peroun-paths`; `SessionRow`'s new fields; the
host's pid list; chunk names and budgets; ADR 0016 placeholder; the room move M1 names (`PlanCard`
and `HooksItem` lazy).
**Tests:** `initialize_names_both_backends`, `new_methods_are_routed`,
`acp_start_needs_an_absolute_program`, `default_start_still_needs_its_path`,
`new_methods_answer_not_available_yet`, `close_all_says_quitting`,
`process_reports_become_notifications`, `limits_match_the_spec`, `slots_are_shared_and_capped`,
`common_decoders_cap_their_fields`, `strings_are_cut_at_character_boundaries`,
`control_characters_are_removed`, `agent_wrappers_invoke_their_commands`, `new_slots_are_lazy`,
`initial_api_holds_five_agent_wrappers`, `agent_types_serialise_in_camel_case`,
`new_commands_answer_not_available`, `agent_process_pids_are_recorded`,
`find_program_looks_in_order`, `agents_crate_smoke`, `file_rows_carry_their_agent`,
`list_filters_by_agent`, `listed_transcripts_answer_listed_session`, `indexer_is_a_session_source`,
`plain_local_folders`, `default_agent_gets_loader_variables_back`, `secrets_are_masked`,
`agent_env_restores_loader_variables`, `rust_limits_match_the_spec`,
`loader_variables_are_moved`, `login_shell_debug_shows_names_only`.

### P6-T03: Agent connection (lane A)

Starting the program (process group, Windows rule, environment), the bounded byte reader, the
JSON-RPC table with time-outs, the single writer with its limit, standard error's ring, the
version check, refusals of the agent's requests, the ordered stop; ADR 0016. **Tests:**
`reads_split_joined_and_crlf_lines`, `oversized_lines_stop_the_agent_before_they_are_kept`,
`invalid_utf8_and_non_objects_are_counted`, `a_hundred_malformed_lines_stop_the_agent`,
`unknown_response_ids_are_dropped`, `agent_requests_get_method_not_found_by_default`,
`requests_time_out`, `a_full_pipe_stops_the_agent`, `stderr_is_kept_to_its_ring`,
`stop_closes_input_then_terms_then_kills`, `the_agent_leads_its_own_group`,
`children_end_with_the_group`, `pid_is_reported`, `the_seventeenth_agent_is_refused`,
`agent_output_is_never_logged`, `version_other_than_one_is_refused`,
`initialize_declares_no_capabilities`, `spawn_failure_is_reported`,
`shell_syntax_is_refused_on_windows`, `cmd_shims_run_through_cmd_exe`,
`windows_extensions_decide_how_a_program_starts`, `system_root_falls_back`,
`taskkill_ends_the_tree`, `plain_form_shims_run`, `the_stderr_tail_is_masked`,
`agent_errors_are_cut_and_masked`, `agents_get_loader_variables_back`.

### P6-T04: Sessions and prompt turns (lane A)

`createAcpBackend`: start after `initialize`, new, load and resume with their fallback, prompts
with images and file links, every update's mapping (spec Section 4), capped decoders, tool calls
as tool cards, held prompts, the event byte rule and period budgets, interrupt and its 10 s rule,
close and quitting, the shared 16-program cap. **Tests:**
`start_answers_after_initialize`, `new_session_sends_folder_and_no_servers`,
`ready_carries_agent_and_features`, `resume_uses_load_then_resume_then_new`,
`load_replays_history_as_events`, `text_and_thoughts_stream_and_end_in_a_message`,
`tool_calls_become_tool_uses`, `diffs_become_edit_write_or_multiedit`,
`diffs_of_other_paths_are_named_in_the_title`, `too_large_diffs_show_their_path`,
`tool_updates_and_results`, `plans_replace_the_last`, `usage_and_cost`, `stop_reasons_end_the_turn`,
`unknown_updates_are_counted`, `reply_text_is_capped_per_period`,
`no_event_passes_the_byte_limit`, `period_budgets_count_what_they_hold_back`,
`control_events_pass_every_budget`, `tool_state_is_bounded_and_freed`,
`held_prompts_are_capped_in_bytes`, `tool_updates_are_capped_per_call`,
`tool_calls_are_capped_per_period`, `images_need_the_capability`, `mentions_stay_in_the_text`,
`interrupt_sends_cancel_and_ends_the_turn`, `a_stuck_cancel_ends_the_turn_and_the_agent`,
`a_crash_mid_turn_closes_the_session`, `close_uses_session_close_when_offered`,
`quit_skips_session_close_and_stops_within_3_s`, `sixteen_sessions_at_most`,
`prompts_before_ready_are_held_in_order`, `the_ending_error_carries_the_agent_output`,
`field_caps_hold_at_n_and_n_plus_one`.

### P6-T05: Permissions, modes, options and sign-in (lane A)

The permission bridge with option kinds, the open-request cap and cancellation; agent modes;
models through configuration options or the unstable field; other options; sign-in methods,
`authenticate` and the retry. **Tests:** `permission_requests_become_cards`,
`answers_pick_the_matching_option`, `missing_kinds_offer_only_what_is_there`,
`requests_without_options_are_cancelled`, `too_many_open_requests_are_cancelled`,
`permission_requests_pass_the_budgets`, `auth_required_passes_the_budgets`,
`requests_for_other_sessions_are_cancelled`, `interrupt_answers_open_requests_cancelled`,
`modes_become_agent_modes`, `only_listed_modes_are_sent`, `mode_updates_follow`,
`model_options_become_models`, `set_model_uses_config_option`,
`unstable_models_fall_back_to_set_model`, `other_options_and_their_answers`,
`option_lists_are_capped`, `auth_required_sends_methods`, `authenticate_then_open_again`,
`authenticate_answers_at_once`, `try_again_opens_again`, `prompts_wait_while_signing_in`,
`modes_from_a_mode_option`, `models_carry_no_effort`,
`request_and_option_caps_hold_at_n_and_n_plus_one`.

### P6-T06: Listing and describing (lane A2, after P6-T03)

`listSessions` and `describe` on short-lived processes: pages, caps, ids, dates, the time limits
and an always-stopped process. **Tests:** `lists_every_page`, `pages_and_sessions_are_capped`,
`bad_ids_and_folders_are_dropped`, `listed_titles_are_capped`, `dates_are_parsed_or_null`,
`agents_that_do_not_list_say_so`, `listing_has_a_time_limit`, `listing_shares_the_process_cap`,
`the_process_is_always_stopped`, `describe_reports_capabilities`, `describe_has_a_time_limit`.

### P6-T07: Agent table, settings and consent (lane B)

`peroun-agents`: the seven rows (by P6-S1's E1; `goose acp` moved to Plan 6b), lookup through
`find_program`, `agents.json` with its caps and atomic write, custom agents, consent per canonical
path, `resolve`; the core's commands for Settings → Agents with the file dialog and the native
confirmation. **Tests:** `rows_are_in_order_with_their_licences`, `row_ids_are_their_first_word`,
`programs_are_found_on_the_path_in_order`, `chosen_programs_replace_the_found_one`,
`settings_round_trip`, `settings_are_read_only_up_to_the_limit`, `bad_settings_are_kept_aside`,
`settings_are_written_atomically`, `custom_names_and_args_are_validated`,
`custom_agents_are_capped`, `custom_ids_are_never_reused`, `hidden_characters_are_refused`,
`consent_is_per_canonical_path`, `a_new_path_asks_again`, `forget_drops_consent`, `resolve_answers`,
`agents_list_shapes`, `add_custom_confirms_the_command_line`, `secret_arguments_are_warned`,
`the_start_dialog_shows_the_recorded_path`, `removing_a_custom_agent_forgets_its_sessions`,
`consent_names_the_command_that_runs`, `network_and_hidden_program_paths_are_refused_early`,
`chosen_programs_are_kept_in_plain_form`, `custom_programs_come_from_the_dialog`,
`cancelled_dialogs_change_nothing`, `agents_dto_shapes`.

### P6-T08: Agents in the host (lane B)

`agent_start` with `agentId` (resolve, consent, launch), `LiveSession.agentId`, the ACP resume id
pattern, the 16-session cap reported, agent mode, configuration and sign-in commands, describe, the
host's listing call, agent trees ended with the sidecar and at quit. **Tests:**
`start_with_an_agent_sends_its_launch`, `no_agent_starts_without_consent`,
`unknown_missing_or_refused_agents_say_so`, `agents_take_no_profile_or_permission_mode`,
`live_sessions_carry_their_agent`, `acp_resume_ids_use_the_protocol_pattern`,
`network_folders_are_refused`, `acp_requests_have_their_own_time_outs`,
`agent_mode_config_and_sign_in_reach_the_sidecar`, `mode_filter_applies_to_the_default_agent_only`,
`acp_history_is_capped_in_bytes`, `agent_process_notifications_are_kept_not_forwarded`,
`agent_trees_end_with_the_sidecar`, `agent_trees_end_at_quit`, `pid_guards_hold`,
`describe_needs_consent`, `listing_goes_through_the_host`, `default_agent_start_is_unchanged`,
`login_env_keeps_every_variable_but_peroun_s`, `login_env_is_all_or_nothing`,
`the_sidecar_gets_no_loader_variables`, `sidecar_spec_debug_shows_names_only`,
`setting_lengths_are_checked`.

### P6-T09: History from agents (lane C)

`SessionSource` with the file indexer and `Listed` as sources; `Store::replace_listed`; listed
rows searched by title and filtered by agent; `agents_refresh_history` after consent, on the
owner's action and after a session closes. **Tests:** `listed_is_a_session_source`,
`replace_listed_swaps_one_agents_rows`, `listed_rows_never_touch_file_rows`,
`listed_titles_are_searchable`, `untitled_rows_get_the_placeholder`,
`listed_rows_carry_agent_and_agent_session_id`, `listed_rows_are_capped`,
`listed_rows_skip_network_folders_and_bad_ids`, `clear_keeps_listed_rows`,
`a_refresh_waits_for_the_indexer`, `refresh_needs_consent`,
`refresh_of_an_agent_that_does_not_list_keeps_its_rows`, `refresh_without_an_index_says_so`,
`forgetting_removes_one_agents_rows`, `refresh_after_close`, `history_dto_shapes`.

### P6-T10: Choosing an agent (lane D)

The new session dialog's agent choice with the disabled connection, the start and restart paths
carrying `agentId`, the agent named in the tab tooltip, the status strip and the session menu,
badges in the sidebar, the lazy resume panel for listed rows, "Refresh agent sessions". **Tests:**
`dialog_lists_default_found_custom_and_missing_agents`, `missing_agents_are_disabled`,
`choice_is_remembered`, `other_agents_disable_the_connection`,
`other_agents_disable_the_permission_mode`, `start_sends_the_agent_id`, `restart_keeps_the_agent`,
`status_names_the_agent`, `tab_tooltip_names_the_agent`, `sidebar_rows_show_the_badge`,
`listed_rows_open_the_resume_panel`, `resume_starts_the_agent_with_its_session_id`,
`resume_focuses_an_open_session`, `listed_and_acp_sessions_offer_no_rename`,
`refresh_agent_sessions_from_the_menu`, `badges_are_code_text`, `listed_session_is_lazy`.

### P6-T11: Agent sessions in the chat (lane E)

The reducer's `toolUpdate`, `plan`, `agentModes`, `configOptions` and `authRequired`; the lazy plan
list, sign-in card and options menu; the composer's mode menu with the agent's modes and the model
picker with its models; actions hidden by `features`; the tool card's title fallback. **Tests:**
`tool_updates_replace_the_items_name_and_input`, `tool_card_summary_falls_back_to_the_title`,
`acp_diffs_render_in_the_diff_view`, `plans_show_entries_with_status_text`,
`plans_replace_the_last`, `sign_in_card_lists_methods`, `sign_in_and_try_again_call_the_core`,
`agent_output_opens_on_demand`, `agent_modes_fill_the_mode_menu`,
`picking_an_agent_mode_calls_the_core`, `model_picker_uses_agent_models`,
`options_menu_lists_select_and_boolean_options`, `option_changes_call_the_core`,
`features_hide_unsupported_actions`, `ready_without_features_keeps_everything`,
`agent_text_is_inert`, `agent_plan_sign_in_and_options_are_lazy`,
`chat_imports_no_lazy_wrappers`.

### P6-T12: Settings → Agents (lane D, after P6-T10)

The lazy `AgentSettings`: the default agent, the rows with found paths or hints, "Choose program…"
and "Use the default", "Check", "Forget", "Read sessions", and custom agents added, edited and
removed. **Tests:** `lists_the_default_agent_then_rows_and_custom`,
`found_paths_and_not_found_hints`, `choose_program_and_use_the_default`,
`check_shows_the_description`, `forget_drops_consent`, `add_custom_sends_name_and_args`,
`custom_args_are_validated_before_sending`, `edit_and_remove_custom`,
`read_sessions_reports_the_count`, `errors_show_inline`, `commands_are_code_text`,
`agent_settings_is_lazy`.

### P6-T13: Verification and 0.9.0 (after the lanes)

- [ ] Gates on merged `main`; the cross-lane tests (refresh consent end to end); bundle and binary
  tables against 0.8.0; the agent rows table.
- [ ] Demo scenes for an ACP turn, a plan, a permission, sign-in, options, the new session dialog,
  listed rows, Settings → Agents and an agent error; headless checks at three sizes in both
  themes; no new chunk at start; no request outside the app, on load and while interacting;
  findings fixed in one wave.
- [ ] `docs/verification/plan-6.md`; P2-T16 manual checks; `CONTEXT.md`, architecture, README.
- [ ] Changelog; version 0.9.0; push, tag `v0.9.0`, release workflow, tap, bucket, README links.

## Deferred

Plan 6b (`P6-T14`, planned): reading agents' own history files for full-text search and
transcripts; the protocol's file system and terminal client methods; elicitation; terminal
sign-in and logging out; Peroun's MCP servers passed to agents; more folders per session; titles
from the agent; deleting agents' sessions; subagent sessions and compaction notices as their own
items; any table row the spec's Section 10 rule stopped. A chat with a model through no agent
program is not planned (spec Decision 7).
