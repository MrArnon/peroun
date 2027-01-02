---
id: P13-T02
title: "Interfaces and frozen files"
plan: plan-13-release-1-3-0
status: done
depends_on: []
test_commit: eb790557e37ed392ee353fc0d659d962a243e4df
feat_commit: 73bdb536a8031fcaee02a085fe086048d3dee0ba
---

# P13-T02: Interfaces and frozen files

Branch `lane/p13-t02` from `lane/p13-int`; merged before any lane starts. It adds every entry
point one lane calls in another lane's code, as a stub with the final signature, and every hunk
in a shared file the lanes need, so the lanes stay file-disjoint. Real (small) parts: the turn
observer, the activity store, the continues list, the platform helper, the key table rows, the
menu rows, the attention `since` time, the icons, the demo seed. One agent writes the interface
tests first, then the code (no blind author: the tests pin signatures and plumbing).

## Rust

- `app/src-tauri/src/activity.rs` (new, real, frozen). Reports are kept per window (DR-F-I15):
  `SessionRef { key, name, kind, state, at }` (`kind` "chat" | "terminal"; `state` "working" |
  "waiting" | "continue"; `at: Option<u64>` ms, the send time, only for `continue`; `key` the
  agent's session id when known, else the live key);
  `ActivityReport { sessions: Vec<SessionRef>, keep_awake: bool, display_sleep: bool,
  quit_guard: bool }` (camelCase; the three switches come from window storage, R1);
  `ActivityState::set(label, report)`, `reset(label)`, `union() -> ActivityReport` (sessions of
  every window; switches from the newest report; `true`, `true`, `true` before any),
  `listen(Box<dyn Fn(&ActivityReport) + Send + Sync>)`; command `activity_report(window,
  report)` keyed by the calling webview's label. `lib.rs`'s `on_window_event` calls
  `reset(label)` on `WindowEvent::Destroyed` (DR-RR-F-I7).
- `app/src-tauri/src/agent/host.rs` (real): `TurnChange { key, agent_id, agent_session_id:
  Option<String>, cwd: String, profile_id: Option<String>, from, to }`;
  `AgentHost::observe(Box<dyn Fn(&TurnChange) + Send + Sync>)`, called after every state change
  and always after the `inner` lock is released: from `apply_event` (`:1351-1389`), the callers
  of `transition_in` (`transition` `:1502`, `begin_prompt` `:1511-1532`, the reverts) and
  `on_exit` (`:1392-1421`, each session to `closed`); `AgentHost::running_count() -> u32`.
- `app/src-tauri/src/agent/host.rs` and `agent/commands.rs` (real, DR-RR-F-I2): `spec.node`
  behind a `Mutex`, read in `ensure_sidecar`; `AgentHost::set_node(&self, path) -> bool` refused
  (false) while a sidecar runs; `AgentState::set_node(&self, path) -> bool` calls it, or, when no
  host is built yet, makes the next build use `path`. Lane A only calls it.
- `app/src-tauri/src/power.rs` (stub; lane A): `trait PowerBackend: Send + Sync { fn hold(&self,
  display: bool) -> Result<(), String>; fn release(&self); fn note(&self) -> Option<String>; }`;
  `PowerState::new(backend, now: Box<dyn Fn() -> Instant + Send + Sync>, emit: Box<dyn
  Fn(&PowerView) + Send + Sync>)`, `chat_running(n)`, `activity(&ActivityReport)`, `tick()`,
  `view() -> PowerView { held, working, note }`, `release_all()`;
  `pub fn system_backend() -> Box<dyn PowerBackend>` (stub: never holds);
  `#[doc(hidden)] pub fn keep_awake_thread_alive() -> bool` (stub `false`); command
  `power_state`; `POWER_EVENT = "power://state"`.
- `app/src-tauri/src/node_check.rs` (stub; lane A): `pub fn status_of(path: Option<&Path>,
  timeout: Duration, today: (i32, u32, u32)) -> NodeStatus`; command `node_status(recheck)`.
- `crates/peroun-paths/src/node.rs` (stub; lane A) and `pub mod node;`: `NODE_MIN_MAJOR`,
  `node_dirs`, `discover`, `parse_version`, `end_of_life`, `NodeState`, `grade`, with the
  signatures P13-T03 states.
- `app/src-tauri/src/interrupted.rs` (stub; lane F): `InterruptedState::load_with(dir, now,
  write: Box<dyn Fn(&Path, &[u8]) -> io::Result<()> + Send + Sync>)` and `load(dir, now)` (the
  private-file writer); `on_turn(&TurnChange)`, `mark_quit()` (then frozen, DR-F-I17),
  `list() -> Vec<Interrupted>`, `dismiss(agent_id, folder, agent_session_id)`; commands
  `interrupted_list`, `interrupted_dismiss`.
- `app/src-tauri/src/editor/guard.rs`: `GuardState::user_quit(&self)` (sets a flag) with its
  calls from Peroun's own quit paths (the menu's Quit action and key in `menu.rs`, the main
  window's close in `on_window_event`); `GuardState::take_user_quit(&self) -> bool` (swaps it to
  false) and `GuardState::decide(&self, user_quit: bool, report: &ActivityReport) -> bool`
  (stub: today's dirty rule; lane F's body); `should_hold()` stays today's dirty-only rule, so
  `tests/editor_guard.rs` is unchanged; `on_exit_requested` and the close path call
  `decide(take_user_quit(), &activity.union())` (DR-RR-S-I3, DR-RR-F-I6, DR-C-I1).
- `app/src-tauri/src/notify.rs`: `notify_send(app, kind, title, sound: bool)`;
  `pub fn notify_with_sound(notifier, kind, title, timeout, sound: bool)` and
  `Notifier::show_with(&self, title, body, sound: bool)` defaulting to `show` (lane G fills).
- `crates/peroun-notify/src/lib.rs`: `Kind::Working` ("working"); `config/notify_hooks.rs`: a
  `UserPromptSubmit` entry reporting `working` beside `Notification` and `Stop` (DR-F-I4).
- `app/src-tauri/src/menu.rs`: rows `nextNeedsYou` ("Next Session That Needs You",
  `CmdOrCtrl+Shift+J`) and `previousNeedsYou` ("Previous Session That Needs You",
  `Cmd+Alt+Shift+J` on macOS, no accelerator elsewhere).
- `app/src-tauri/src/agents/account.rs`: command `account_sign_in_url(login_id) ->
  Option<String>` (stub `None`; lane C fills, DR-C-C1); `tab_code_with` calls
  `PtyHub::write_secret`. `SignInTabState` is not changed (its `address` exists).
- `app/src-tauri/src/pty.rs`: `PtyHub::write_secret(id, bytes)`, the stub calling `write`;
  `pub fn echo_matches(line: &[u8], written: &[u8]) -> bool` (stub `false`; lane H fills).
- `app/src-tauri/src/lib.rs`: the modules, each item a lane's tests call reachable from
  `tests/` (DR-C-I3): `pub mod activity`, `pub mod power`, `pub mod interrupted`,
  `pub mod node_check`, and `pub use` of `notify::{notify_with_sound, Notifier}` and
  `pty::{echo_matches, PtyHub}` beside today's re-exports; `account_sign_in_url` registered;
  `manage` for `ActivityState`, `PowerState`
  (`system_backend()`, the event emitter), `InterruptedState`; the observer wired to power
  (`chat_running`) and interrupted; `activity.listen` to power; the commands; `on_page_load`
  calls `activity.reset(label)`; `RunEvent::Exit` calls `mark_quit` **before**
  `agents.shutdown()`, then `release_all`; a 250 ms `tick` thread.

## UI

- `api.ts`: `activityReport(r)`, `powerState()`, `onPowerState(cb)`, `nodeStatus(recheck)`,
  `interruptedList()`, `interruptedDismiss(agentId, folder, agentSessionId)`, `notifySend(kind,
  title, sound)` (with `app/ui/src/notify.ts`'s callers passing `sound: true` until lane G),
  `accountSignInUrl(loginId)`. `agent-types.ts`: `SessionRef`, `ActivityReport`, `PowerView`,
  `NodeStatus`, `Interrupted`.
- `ui/platform.ts` (new, real): `osName(): "mac" | "windows" | "linux"`.
- `ui/icons.tsx`: `pencil` and `awake` icons in the set's style.
- `keyboard.ts`: actions `nextNeedsYou` (primary+Shift+J) and `previousNeedsYou` (macOS only,
  ⌘⌥⇧J); each `MORE` row gains an Alt flag (existing rows `false`). `terminalAttach.ts:22`
  `APP_KEY` adds both actions.
- `workspace/store.ts`: each attention entry keeps `since` (ms) when its state was set; a
  `terminalWorking(key, on)` action keeps which terminal tabs work; a tab's entry is dropped
  when the tab closes or its pty exits (DR-C-I4).
- `workspace/terminalNotify.ts` (DR-RR-F-I4, DR-RR-U-N4): its `Kind` adds `"working"`, parsed;
  a `working` event dispatches `terminalWorking(key, true)` and raises no mark and no notice; a
  `working` event with `tab: null` (another terminal) is ignored;
  `waiting` and `finished` dispatch `terminalWorking(key, false)` before today's handling.
- `workspace/continuesList.ts` (new, real, first chunk): `setContinues(list)`,
  `continues(): SessionRef[]`, `subscribeContinues(fn)`.
- Stubs, each owned by its lane afterwards: `workspace/settings13/{KeepAwakeRows,QuitGuardRow,
  DraftsRow,SoundRows}.tsx`; `workspace/NodePanel.tsx` (`NodePanel({ where, status })`);
  `workspace/interruptedMarks.tsx` (`InterruptedMark({ agentId, folder, agentSessionId, id })`);
  `workspace/draftMarks.tsx` (`DraftMark({ draftKey, id })`);
  `agents/InterruptedLine.tsx` (`InterruptedLine({ row, canResume, onResume,
  onResumeAndFill })`); `workspace/QuitDialog.tsx` (`QuitDialog({ sessions, onKeep, onQuit })`);
  `workspace/activityReport.ts` (`useActivityReport(state: WorkspaceState, names: (key:
  string) => string)`, DR-RR-F-I3); `workspace/needYouCycle.ts` (`cycle(dir: 1 | -1, entries:
  { key: string; kind: "needsYou" | "finished"; since: number }[], now: number): string | null`,
  pure); `chat/limitContinue.ts` (`registerSender(key, send: (text: string) => void): () =>
  void`); `chat/drafts.ts` (first chunk, lane G fills:
  `draftKeyOf({ agent, folder, id, liveKey? }): string | null` (`l:` only when `id` is null and
  `liveKey` is set, else `null`), `hasDraft(key)`, `subscribeDrafts(fn)`,
  `fillUnlessDraft(draftKey, text)`);
  `workspace/RowMarks.tsx` (real: renders both marks).
- Stub hunks in lane-owned files (the lane keeps the file afterwards): `StatusBar.tsx` props
  `onCycleNeedYou(dir)` and `onShowAwake()` (B; `onShowNeedYou` goes), `settingsFolds.tsx`
  `unfoldSetting(id)` (B), `workspace/edits.ts` `watchEdits(ask, askSessions)` (F), the
  `notify.ts` callers (G), `chat/Composer.tsx`'s `draftKey?: string` prop (G).
- Mounts (frozen afterwards):
  - `SettingsView.tsx`: `KeepAwakeRows`, `QuitGuardRow`, `DraftsRow` at the end of Sessions;
    `SoundRows` at the end of Notifications; `NodePanel where="settings"` first in Agents.
  - `EmptyState.tsx`: `nodeStatus(false)` first, then a lazy `NodePanel where="start"` only for
    `missing`, `tooOld` or `pastEndOfLife` (DR-F-M7, DR-U-M13).
  - `SessionSidebar.tsx` history rows and `LiveSessions.tsx` live rows: `<RowMarks>` with the
    row's ids; each mark's element id joins the row's `aria-describedby` (DR-U-I10).
  - `agents/ListedSessionSlot.tsx` and `Workspace.tsx`'s `transcript` case (above
    `TranscriptPanel`, the default agent's sessions, DR-RR-U-N1): a lazy `<InterruptedLine>`;
    in the transcript case `onResume` is `continueInChat` and `onResumeAndFill` resumes with the
    fill.
  - `Workspace.tsx`: `useActivityReport(state, names)`; the `nextNeedsYou` and
    `previousNeedsYou` cases and `onCycleNeedYou` call `cycle(dir, entries, now)` with the
    attention entries and open the returned key in its pane (or the focused pane), focusing its
    question card, else its message box, as `showNeedYou` does; `onShowAwake` opens Settings,
    calls `unfoldSetting("sessions")` and scrolls to `#keep-awake`; `resumeListed(row, paneId,
    fill?)` and the transcript resume pass the record's `profileId` (else `row.connection` when
    not "inherit") to `agentStart` and into the new live session (DR-RR-U-N6), and hand `fill`
    to `fillUnlessDraft`; each live session's `draftKey` is computed here with
    `draftKeyOf({ agent: agentId ?? "claude-code", folder: cwd, id: agentSessionId ?? resumeId,
    liveKey })` and passed through `ChatView` to `Composer` as a prop (DR-RR-U-N2);
    `watchEdits(ask, askSessions)` with a lazy `QuitDialog` mount.
  - `chat/ChatView.tsx`: a `draftKey` prop, passed on to `Composer`;
    `registerSender(key, text => ...)`
    in an effect: no turn running, it sends `{ text, attachments: [] }` at once, even with a
    paused queue; a turn running, it enqueues (R3, DR-RR-F-I1).
  - `demo/main.tsx`: after the storage clear, `peroun.settingsFolded` = `"[]"` unless the scene
    sets it; `demo/fake.ts` answers `node_status`, `power_state`, `interrupted_list` and
    `activity_report` from optional scene fields (defaults: `ok`, not held, none, accepted);
    `demo/scenes.ts` imports the three `release130*.ts` files (empty lists).
- `lazy-chunks.d/`, every budget the lanes need: `SettingsView` 7, `NodePanel` 4, `QuitDialog`
  2, `InterruptedLine` 2, `PlanLimits` 4, `limitContinue` 2 KiB; new CSS files
  ride with their chunks.
- jsdom 31's names (spec D1): the elements the 11 name tests read (`settings/hidden-*`,
  `sidebar-groups/*`, `p10-composer/slash`, `p9-open-with/links`, `demo/manager-scenes`,
  `p11-sessions/settings*`) get an `aria-label` equal to today's browser name, for example
  `SettingsView.tsx:319` `aria-label={`Show ${groupLabel(key)}`}`; the report lists each.

## Tests

`app/src-tauri/tests/interfaces_13.rs`:

- `a_prompt_started_turn_is_observed`: `prompt` on a fake session: the observer gets
  `ready → running` with `cwd` and `profile_id`; `turnEnd`: `running → ready`; `running_count`
  1 then 0.
- `a_self_started_turn_is_observed` (`ready` while idle); `an_answer_resumes_running`
  (`waiting → running`); `a_sidecar_death_closes_every_session` (`→ closed` for each).
- `the_observer_runs_outside_the_lock`: the observer calls `running_count` without deadlock.
- `reports_are_kept_per_window`: `set("main", a)`, `set("w2", b)`: `union` holds both;
  `reset("w2")` leaves `a`; switches from the newest report; the defaults before any.
- `node_helpers_have_their_signatures`: each `peroun_paths::node` function called once.
- `the_working_hook_kind_parses`: `Kind::parse("working")`; the hook list has three entries.
- `a_destroyed_window_leaves_the_union`: `set("w2", b)`, then the destroy path: `union` lacks `b`.
- `set_node_is_refused_while_a_sidecar_runs`: true with none; false once one runs; the next
  spawn after it ends uses the new path (a fake `node` recording its start).
- `a_kept_quit_does_not_hold_a_later_exit`: `user_quit()`, then `take_user_quit()` true, then
  `take_user_quit()` false.
- `should_hold_is_unchanged`: `should_hold()` follows `dirty` only.
- `the_menu_lists_both_rows`: `menu.rs`'s rows hold both labels with their accelerators per OS.

`app/ui/tests/interfaces-13/`:

- `the_wrappers_call_their_commands`: each new `api.ts` wrapper and its argument object.
- `settings_mounts_the_row_slots` (categories opened);
  `empty_start_loads_the_panel_only_when_not_ok` (`ok`: no `NodePanel` import requested).
- `the_new_keys_are_in_the_table`: on mac ⌘⇧J → `nextNeedsYou`, ⌘⌥⇧J → `previousNeedsYou`;
  elsewhere Ctrl+Shift+J → `nextNeedsYou` and Ctrl+Alt+Shift+J → `null`; Ctrl+Tab still
  `nextSession`; `terminalAttach` passes both new actions to the app.
- `attention_keeps_since`; `continues_list_notifies`; `os_name_reads_the_user_agent`.
- `a_closed_tab_stops_working`: a tab with `terminalWorking` on is closed (and, separately, its
  pty exits): the entry is gone.
- `a_null_tab_working_event_is_ignored`.
- `a_working_event_raises_no_notice`: a terminal `working` event: no mark, no notice,
  `terminalWorking` on; then `finished`: off, and today's mark and notice.
- `the_cycle_opens_and_focuses`: with a mocked `cycle` returning a key, ⌘⇧J opens that session
  and focuses its message box (App through the harness).
- `a_paused_queue_does_not_hold_the_continue`: a paused, non-empty queue and no turn running:
  the registered sender sends at once; a turn running: it enqueues.
- `resume_keeps_the_connection`: resuming a row with `connection: "fake-conn"` starts with that
  `profileId`.
- `a_transcript_session_mounts_the_line`: a default-agent row opens `TranscriptPanel` with
  `InterruptedLine` above it.
- `composer_gets_the_draft_key`: a resumed session's `Composer` receives
  `a:claude-code|/fake/dir|<resume id>` before the agent reports.
- `names_under_jsdom_26_are_unchanged`: the elements given `aria-label` keep their names.
- `the_demo_seeds_open_settings`: a scene without the key gets `"[]"`.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; `cd app/ui && npx vitest run &&
npx tsc --noEmit`. First chunk: the T02 share (150 B) measured and named.
