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
  `fixtures/acp/` by P6-S1.
- Initial JS ≤ 170 KiB gzip -9 and CSS ≤ 20 KiB (the bundle budget gate). The plan adds at most
  1.5 KiB of initial JS (0.5 KiB in P6-T02, 0.4 KiB in P6-T10, 0.6 KiB in P6-T11); as Plans 4 and 5
  ruled, the shares are guidance; the gate and the plan cap, 0.8.0's initial JS plus 1,536 B (P6-S1's
  M1), are binding. Every new view is a lazy chunk with a file in `app/ui/lazy-chunks.d/`, all added
  by P6-T02.
- No network calls or telemetry by the app. Agent programs are the owner's, started only after
  consent; nothing is downloaded. No test sends a prompt to a real agent or reaches a model: tests
  use `fixtures/acp/fake-agent.mjs`; only P6-S1 runs real programs, for `initialize` and
  `session/new`.
- Every program Peroun starts is an argument list with `shell: false`, except the Windows rule for
  `.cmd` and `.bat` (spec Section 2). A program comes from the table on the `PATH`, the core's file
  dialog or a confirmed custom agent; the webview never names one.
- Everything an agent sends is read by bounded code Peroun owns, with the exact limits of the
  spec's Limits table checked before anything grows; decoded values are Peroun's own capped
  types; only Peroun's events reach the webview.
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
6. Every string and list of the Limits table is capped in the decoders, with a test per row; a
   wrong-typed entry drops that entry only (P6-T03, P6-T04, P6-T05, P6-T06).
7. `fs/*`, `terminal/*`, `elicitation/create` and unknown requests answer "method not found";
   Peroun declares no client capability and never runs a command an agent names (P6-T03).
8. A permission is answered only with the option the owner picked; a cancelled turn answers every
   open request `cancelled`; more than 32 open requests are cancelled (P6-T05).
9. A session starts in the agent's default mode; only modes the agent listed are sent (P6-T05).
10. After `session/cancel` an agent that does not answer within 10 s is stopped and the turn ends
    (P6-T04, `a_stuck_cancel_ends_the_turn_and_the_agent`).
11. Stopping a session ends the agent's whole process group (Unix) or tree (Windows); the core ends
    every recorded agent tree when the sidecar dies and at quit; all stop within 3 s (P6-T03,
    P6-T08).
12. Listed rows of one agent never touch the default agent's rows or another agent's; ids are
    `acp:<agent>:<sessionId>`; ids outside the pattern are dropped (P6-T06, P6-T09).
13. No listing runs at start, on a timer or without consent (P6-T09, `refresh_needs_consent`).
14. The default agent's start, events and safety rules are unchanged: `agentId` absent means the
    native backend, its mode list and `drop_disallowed_mode_updates` still apply (P6-T02,
    P6-T08, `default_agent_start_is_unchanged`).
15. Agent text, tool titles, plan entries, command, mode and option names with `<script>`,
    `<img>`, ANSI and U+202E render as text with visible marks (P6-T11, P6-T12).
16. None of the new chunks loads at start; initial JS ends within 1,536 B over 0.8.0 (P6-T02,
    P6-T11, P6-T13).
17. No test reaches a real agent or a model: the sidecar tests run `fixtures/acp/fake-agent.mjs`
    only (every lane).

## Owner decisions

The owner set the scope (`docs/tasks/P6-T01-other-providers.md` and the original design) and
delegated every other call on 2026-12-26. The spec's
[Decisions](../specs/2026-12-28-other-providers.md#decisions) record each as decision — why —
cost if wrong, with the licence of each agent row. P6-S1's rulings amend the spec, this plan and
the task files before the lanes start.

## Lanes

The lanes run in parallel worktrees after P6-T02, except lane A2, which starts when P6-T03 has
merged (its listing drives the real connection). No two lanes edit the same file; tasks within a
lane run in the order listed, and `depends_on` records that order.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| 0 — probe and interfaces | P6-S1 → P6-T02 | `docs/spikes/s8-acp-probe.md`, `fixtures/acp/**`, `spike/p6/**` (ignored); then the files P6-T02 lists |
| A — the protocol client | P6-T03 → P6-T04 → P6-T05 | `sidecar/src/acp/{connection,limits,windows,decode,map,backend,requests,options,signin}.ts`, `docs/adr/0016-agent-programs.md`; tests: new `sidecar/tests/acp-{connection,windows,sessions,turns,requests,options}.test.ts` |
| A2 — listing (after P6-T03) | P6-T06 | `sidecar/src/acp/list.ts`; tests: new `sidecar/tests/acp-list.test.ts` |
| B — table and host | P6-T07 → P6-T08 | `crates/peroun-agents/src/{table,rows,settings,custom,resolve}.rs`, `crates/peroun-agents/tests/**`, `app/src-tauri/src/agents/{settings,consent}.rs`, `app/src-tauri/src/agent/{host,commands,acp}.rs`, the `agent_start` function in `app/src-tauri/src/ipc.rs`; tests: new `app/src-tauri/tests/{agents_settings,agent_acp_host}.rs` |
| C — history | P6-T09 | `crates/peroun-index/src/{source,store}.rs`, `app/src-tauri/src/agents/history.rs`; tests: new `crates/peroun-index/tests/listed.rs`, `app/src-tauri/tests/agents_history.rs` |
| D — choosing and settings | P6-T10 → P6-T12 | `app/ui/src/workspace/{NewSessionDialog,TabStrip,Workspace}.tsx` (Workspace: the start and restart paths), `app/ui/src/workspace/useFocusedStatus.ts`, `app/ui/src/{StatusBar,SessionSidebar}.tsx`, `app/ui/src/workspace/session-menu/**`, `app/ui/src/agents/{ListedSession,AgentSettings,AgentBadge}.tsx`, `app/ui/src/agents/agents.css`; tests: new `app/ui/tests/{agents-choice,agent-settings}/**` |
| E — the chat | P6-T11 | `app/ui/src/chat/{reducer,modes,modeCycle}.ts`, `app/ui/src/chat/{ChatView,MessageList,Composer,MessageActions,ContextBar,TasksSlot,ToolCard}.tsx`, `app/ui/src/agents/{AgentPlan,SignInCard,AgentOptions}.tsx`, `app/ui/src/agents/chat.css`; tests: new `app/ui/tests/agents-chat/**` |
| — (after the lanes) | P6-T13 | `app/ui/src/demo/**`, `app/ui/tests/demo/**`, `docs/verification/plan-6.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`, `README.md`, `CHANGELOG.md`, `changelog.d/**`, version files, `docs/tasks/**` front matter |

Each feature task also adds its own `changelog.d/<name>.<kind>.md`; the names differ.

Order: P6-S1 starts on `main` after 0.8.0 (P5-T19); P6-T02 after P6-S1. Then lanes A, B, C, D and
E start at once; no one of them waits for another. Lane A2 starts when P6-T03 has merged into the
integration branch. Each lane merges after its own final `cargo xtask check` on a rebase onto
`main`. P6-T13 starts after all lanes have merged.

Frozen after P6-T02: `sidecar/src/{protocol,backend,server,main,mock-backend}.ts`,
`sidecar/src/acp/types.ts`, `sidecar/package.json`, `fixtures/acp/**`, `app/ui/src/api.ts`,
`app/ui/src/agent-types.ts`, `app/ui/src/agents/agentsApi.ts`,
`app/ui/src/agents/{AgentSettingsSlot,AgentPlanSlot,SignInSlot,AgentOptionsSlot,ListedSessionSlot}.tsx`,
`app/ui/src/workspace/SettingsView.tsx`, `app/ui/vite.config.ts`, `app/ui/tests/helpers/**`,
`app/src-tauri/src/lib.rs`, `app/src-tauri/src/agents/{mod,types}.rs`,
`app/src-tauri/src/agent/mod.rs`, `app/src-tauri/src/commands.rs`,
`crates/peroun-agents/src/lib.rs`, `crates/peroun-index/src/lib.rs`,
`crates/peroun-paths/src/lib.rs`, `crates/peroun-lsp/src/table.rs`, every `Cargo.toml`,
`Cargo.lock`, `app/ui/package.json`, `package-lock.json`, `deny.toml`, `typos.toml`,
`THIRD_PARTY_NOTICES.md`, `docs/adr/README.md` and every lazy-chunk budget file. A lane that needs
a change there reports it, and the orchestrator makes it on `main` and rebases the lanes.

Cross-lane facts that hold without shared files:

- Every new sidecar method and IPC command exists from P6-T02, answering "Not available yet" until
  its lane replaces the stub; `server.ts` routes the new methods to the optional `AgentSession`
  methods and to `acp/list.ts`'s two functions, so lane A never edits it. UI lanes test against
  mocks of `agents/agentsApi.ts` and `api.ts`, so no UI task waits for the core or the sidecar.
- `sidecar/src/acp/types.ts` holds every capped type the decoders produce and every limit of the
  spec's Limits table as a named constant (`MAX_MESSAGE_BYTES` = 8,388,608 and the rest); lanes A
  and A2 import them, never restate a number.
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
- The host records `agentProcess` pids from P6-T02 (`AgentHost::agent_pids`), so lane B's tests of
  ending them and lane A's emitter meet at one event shape.
- The fake agent `fixtures/acp/fake-agent.mjs` and its scenarios are read-only for every lane; a
  scenario key a lane needs and the agent lacks is reported, and the orchestrator adds it on
  `main`.
- Lazy views import their wrappers from `agents/agentsApi.ts`, never new ones from `api.ts`, so the
  first chunk grows only by what P6-T02, P6-T10 and P6-T11 add.
- UI text for agents comes from `AgentInfo.name` and `AgentInfo.command`, shown through
  `agents/AgentBadge.tsx` (lane D) in code style; lane E shows commands only through the props its
  cards receive.

---

### P6-S1: Other providers probe (lane 0, first)

Measurements first: the room in 0.8.0's first chunk and the planned chunks (M1), the protocol
library's size and whether it bounds its input (M2), the binary growth of `peroun-agents` (M3).
Then: each table program installed into `/tmp`, its licence read and its `initialize` and
`session/new` answers recorded with no prompt (E1); `.cmd` shims on the Windows runner (E2); the
tool card with mapped inputs in the test DOM (E3); a replay of 10,000 updates through the sidecar
and the host (E4); agent process trees on stop (E5); a sidecar crash with agents running (E6);
5,000 listed rows in the sidebar's query (E7); the real-app rows to P2-T16 (E8). Done:
`docs/spikes/s8-acp-probe.md`, `fixtures/acp/**` with `README.md` and the fake agent, and the
rulings applied to the spec, this plan and the tasks.

### P6-T02: Interfaces and room (lane 0, after P6-S1)

Every type, constant, stub, method route, command registration, slot and placeholder view; the
`peroun-agents` skeleton; `find_program` in `peroun-paths`; `SessionRow`'s new fields; the host's
pid list; chunk names and budgets; ADR 0016 placeholder; the room move if M1 needs one. **Tests:**
`initialize_names_both_backends`, `new_methods_are_routed`, `acp_start_needs_an_absolute_program`,
`default_start_still_needs_its_path`, `new_methods_answer_not_available_yet`,
`limits_match_the_spec`, `agent_wrappers_invoke_their_commands`, `new_slots_are_lazy`,
`initial_api_holds_one_agent_wrapper`, `agent_types_serialise_in_camel_case`,
`new_commands_answer_not_available`, `find_program_looks_in_order`, `agents_crate_smoke`,
`file_rows_carry_their_agent`, `list_filters_by_agent`,
`listed_transcripts_answer_listed_session`, `agent_process_pids_are_recorded`.

### P6-T03: Agent connection (lane A)

Starting the program (process group, Windows rule, environment), the bounded byte reader, the
JSON-RPC table with time-outs, the single writer with its limit, standard error's ring, the
version check, refusals of the agent's requests, the ordered stop; ADR 0016. **Tests:**
`reads_split_joined_and_crlf_lines`, `oversized_lines_stop_the_agent_before_they_are_kept`,
`invalid_utf8_and_non_objects_are_counted`, `a_hundred_malformed_lines_stop_the_agent`,
`unknown_response_ids_are_dropped`, `agent_requests_get_method_not_found_by_default`,
`requests_time_out`, `a_full_pipe_stops_the_agent`, `stderr_is_kept_to_its_ring`,
`stop_closes_input_then_terms_then_kills`, `the_agent_leads_its_own_group`,
`children_end_with_the_group`, `pid_is_reported`, `version_other_than_one_is_refused`,
`initialize_declares_no_capabilities`, `spawn_failure_is_reported`,
`strings_are_cut_at_character_boundaries`, `control_characters_are_removed`,
`shell_syntax_is_refused_on_windows`, `cmd_shims_run_through_cmd_exe`, `taskkill_ends_the_tree`.

### P6-T04: Sessions and prompt turns (lane A)

`createAcpBackend`: start after `initialize`, new, load and resume with their fallback, prompts
with images and file links, every update's mapping (spec Section 4), capped decoders, tool calls
as tool cards, interrupt and its 10 s rule, close, the 16-session cap. **Tests:**
`start_answers_after_initialize`, `new_session_sends_folder_and_no_servers`,
`ready_carries_agent_and_features`, `resume_uses_load_then_resume_then_new`,
`load_replays_history_as_events`, `text_and_thoughts_stream_and_end_in_a_message`,
`tool_calls_become_tool_uses`, `diffs_become_edit_write_or_multiedit`,
`too_large_diffs_show_their_path`, `tool_updates_and_results`, `tool_results_are_capped`,
`plans_replace_the_last`, `commands_are_capped`, `usage_and_cost`, `stop_reasons_end_the_turn`,
`unknown_updates_are_counted`, `reply_text_is_capped_per_turn`, `tool_calls_are_capped_per_turn`,
`images_need_the_capability`, `mentions_stay_in_the_text`,
`interrupt_sends_cancel_and_ends_the_turn`, `a_stuck_cancel_ends_the_turn_and_the_agent`,
`a_crash_mid_turn_closes_the_session`, `close_uses_session_close_when_offered`,
`sixteen_sessions_at_most`, `notices_are_capped`.

### P6-T05: Permissions, modes, options and sign-in (lane A)

The permission bridge with option kinds, the open-request cap and cancellation; agent modes;
models through configuration options or the unstable field; other options; sign-in methods,
`authenticate` and the retry. **Tests:** `permission_requests_become_cards`,
`answers_pick_the_matching_option`, `missing_kinds_offer_only_what_is_there`,
`requests_without_options_are_cancelled`, `too_many_open_requests_are_cancelled`,
`requests_for_other_sessions_are_cancelled`, `interrupt_answers_open_requests_cancelled`,
`modes_become_agent_modes`, `only_listed_modes_are_sent`, `mode_updates_follow`,
`model_options_become_models`, `set_model_uses_config_option`,
`unstable_models_fall_back_to_set_model`, `other_options_and_their_answers`,
`option_lists_are_capped`, `auth_required_sends_methods`, `authenticate_then_open_again`,
`try_again_opens_again`, `prompts_wait_while_signing_in`.

### P6-T06: Listing and describing (lane A2, after P6-T03)

`listSessions` and `describe` on short-lived processes: pages, caps, ids, dates, the time limits
and an always-stopped process. **Tests:** `lists_every_page`, `pages_and_sessions_are_capped`,
`bad_ids_and_folders_are_dropped`, `dates_are_parsed_or_null`,
`agents_that_do_not_list_say_so`, `listing_has_a_time_limit`, `the_process_is_always_stopped`,
`describe_reports_capabilities`, `describe_has_a_time_limit`.

### P6-T07: Agent table, settings and consent (lane B)

`peroun-agents`: the eight rows (by P6-S1's E1), lookup through `find_program`, `agents.json` with
its caps and atomic write, custom agents, consent per canonical path, `resolve`; the core's
commands for Settings → Agents with the file dialog and the native confirmation. **Tests:**
`rows_are_in_order_with_their_licences`, `row_ids_are_their_first_word`,
`programs_are_found_on_the_path_in_order`, `chosen_programs_replace_the_found_one`,
`settings_round_trip`, `settings_are_read_only_up_to_the_limit`, `bad_settings_are_kept_aside`,
`settings_are_written_atomically`, `custom_names_and_args_are_validated`,
`custom_agents_are_capped`, `consent_is_per_canonical_path`, `a_new_path_asks_again`,
`forget_drops_consent`, `resolve_answers`, `agents_list_shapes`,
`add_custom_confirms_the_command_line`, `custom_programs_come_from_the_dialog`,
`cancelled_dialogs_change_nothing`, `agents_dto_shapes`.

### P6-T08: Agents in the host (lane B)

`agent_start` with `agentId` (resolve, consent, launch), `LiveSession.agentId`, the ACP resume id
pattern, the 16-session cap reported, agent mode, configuration and sign-in commands, describe, the
host's listing call, agent trees ended with the sidecar and at quit. **Tests:**
`start_with_an_agent_sends_its_launch`, `no_agent_starts_without_consent`,
`unknown_or_missing_agents_say_so`, `live_sessions_carry_their_agent`,
`acp_resume_ids_use_the_protocol_pattern`, `agent_mode_config_and_sign_in_reach_the_sidecar`,
`agent_process_events_are_kept_not_forwarded`, `agent_trees_end_with_the_sidecar`,
`agent_trees_end_at_quit`, `describe_needs_consent`, `listing_goes_through_the_host`,
`default_agent_start_is_unchanged`.

### P6-T09: History from agents (lane C)

`SessionSource` with the file indexer and `Listed` as sources; `Store::replace_listed`; listed
rows searched by title and filtered by agent; `agents_refresh_history` after consent, on the
owner's action and after a session closes. **Tests:** `indexer_is_a_session_source`,
`listed_is_a_session_source`, `replace_listed_swaps_one_agents_rows`,
`listed_rows_never_touch_file_rows`, `listed_titles_are_searchable`,
`untitled_rows_get_the_placeholder`, `listed_rows_carry_agent_and_agent_session_id`,
`listed_rows_are_capped`, `refresh_needs_consent`,
`refresh_of_an_agent_that_does_not_list_keeps_its_rows`, `refresh_after_close`,
`history_dto_shapes`.

### P6-T10: Choosing an agent (lane D)

The new session dialog's agent choice with the disabled connection, the start and restart paths
carrying `agentId`, the agent named in the tab tooltip, the status strip and the session menu,
badges in the sidebar, the lazy resume panel for listed rows, "Refresh agent sessions". **Tests:**
`dialog_lists_default_found_custom_and_missing_agents`, `missing_agents_are_disabled`,
`choice_is_remembered`, `other_agents_disable_the_connection`, `start_sends_the_agent_id`,
`restart_keeps_the_agent`, `status_names_the_agent`, `tab_tooltip_names_the_agent`,
`sidebar_rows_show_the_badge`, `listed_rows_open_the_resume_panel`,
`resume_starts_the_agent_with_its_session_id`, `refresh_agent_sessions_from_the_menu`,
`badges_are_code_text`, `listed_session_is_lazy`.

### P6-T11: Agent sessions in the chat (lane E)

The reducer's `toolUpdate`, `plan`, `agentModes`, `configOptions` and `authRequired`; the lazy plan
list, sign-in card and options menu; the composer's mode menu with the agent's modes and the model
picker with its models; actions hidden by `features`; the tool card's title fallback. **Tests:**
`tool_updates_replace_the_items_name_and_input`, `tool_card_summary_falls_back_to_the_title`,
`acp_diffs_render_in_the_diff_view`, `plans_show_entries_with_status_text`,
`plans_replace_the_last`, `sign_in_card_lists_methods`, `sign_in_and_try_again_call_the_core`,
`agent_modes_fill_the_mode_menu`, `picking_an_agent_mode_calls_the_core`,
`model_picker_uses_agent_models`, `options_menu_lists_select_and_boolean_options`,
`option_changes_call_the_core`, `features_hide_unsupported_actions`,
`ready_without_features_keeps_everything`, `agent_text_is_inert`,
`agent_plan_sign_in_and_options_are_lazy`.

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

- [ ] Gates on merged `main`; bundle and binary tables against 0.8.0; the agent rows table.
- [ ] Demo scenes for an ACP turn, a plan, a permission, sign-in, options, the new session dialog,
  listed rows and Settings → Agents; headless checks at three sizes in both themes; no new chunk
  at start; no request outside the app; findings fixed in one wave.
- [ ] `docs/verification/plan-6.md`; P2-T16 manual checks; `CONTEXT.md`, architecture, README.
- [ ] Changelog; version 0.9.0; push, tag `v0.9.0`, release workflow, tap, bucket, README links.

## Deferred

Plan 6b (`P6-T14`, planned): reading agents' own history files for full-text search and
transcripts; the protocol's file system and terminal client methods; elicitation; terminal
sign-in and logging out; Peroun's MCP servers passed to agents; more folders per session; titles
from the agent; deleting agents' sessions; subagent sessions and compaction notices as their own
items; any table row the spec's Section 10 rule stopped. A chat with a model through no agent
program is not planned (spec Decision 7).
