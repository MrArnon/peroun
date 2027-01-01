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
point one lane calls in another lane's code, as a stub with the final signature, and every edit
to a shared file, so the lanes stay file-disjoint. No feature behaviour, except the turn observer
and the activity store, which are small and real. One agent writes the interface tests first,
then the stubs (no blind author: the tests pin signatures, not behaviour).

## Rust

- `app/src-tauri/src/activity.rs` (new, real, frozen):

  ```rust
  #[derive(Clone, Default, Deserialize, Serialize)] #[serde(rename_all = "camelCase")]
  pub struct SessionRef { pub key: String, pub name: String, pub kind: String } // "chat" | "terminal"
  #[derive(Clone, Default, Deserialize, Serialize)] #[serde(rename_all = "camelCase")]
  pub struct ActivityReport { pub working: Vec<SessionRef>, pub waiting: Vec<SessionRef>,
      pub continues: Vec<SessionRef> }
  pub struct ActivityState { /* last report, listeners */ }
  impl ActivityState {
      pub fn report(&self) -> ActivityReport;
      pub fn set(&self, report: ActivityReport);   // then calls every listener
      pub fn listen(&self, f: Box<dyn Fn(&ActivityReport) + Send + Sync>);
      pub fn reset(&self);                          // a page reload
  }
  #[tauri::command] pub fn activity_report(app: AppHandle, report: ActivityReport) -> Result<(), String>;
  ```

- `app/src-tauri/src/agent/host.rs`: `pub struct TurnChange { pub key: String, pub agent_id:
  String, pub agent_session_id: Option<String>, pub from: String, pub to: String }`;
  `AgentHost::observe(&self, f: Box<dyn Fn(&TurnChange) + Send + Sync>)`, called from
  `apply_event` (`:1351-1389`) after each state change, outside the `inner` lock;
  `AgentHost::running_count(&self) -> u32` (sessions in `running`). Real.
- `app/src-tauri/src/power.rs` (stub; lane A): `pub trait PowerBackend: Send + Sync { fn
  hold(&self, display: bool) -> Result<(), String>; fn release(&self); }`; `pub struct PowerState`
  with `new(backend: Box<dyn PowerBackend>, now: Box<dyn Fn() -> Instant + Send + Sync>)`,
  `configure(&self, keep_awake: bool, display_sleep: bool)`, `chat_running(&self, n: u32)`,
  `activity(&self, r: &ActivityReport)`, `tick(&self)`, `view(&self) -> PowerView`,
  `release_all(&self)`; `PowerView { held: bool, working: u32, note: Option<String> }`;
  `#[tauri::command] power_state`; the event name `POWER_EVENT = "power://state"`. The stub never
  holds.
- `app/src-tauri/src/node_check.rs` (stub; lane A): `#[tauri::command] node_status(recheck:
  bool) -> NodeStatus` (spec N2's fields, camelCase); the stub answers `ok` with `path` from
  `find_node`, else `missing`.
- `crates/peroun-paths/src/node.rs` (stub; lane A) and its `pub mod node;` in the crate root:
  `pub const NODE_MIN_MAJOR: u64 = 22;`, `pub fn node_dirs(env: &Env) -> Vec<PathBuf>`,
  `pub fn discover(env: &Env) -> Option<PathBuf>`, `pub fn parse_version(out: &str) ->
  Option<(u64, u64, u64)>`, `pub fn end_of_life(major: u64) -> Option<&'static str>`,
  `pub enum NodeState { Ok, Missing, TooOld, PastEndOfLife, EndingSoon, Unreadable }`,
  `pub fn grade(version: Option<(u64, u64, u64)>, found: bool, today: (i32, u32, u32)) -> NodeState`.
- `app/src-tauri/src/interrupted.rs` (stub; lane F): `pub struct InterruptedState` with
  `load(data_dir: &Path, now: SystemTime) -> Self`, `on_turn(&self, c: &TurnChange, folder:
  &str, profile_id: Option<&str>)`, `mark_quit(&self)`, `list(&self) -> Vec<Interrupted>`,
  `dismiss(&self, key: &str)`; commands `interrupted_list`, `interrupted_dismiss(key)`.
- `app/src-tauri/src/settings.rs`: the fields `keep_awake` (true), `keep_awake_display_sleep`
  (true), `quit_guard` (true), `sound_needs_you` (true), `sound_finished` (false),
  `sound_failed` (true), serialised camelCase, defaults for an older file.
- `app/src-tauri/src/pty.rs`: `PtyHub::write_secret(&self, id: &str, bytes: Vec<u8>)`, the stub
  calling `write`; `agents/account.rs`'s `tab_code_with` calls it (one line).
- `app/src-tauri/src/lib.rs`: the four modules; `manage` for `ActivityState`, `PowerState` (the
  system backend per OS: a stub backend until lane A), `InterruptedState`; the host's observer
  wired to power and interrupted; `activity.listen` wired to power; the commands registered;
  `on_page_load` also resets `ActivityState`; `RunEvent::Exit` calls `mark_quit` then
  `release_all`; a 1 s `tick` thread for power's settle.

## UI

- `app/ui/src/api.ts`: `activityReport(r)`, `powerState()`, `onPowerState(cb)`, `nodeStatus(
  recheck)`, `interruptedList()`, `interruptedDismiss(key)`; the settings type's six new fields.
  `agent-types.ts`: `ActivityReport`, `SessionRef`, `PowerView`, `NodeStatus`, `Interrupted`.
- Stubs rendering nothing, each owned by its lane afterwards: `workspace/settings13/
  KeepAwakeRows.tsx` (B), `QuitGuardRow.tsx` (F), `DraftsRow.tsx`, `SoundRows.tsx` (G);
  `workspace/NodePanel.tsx` (B, `export function NodePanel(props: { where: "start" | "settings"
  })`); `workspace/interruptedMarks.tsx` (F, `InterruptedMark({ sessionKey })`),
  `workspace/draftMarks.tsx` (G, `DraftMark({ sessionKey })`); `chat/InterruptedLine.tsx` (F,
  `InterruptedLine({ sessionKey, onFill })`); `workspace/activityReport.ts` (B,
  `useActivityReport(): void`); `chat/limitContinue.ts` (G, `pendingContinues(): SessionRef[]`,
  `subscribeContinues(fn): () => void`).
- Mounts (frozen afterwards): `SettingsView.tsx` — `KeepAwakeRows`, `QuitGuardRow` and
  `DraftsRow` at the end of Sessions, `SoundRows` at the end of Notifications, `<NodePanel
  where="settings">` first in Agents; `EmptyState.tsx` — `<NodePanel where="start">` through
  `lazy`; `SessionSidebar.tsx` — `<RowMarks sessionKey>` in each row, the new
  `workspace/RowMarks.tsx` rendering `InterruptedMark` and `DraftMark`; `ChatView.tsx` —
  `<InterruptedLine>` lazy, above the composer; `Workspace.tsx` — `useActivityReport()` once;
  `demo/scenes.ts` — the three `release130*.ts` files, each exporting an empty state list.
- `lazy-chunks.d/`: `SettingsView` 7 KiB; `NodePanel` 4, `QuitDialog` 2, `InterruptedLine` 2.
- jsdom 31's names (spec D1): each element whose name the 11 name tests read (the P12 record's
  list: `settings/hidden-*`, `sidebar-groups/*`, `p10-composer/slash`, `p9-open-with/links`,
  `demo/manager-scenes`, `p11-sessions/settings*`) gets an `aria-label` equal to today's name in
  a browser, e.g. `SettingsView.tsx:319` `aria-label={`Show ${groupLabel(key)}`}`. Names are
  unchanged under jsdom 26; the report lists each element.

## Tests

`app/src-tauri/tests/interfaces_13.rs`:

- `a_turn_observer_sees_running_and_ready`: a fake sidecar event stream `ready` (known id) then
  `turnEnd`: the observer gets `ready → running` then `running → ready`; `running_count` 1 then 0.
- `the_activity_store_calls_its_listeners`: `set` twice, a listener sees both; `reset` empties.
- `settings_default_the_new_fields`: an old settings file without them reads the six defaults.
- `node_helpers_have_their_signatures`: calls each `peroun_paths::node` function once.

`app/ui/tests/interfaces-13/`:

- `the_wrappers_call_their_commands`: each new `api.ts` wrapper invokes its command name with
  its argument object (mocked `invoke`).
- `settings_mounts_the_row_slots`: with the stubs mocked to render a marker, Settings shows them
  in Sessions, Notifications and Agents (categories open).
- `names_under_jsdom_26_are_unchanged`: the elements given `aria-label` keep their old names.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; `cd app/ui && npx vitest run &&
npx tsc --noEmit`. First chunk: +0 B beyond the mounts' few bytes, measured and named.
