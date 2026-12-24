# Plugins and MCP manager Implementation Plan (Plan 3)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status lives in
> `docs/tasks/<id>-<slug>.md`. The owner approved the spec and this plan on 2026-12-24; the tasks
> carry the P3-S1 rulings.

**Goal:** One place in Peroun to see, check and change what extends the agent: plugins,
marketplaces and MCP servers, with health and live status from open sessions, released as 0.5.0.

**Architecture:** a new crate `peroun-cli` runs the agent's own `plugin` and `mcp` subcommands as
argument lists and parses their output tolerantly; the host (`app/src-tauri/src/extensions/`)
queues them as jobs, checks folders and asks for consent in the core; a second keychain helper,
`peroun-mcp-env`, keeps MCP secrets out of the agent's config; the sidecar adds MCP status,
reconnect, toggle and plugin reload for open sessions; the UI is one lazy module behind a new
activity bar item.

**Tech stack:** as before. No new runtime dependency in the UI or the crates; `nix` (already in
the lockfile) for process-group kills on Unix.

**Spec:** `docs/specs/2026-12-24-plugins-and-mcp.md` (approved, with its "Amendments from P3-S1").

## Global Constraints

- Licenses on the allowlist only; no network calls or telemetry of the app's own; agent and CLI
  text renders inertly (React text, no Markdown, no links); synthetic test data only.
- Secrets only in the OS keychain: never in a file Peroun writes, in argv, in a log, or in IPC
  from the core to the webview. MCP parsers keep names, never values.
- Tests never run the real agent against the user's configuration. The probe (P3-S1) and the
  end-to-end checks (P3-T12) use a scratch `CLAUDE_CONFIG_DIR` and a local marketplace fixture.
- Initial JS ≤ 170 KiB gzip -9, CSS ≤ 20 KiB (bundle budget gate). Plan 3 adds at most 1 KiB
  initial; the lazy `ExtensionsView` chunk ≤ 30 KiB, enforced by the gate from P3-T09 on.
- In-app and public text names no product or brand: "the agent", "the agent's command-line tool".
  Command names in internal code are fine.
- Light and dark themes in every new surface from existing colour roles; AA contrast; a shape and
  text with every status colour; WAI-ARIA tabs, switches and menus.
- macOS, Windows and Linux. Every child process is an argument list, never a shell.
- Code that makes something run (plugin install, a new or changed local-program server, a health
  command) passes a native confirmation in the core first (spec, question 3).
- Never use `git stash`; commit with explicit pathspecs; never amend; never `--no-verify`.
- Task ids never appear in code, comments or test names.

## Review Focus

1. A plugin description, server error or CLI stderr holding ANSI codes, bidi overrides or
   `<script>` text → shown as plain text, cleaned (P3-T02, P3-T06, P3-T10, P3-T11).
2. An MCP `get` output or SDK status that carries `env` values, headers or a URL with a token in
   its query → no value in any parsed struct, IPC payload, log or rendered DOM (P3-T04, P3-T06).
3. A server name, plugin id or marketplace source that starts with `-` or holds a newline → refused
   before any process starts (P3-T02).
4. A webview call to install a plugin or add a local-program server → native confirmation in the
   core; declining runs nothing (P3-T07, P3-T08).
5. A project-scope action for a folder Peroun does not know, or `..` and a symlink out of a known
   one → refused (P3-T07).
6. `mcp list` hangs or floods output → killed at its limit, the window stays responsive, the next
   check still runs (P3-T02, P3-T08).
7. The `ExtensionsView` chunk is not loaded until the activity item is used, and the initial
   budget holds (P3-T09).
8. A server added through Peroun with an env secret → the agent's config holds no value; the server
   process receives it (P3-T05, P3-T12).
9. A status detail, error line, job message or live status error that echoes a URL with user info
   or a token → redacted with `redact_detail` before it crosses IPC (P3-T04, P3-T06, P3-T07,
   P3-T08).
10. A marketplace remove → a native confirmation listing every plugin it takes, in every scope
    and folder; declining runs nothing (P3-T07, P3-T10).
11. An MCP add whose URL or arguments hold a secret → a native confirmation (only an explicit click
    adds it) before it is stored in clear; a plain query passes; the add-json JSON never appears in
    argv (P3-T02, P3-T07, P3-T08).
12. Free text cut to a length bound → redacted whole first, so no secret fragment survives the cut
    (P3-T06, P3-T07, P3-T08).

## Owner decisions

The spec's [Questions for the owner](../specs/2026-12-24-plugins-and-mcp.md#questions-for-the-owner)
carry the drafter's recommendations, all accepted. The probe's rulings (`docs/spikes/s4-cli-shapes.md`,
"Rulings") then changed several tasks and the spec's
[Amendments from P3-S1](../specs/2026-12-24-plugins-and-mcp.md#amendments-from-p3-s1); the tasks
below carry them.

## Lanes

Lanes run in parallel; tasks inside a lane run in the order listed. No two lanes edit the same
file. A dependency arrow to another lane means "wait for that task to be done", not shared files.

| Lane | Tasks | Files owned (only this lane edits them) |
| --- | --- | --- |
| 0 Probe | P3-S1 | `docs/spikes/s4-cli-shapes.md`, `fixtures/cli/**`, `spike/p3/**` (ignored); with the rulings, amendments to the spec, this plan and P3-T02 to P3-T12 (done before any of them started) |
| A CLI core | P3-T02 | `crates/peroun-cli/{Cargo.toml,src/lib.rs,src/command.rs,src/run.rs,src/text.rs,src/bin/cli_fake.rs}`, `crates/peroun-cli/tests/{command,run,text}.rs`, `app/src-tauri/Cargo.toml`, `Cargo.lock` |
| B Plugin parsing | P3-T03 (after P3-T02) | `crates/peroun-cli/src/{plugins,marketplaces}.rs`, `crates/peroun-cli/tests/{plugins,marketplaces}.rs` |
| C MCP parsing | P3-T04 (after P3-T02) | `crates/peroun-cli/src/mcp.rs`, `crates/peroun-cli/tests/mcp.rs` |
| D Keychain | P3-T05 (after P3-T02) | `crates/peroun-secrets/**`, `crates/peroun-cli/src/mcp_spec.rs`, `crates/peroun-cli/tests/mcp_spec.rs`, `xtask/src/bundle.rs`, `xtask/tests/bundle_helpers.rs`, `app/src-tauri/tauri.release.conf.json`, `docs/adr/0012-*.md`, `docs/adr/README.md` |
| E Live status | P3-T06 | `sidecar/src/**`, `sidecar/tests/{mcp-live,reload-plugins}.test.ts`, `app/ui/src/agent-types.ts`, `app/src-tauri/src/agent/{host.rs,mod.rs}`, `app/src-tauri/src/ipc.rs`, `app/src-tauri/tests/agent_mcp.rs`, `app/src-tauri/tests/fake-sidecar.mjs` (its commands are registered in `lib.rs` by P3-T08) |
| F Host | P3-T07 → P3-T08 | `app/src-tauri/src/extensions/**`, `app/src-tauri/src/{lib.rs,pty.rs,state.rs}`, `app/src-tauri/tests/ext_*.rs` |
| G UI shell | P3-T09 (after P3-T06) | `app/ui/src/workspace/{ActivityBar.tsx,Shell.tsx,Workspace.tsx,store.ts,TabStrip.tsx,ExtensionsSlot.tsx,mcpProblems.ts}`, `app/ui/src/ui/icons.tsx`, `app/ui/src/api.ts`, `app/ui/src/extensions/{ExtensionsView.tsx,api.ts,icons.tsx,extensions.css}`, `app/ui/src/extensions/parts/**`, the three placeholder panel files until handed to H and I, `app/ui/tests/extensions/shell/**`, `xtask/src/{budget,check}.rs`, `xtask/tests/budget_lazy.rs` |
| H Plugins UI | P3-T10 (after P3-T09) | `app/ui/src/extensions/plugins/**`, `app/ui/src/extensions/marketplaces/**`, `app/ui/tests/extensions/plugins/**` |
| I MCP UI | P3-T11 (after P3-T09) | `app/ui/src/extensions/mcp/**`, `app/ui/tests/extensions/mcp/**` |
| J Verify | P3-T12 (last) | `app/ui/src/demo/**`, `app/src-tauri/tests/e2e_extensions.rs`, `docs/verification/plan-3.md`, `changelog.d/**`, version files, `CONTEXT.md`, `docs/architecture.md`, `README.md` |

Order: P3-S1 first. Then A. Then B, C and D in parallel; E once C is done (its host redacts live
errors with P3-T04's `redact_detail`), and G once E is done. F starts when B and C are done (P3-T07
redacts with P3-T04) and needs D and E for P3-T08. H and I start when G is done, in parallel. J is
last.

P3-T09 edits `Workspace.tsx`, `store.ts` and `TabStrip.tsx`, which P2-T41 (drag tabs) also edits;
it waits for P2-T41.

---

### P3-S1: Agent CLI output shapes

Record, against a scratch config folder, the exact output, exit codes and behaviour of every
command Plan 3 drives; write synthetic fixtures with the same shapes and the expected parse results;
amend the "Shapes" sections of the parser and host tasks. See the task file for the checklist.

### P3-T02: The peroun-cli crate and runner

**Files:** lane A. **Behaviour:** typed commands render exact argument lists; ids, names and sources
are validated before anything runs; the runner starts the agent CLI with no shell, stdin closed or
fed the given bytes (the add-json JSON), the environment scrubbed, a time limit and an output limit;
a cleaner strips ANSI, control and bidi characters. **Tests:** `plugin_list_args`,
`install_args_carry_scope`, `enable_without_scope_has_no_scope_flag`, `json_forms_used`,
`marketplace_update_all_and_one`, `mcp_add_json_args`, `mcp_add_json_refuses_env_and_headers`,
`plugin_id_validation`, `name_validation`, `source_validation`, `access_and_timeouts`,
`spec_sets_traffic_color_and_term`, `spec_removes_nested_markers`, `run_passes_args_cwd_and_env`,
`removed_variable_absent_in_child`, `stdin_is_closed`, `stdin_bytes_are_passed`,
`nonzero_exit_returns_output`, `timeout_kills_and_reports`, `stdout_over_limit_is_too_large`,
`stderr_truncated_at_limit`, `missing_program_is_not_found`, `stderr_is_cleaned`,
`first_error_line_bounded`, `strips_ansi_csi_and_osc`, `strips_controls_keeps_newline_tab`,
`strips_bidi_and_zero_width`, `crlf_normalised`, `truncates_at_char_boundary_with_ellipsis`,
`clean_line_collapses_whitespace`.

### P3-T03: Plugin and marketplace parsing

**Files:** lane B. **Behaviour:** tolerant parsers for `plugin list --json [--available]`, `plugin
details` and `plugin marketplace list --json` (the text form as a fallback); unknown fields ignored,
wrong types dropped, items without an id dropped and counted; every string cleaned and bounded.
**Tests:** `installed_fixture_parses`, `mcp_config_never_kept`, `available_fixture_parses`,
`unknown_fields_ignored`, `wrong_types_drop_the_field`, `items_without_id_counted`,
`scope_values_mapped`, `strings_cleaned_and_bounded`, `top_level_shapes_accepted`,
`not_json_is_an_error`, `details_fixture_parses`, `details_without_cost`, `never_panics_on_noise`,
`marketplace_fixture_parses`, `marketplace_json_source_kinds`, `marketplace_source_kinds`,
`marketplace_garbage_lines_skipped`, `never_panics_on_noise`.

### P3-T04: MCP parsing and redaction

**Files:** lane C. **Behaviour:** tolerant parsers for `mcp list` and `mcp get`; status words
mapped; values of environment variables and headers never kept; URLs and arguments redacted;
Peroun's own wrapper recognised. **Tests:** `list_fixture_parses`, `wrapper_hidden_in_list`,
`status_words_mapped`, `failed_wins_over_connected`, `transport_from_suffix`,
`list_ignores_banner_and_blank_lines`, `list_redaction_fixture`, `redact_detail_masks_free_text`,
`detail_bracketed_urls_redacted`, `detail_words_redacted`, `args_value_with_spaces_masked`,
`unbalanced_quotes_without_flag_masked`, `args_unbalanced_quotes_masked`,
`get_stdio_fixture_parses`, `get_http_fixture_parses`, `values_never_kept`,
`redact_url_hides_userinfo_query_fragment`, `redact_args_masks_secret_flags`,
`redact_args_masks_token_shapes`, `redact_args_masks_connection_strings`,
`redact_args_masks_header_values`, `redact_args_flag_with_equals_masks_following`,
`wrapper_recognised`, `holds_secret_only_for_masked_secrets`, `crlf_tolerated`,
`never_panics_on_noise`.

### P3-T05: MCP secrets in the keychain

**Files:** lane D. **Behaviour:** one keychain entry per server; `peroun-mcp-env run` and `headers`;
`add_json` builds the agent's server JSON with no values; the release bundle ships the helper; ADR
0012. **Tests:** `entry_round_trip`, `entry_ids_are_unique_and_valid`, `debug_shows_names_only`,
`run_passes_saved_env`, `run_missing_entry_fails_without_values`, `run_forwards_exit_code`,
`headers_prints_json`, `headers_missing_entry_fails`, `stdio_without_env_is_plain`,
`stdio_with_env_uses_wrapper`, `http_with_headers_uses_helper`, `json_never_holds_values`,
`spec_validation`, `paste_json_split`, `bundle_stages_mcp_helper`.

### P3-T06: Live MCP status and plugin reload in open sessions

**Files:** lane E. **Behaviour:** sidecar methods `session/mcpStatus`, `session/mcpReconnect`,
`session/mcpToggle`, `session/reloadPlugins` with results as RPC answers (no new event kinds);
server configuration never forwarded; host commands `agent_mcp_status`, `agent_mcp_reconnect`,
`agent_mcp_toggle`, `agent_reload_plugins`. **Tests:** sidecar `status_rows_mapped`,
`config_never_forwarded`, `unknown_status_is_unknown`, `error_cleaned_and_bounded`,
`reconnect_and_toggle_call_sdk`, `missing_sdk_method_reports_error`, `reload_holds_on_cache_impact`,
`reload_force_skips_hold`, `reload_busy_reports_busy`; host `mcp_commands_forward_to_sidecar`,
`invalid_server_name_refused`, `error_redacted`, `error_redacted_before_cut`.

### P3-T07: Host commands for plugins and marketplaces

**Files:** lane F. **Behaviour:** Tauri commands that return job ids; `ext-job` and `ext-changed`
events; one writer, up to four readers; folder checks; native consent before an install; fixed error
phrases; titled terminals for "install in a terminal" and a plain agent terminal. **Tests:**
`job_events_in_order`, `writes_run_one_at_a_time`, `reads_run_beside_a_write`,
`errors_use_fixed_phrases`, `stderr_line_cleaned_in_error`, `changed_event_after_write`,
`user_scope_runs_in_home`, `project_scope_needs_known_folder`, `folder_outside_known_refused`,
`symlink_out_of_known_refused`, `folders_listed_canonical_and_deduped`,
`plugins_list_runs_list_json`, `plugins_filtered_by_folder`, `update_passes_row_scope`,
`action_message_from_json_line`, `error_and_message_redacted`, `error_redacted_before_cut`,
`turn_off_for_me_disables_project_plugin_locally`, `enable_unknown_plugin_refused`,
`enable_checked_by_relisting`, `marketplace_remove_lists_every_scope`,
`declined_marketplace_remove_runs_nothing`, `available_adds_flag`,
`spec_env_has_extra_and_traffic_flag`, `install_asks_consent_first`,
`declined_install_runs_nothing`, `needs_terminal_install_detected`,
`marketplace_add_validates_source`, `plugin_id_validated_before_queue`,
`install_terminal_spec_args_and_title`, `agent_terminal_spec_has_no_args`, `pty_info_has_title`.

### P3-T08: Host commands for MCP, health and sign-in

**Files:** lane F. **Behaviour:** MCP list (coalesced), get, add from the form or pasted JSON with
values saved to the keychain first and deleted again on failure, remove with its entry; open
sessions in a folder (`ext_sessions_in_folder`); health interval only while the tab is watched;
health commands picked by a dialog the core opens; the sign-in terminal; registers the commands of
P3-T06. **Tests:** `mcp_list_coalesced`, `add_saves_secret_then_adds_json`,
`add_secret_url_needs_consent`, `add_secret_args_need_consent`, `add_plain_query_needs_no_consent`,
`add_error_redacted`, `add_failure_deletes_entry`, `get_lists_keychain_names_for_wrapper`,
`get_marks_web_server_from_record`, `remove_deletes_entry`, `remove_web_server_uses_record`,
`remove_user_server_with_folder_selected`, `remove_without_record_reports_and_keeps`,
`sessions_in_folder_canonical`, `stdio_add_asks_consent`, `http_add_needs_no_consent`,
`paste_json_adds_like_the_form`, `values_never_in_job_events`, `interval_runs_only_while_watched`,
`no_check_without_consent`, `unsupported_interval_refused`, `health_command_runs_with_limit`,
`health_line_redacted_before_cut`, `health_program_from_core_dialog`,
`health_settings_file_mode_and_shape`, `login_spec_args_and_title`.

### P3-T09: Manager entry, lazy chunk and shared parts

**Files:** lane G. **Behaviour:** activity item "Plugins and MCP" with problem marker; the lazy
`ExtensionsView` with folder selector and tabs; shared parts (row, status shape, switch, actions
menu, details frame, job toasts); typed `api.ts`; terminal tabs with titles; the lazy chunk budget.
**Tests:** `activity_item_named_and_toggles_view`, `view_loads_lazily`, `problem_marker_counts`,
`folder_selector_lists_known_folders`, `tabs_follow_aria_pattern`, `status_shape_has_text`,
`switch_is_a_switch`, `actions_menu_keyboard`, `details_moves_focus_and_back`,
`job_toast_announces_result`, `terminal_tab_shows_title`, budget `lazy_chunk_budget_enforced`,
`missing_lazy_chunk_fails`, `initial_lazy_chunk_fails`.

### P3-T10: Plugins and marketplaces panels

**Files:** lane H. **Behaviour:** installed and available lists, install scopes, switch, update,
uninstall (with "turn off for me"), details with context cost, reload open sessions, install in a
terminal; marketplaces list, add, update, remove with the list of plugins it takes along. **Tests:**
`installed_rows_show_state_scope_and_version`, `managed_rows_locked`, `switch_enables_and_disables`,
`install_menu_scopes_follow_folder`, `uninstall_project_plugin_offers_turn_off`,
`details_show_cost_and_components`, `cost_absent_says_after_install`, `reload_offer_after_change`,
`held_reload_asks_again`, `needs_terminal_offers_terminal`, `available_loads_only_on_request`,
`available_list_searchable`, `text_rendered_inert`, `marketplace_add_form`,
`marketplace_remove_asks_in_the_core`.

### P3-T11: MCP servers panel

**Files:** lane I. **Behaviour:** server list with badges, merged live status, details with redacted
values, per-session reconnect and "Turn off in this folder", add form and pasted JSON, remove, sign
in, health interval and health command. **Tests:** `rows_show_status_text_and_scope`,
`live_status_merges_with_check`, `plugin_and_managed_servers_read_only`, `check_now_runs_check`,
`interval_setting_persists_and_watches`, `details_warn_before_check`, `details_never_show_values`,
`per_session_reconnect`, `turn_off_in_this_folder`, `needs_approval_row_explained`,
`no_check_until_asked`, `add_form_stdio_args_one_per_line`, `add_form_http_headers`,
`secret_fields_are_password_inputs`, `paste_json_mode`, `sign_in_opens_terminal`,
`health_command_pick_and_remove`, `untrusted_folder_explained`, `text_rendered_inert`.

### P3-T12: Verification and 0.5.0

- [ ] Gates: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`.
- [ ] End-to-end with the real CLI against a scratch config: list, install and uninstall from a
  local marketplace; add a stdio server with an env secret and an http server with a header
  secret through Peroun; the config holds no value; the servers receive them.
- [ ] Demo states and screenshots in light and dark at 1280×800 and 900×700, reviewed against the
  spec; findings fixed in one wave.
- [ ] `docs/verification/plan-3.md`; changelog fragments; `CONTEXT.md` terms; version 0.5.0.
