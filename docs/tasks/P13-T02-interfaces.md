---
id: P13-T02
title: "Interfaces and frozen files"
plan: plan-13-release-1-3-0
status: planned
depends_on: []
test_commit: null
feat_commit: null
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
  `SessionRef { key, name, kind, state }` (`kind` "chat" | "terminal"; `state` "working" |
  "waiting" | "continue"; `key` the agent's session id when known, else the live key);
  `ActivityReport { sessions: Vec<SessionRef>, keep_awake: bool, display_sleep: bool,
  quit_guard: bool }` (camelCase; the three switches come from window storage, R1);
  `ActivityState::set(label, report)`, `reset(label)`, `union() -> ActivityReport` (sessions of
  every window; switches from the newest report; `true`, `true`, `true` before any),
  `listen(Box<dyn Fn(&ActivityReport) + Send + Sync>)`; command `activity_report(window,
  report)` keyed by the calling webview's label.
- `app/src-tauri/src/agent/host.rs` (real): `TurnChange { key, agent_id, agent_session_id:
  Option<String>, cwd: String, profile_id: Option<String>, from, to }`;
  `AgentHost::observe(Box<dyn Fn(&TurnChange) + Send + Sync>)`, called after every state change
  and always after the `inner` lock is released: from `apply_event` (`:1351-1389`), the callers
  of `transition_in` (`transition` `:1502`, `begin_prompt` `:1511-1532`, the reverts) and
  `on_exit` (`:1392-1421`, each session to `closed`); `AgentHost::running_count() -> u32`.
- `app/src-tauri/src/agent/commands.rs`: `AgentState::set_node(&self, path: PathBuf) -> bool`
  (stub `false`; lane A replaces the host's Node program only while no sidecar runs).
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
  `list() -> Vec<Interrupted>`, `dismiss(agent_id, agent_session_id)`; commands
  `interrupted_list`, `interrupted_dismiss`.
- `app/src-tauri/src/editor/guard.rs`: `GuardState::user_quit(&self)` (sets a flag) with its
  calls from Peroun's own quit paths (the menu's Quit action and key in `menu.rs`, the main
  window's close in `on_window_event`). The hold's logic is lane F's.
- `app/src-tauri/src/notify.rs`: `notify_send(app, kind, title, sound: bool)`;
  `pub fn notify_with_sound(notifier, kind, title, timeout, sound: bool)` and
  `Notifier::show_with(&self, title, body, sound: bool)` defaulting to `show` (lane G fills).
- `crates/peroun-notify/src/lib.rs`: `Kind::Working` ("working"); `config/notify_hooks.rs`: a
  `UserPromptSubmit` entry reporting `working` beside `Notification` and `Stop` (DR-F-I4).
- `app/src-tauri/src/menu.rs`: rows `nextNeedsYou` ("Next Session That Needs You",
  `CmdOrCtrl+Shift+J`) and `previousNeedsYou` ("Previous Session That Needs You",
  `Cmd+Alt+Shift+J` on macOS, no accelerator elsewhere).
- `crates/peroun-agents/src/table.rs`: `AgentRow.account: Option<AccountSpec>` with the spec's
  A2 struct (its final fields); `None` on every row in `rows.rs` and in `tests/smoke.rs:23`.
- `app/src-tauri/src/agents/account.rs`: `SignInTabState` gains `address: Option<String>`
  (`None` in the stub); `tab_code_with` calls `PtyHub::write_secret`; its `Deps` gains
  `rows: &'static [AgentRow]` (today's table), so tests can inject a row.
- `app/src-tauri/src/pty.rs`: `PtyHub::write_secret(id, bytes)`, the stub calling `write`.
- `app/src-tauri/src/lib.rs`: the modules; `manage` for `ActivityState`, `PowerState`
  (`system_backend()`, the event emitter), `InterruptedState`; the observer wired to power
  (`chat_running`) and interrupted; `activity.listen` to power; the commands; `on_page_load`
  calls `activity.reset(label)`; `RunEvent::Exit` calls `mark_quit` **before**
  `agents.shutdown()`, then `release_all`; a 250 ms `tick` thread.

## UI

- `api.ts`: `activityReport(r)`, `powerState()`, `onPowerState(cb)`, `nodeStatus(recheck)`,
  `interruptedList()`, `interruptedDismiss(agentId, agentSessionId)`, `notifySend(kind, title,
  sound)`; `ProfileKind` gains `{ type: "agentAccount"; agent: string }`. `agent-types.ts`:
  `SessionRef`, `ActivityReport`, `PowerView`, `NodeStatus`, `Interrupted`,
  `SignInTabState.address`.
- `ui/platform.ts` (new, real): `osName(): "mac" | "windows" | "linux"`.
- `ui/icons.tsx`: `pencil` and `awake` icons in the set's style.
- `keyboard.ts`: actions `nextNeedsYou` (primary+Shift+J) and `previousNeedsYou` (macOS only,
  ⌘⌥⇧J); each `MORE` row gains an Alt flag (existing rows `false`). `terminalAttach.ts:22`
  `APP_KEY` adds both actions.
- `workspace/store.ts`: each attention entry keeps `since` (ms) when its state was set.
- `workspace/continuesList.ts` (new, real, first chunk): `setContinues(list)`,
  `continues(): SessionRef[]`, `subscribeContinues(fn)`.
- Stubs, each owned by its lane afterwards: `workspace/settings13/{KeepAwakeRows,QuitGuardRow,
  DraftsRow,SoundRows}.tsx`; `workspace/NodePanel.tsx` (`NodePanel({ where, status })`);
  `workspace/interruptedMarks.tsx` (`InterruptedMark({ agentId, agentSessionId, id })`);
  `workspace/draftMarks.tsx` (`DraftMark({ draftKey, id })`);
  `agents/InterruptedLine.tsx` (`InterruptedLine({ row, canResume, onResume,
  onResumeAndFill })`); `workspace/QuitDialog.tsx` (`QuitDialog({ sessions, onKeep, onQuit })`);
  `workspace/activityReport.ts` (`useActivityReport()`); `workspace/needYouCycle.ts`
  (`cycle(dir: 1 | -1)`); `chat/limitContinue.ts` (`registerSender(key, send: (text: string)
  => void): () => void`); `chat/drafts.ts` (`draftKeyOf(session)`, `hasDraft(key)`,
  `subscribeDrafts(fn)`; first chunk, lane G fills).
- Mounts (frozen afterwards):
  - `SettingsView.tsx`: `KeepAwakeRows`, `QuitGuardRow`, `DraftsRow` at the end of Sessions;
    `SoundRows` at the end of Notifications; `NodePanel where="settings"` first in Agents.
  - `EmptyState.tsx`: `nodeStatus(false)` first, then a lazy `NodePanel where="start"` only for
    `missing`, `tooOld` or `pastEndOfLife` (DR-F-M7, DR-U-M13).
  - `SessionSidebar.tsx` history rows and `LiveSessions.tsx` live rows: `<RowMarks>` with the
    row's ids; each mark's element id joins the row's `aria-describedby` (DR-U-I10).
  - `agents/ListedSessionSlot.tsx`: a lazy `<InterruptedLine>` above the resume panel.
  - `Workspace.tsx`: `useActivityReport()`; the `nextNeedsYou` and `previousNeedsYou` cases
    calling `needYouCycle.cycle`; `StatusBar` props `onCycleNeedYou(dir)` and `onShowAwake()`
    (opens Settings, unfolds Sessions, scrolls to `#keep-awake`); `resumeListed(row, paneId,
    fill?)` putting `fill` in the new session's box; `watchEdits(ask, askSessions)` with a lazy
    `QuitDialog` mount.
  - `chat/ChatView.tsx`: `registerSender(key, text => onSend(text))` in an effect (R3).
  - `demo/main.tsx`: after the storage clear, `peroun.settingsFolded` = `"[]"` unless the scene
    sets it; `demo/fake.ts` answers `node_status`, `power_state`, `interrupted_list` and
    `activity_report` from optional scene fields (defaults: `ok`, not held, none, accepted);
    `demo/scenes.ts` imports the three `release130*.ts` files (empty lists).
- `lazy-chunks.d/`, every budget the lanes need: `SettingsView` 7, `NodePanel` 4, `QuitDialog`
  2, `InterruptedLine` 2, `PlanLimits` 4, `ProfileForm` 6, `limitContinue` 2 KiB; new CSS files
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
- `the_menu_lists_both_rows`: `menu.rs`'s rows hold both labels with their accelerators per OS.

`app/ui/tests/interfaces-13/`:

- `the_wrappers_call_their_commands`: each new `api.ts` wrapper and its argument object.
- `settings_mounts_the_row_slots` (categories opened);
  `empty_start_loads_the_panel_only_when_not_ok` (`ok`: no `NodePanel` import requested).
- `the_new_keys_are_in_the_table`: on mac ⌘⇧J → `nextNeedsYou`, ⌘⌥⇧J → `previousNeedsYou`;
  elsewhere Ctrl+Shift+J → `nextNeedsYou` and Ctrl+Alt+Shift+J → `null`; Ctrl+Tab still
  `nextSession`; `terminalAttach` passes both new actions to the app.
- `attention_keeps_since`; `continues_list_notifies`; `os_name_reads_the_user_agent`.
- `names_under_jsdom_26_are_unchanged`: the elements given `aria-label` keep their names.
- `the_demo_seeds_open_settings`: a scene without the key gets `"[]"`.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; `cd app/ui && npx vitest run &&
npx tsc --noEmit`. First chunk: the T02 share (150 B) measured and named.
