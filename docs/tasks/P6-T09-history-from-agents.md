---
id: P6-T09
title: "History from agents"
plan: plan-6-other-providers
status: done
depends_on: [P6-T02]
test_commit: 68d3d3b72baba81ec5dea7f6c7ec88160bea20e1
feat_commit: 8e60fac9a44cd56e42bbf46bb57d5ca70dc08dc3
---

# P6-T09: History from agents

Lane C. Plan: `docs/plans/plan-6-other-providers.md`; spec Section 9. The index learns that
sessions come from sources: the default agent's files, as before, and the sessions an agent lists
through the protocol, kept apart, searchable by title and refreshed only when the owner asks or a
session of that agent closes.

## Files

- Modify: `crates/peroun-index/src/{source,store}.rs`, `app/src-tauri/src/agents/history.rs` (the
  stubs)
- Tests: new `crates/peroun-index/tests/listed.rs`, `app/src-tauri/tests/agents_history.rs`
- Changelog: none (P6-T10 describes the sidebar)

## Behaviour

- **Sources.** `SessionSource::sync(&mut self)` writes the source's own store. `Indexer`'s impl
  (`agent()` "claude-code", `sync` its `sync_all`) is P6-T02's. `Listed { agent, rows, store }`
  answers its agent and syncs with `self.store.replace_listed(&agent, &rows)`, reporting the count
  as `SyncReport`'s indexed sessions.
- **`replace_listed(agent, rows)`.** In one transaction (`BEGIN IMMEDIATE`): delete every row
  whose `agent` is `agent` and whose `file` is `listed:<agent>`, with their search documents;
  insert at most `MAX_LISTED_PER_AGENT` rows (the first ones, by the listing's order) with id
  `acp:<agent>:<session_id>`, `agent` the agent, `file` `listed:<agent>`, `cwd` and `project_cwd`
  the folder, `title` the title or "(untitled)", `updated_ms` and `started_ms` the last activity,
  zero tokens, messages and malformed lines, no files; and the title as a search document (field
  title). A row whose session id fails the protocol's pattern or whose folder fails
  `is_plain_local_folder` (P6-T02: a drive path, or a `/` path not starting with `//`) is
  skipped. Answers the number
  inserted. Rows of the default agent and of other agents, and the `files` table, are never
  touched; an `agent` that is empty, "claude-code" or holds a character outside `[A-Za-z0-9._-]`
  is refused with an error and nothing changes.
- **`clear()` keeps listed rows.** `Store::clear` (the indexer's new-parser-version path) deletes
  every row and search document except those whose `file` starts with `listed:`. An index that
  `open_or_rebuild` recreates because it was damaged starts empty; its listed rows return with the
  next refresh (a known limit P6-T13 lists).
- **Rows.** For a listed row `SessionRow.listed` is true and `agent_session_id` the id after the
  `acp:<agent>:` prefix; `list` with `ListQuery.agent` returns only that agent's rows; `search`
  finds listed rows by title (and never by prompt or file, which they do not have); `children` of
  a listed row is empty; `count_sessions` counts them.
- **The writer.** A refresh opens its own write connection, `Store::open(index_path)` (with the
  busy time-out `Store::open` sets), for the one transaction, and closes it after; the app's
  reader and the indexer thread's writer stay as they are. SQLite orders the refresh's
  transaction with the indexer's: either may wait up to the busy time-out, and neither sees the
  other half done. With no index (`AppState::index_path()` is `None`) a refresh answers "The
  session index is not available".
- **Refreshing** (`agents/history.rs`). `agents_refresh_history(id)` is `async` and runs, with
  `tauri::async_runtime::spawn_blocking` (as `ipc.rs` does; it may show a dialog and wait 75 s),
  `refresh_agent(agents, host, index_path, data folder, &NativeConsent::new(app), id, PATH,
  pathext)`, then sends the sidebar's refresh event when it succeeded. `refresh_agent` is
  `refresh_command` with the real steps: resolve through `peroun_agents::resolve` and
  `agents::settings::ensure_consent` with the given consent (lane B's; P6-T02's stubs until lane
  B merges), list through `AgentHost::list_agent_sessions(launch, data)` (lane B's), then
  `refresh`: the `Listing`
  decoded, and `Listed { agent: id, rows, store }.sync()` on the refresh's own connection (the
  command then sends the sidebar's refresh event, the one the file watcher sends); it answers
  `HistoryReport {
  supported, count, truncated, dropped }`. A listing with `supported: false` changes nothing and
  answers `supported: false`; an error changes nothing and answers the error. One refresh per
  agent runs at a time; a second call while one runs answers "Reading this agent's sessions
  already". Lane C's tests inject the steps, so they need no other lane's code; P6-T13 tests the
  composition through `refresh_agent` with a fake consent once lanes B and C have merged.
- **Forgetting.** `forget_in(index, agent_id)` runs `replace_listed(agent_id, &[])` on its own
  connection; P6-T07's `remove_custom_in` calls it, and its command sends the sidebar's refresh
  event.
- **At quit.** `after_event_with` returns before the login-shell probe once the host is stopping
  (`AgentHost::is_stopping`), so no refresh starts while Peroun quits (spec amendment 16).
- **After a session closes.** `after_event(app, key, event)` does nothing unless `event` is
  `closed`; then, on a background thread, it takes the states from the `AppHandle`, finds the
  session's `LiveSession` and calls `after_event_with(agents, host, index, data, live, event)`,
  and sends the sidebar's refresh event when that answers `Some(Ok(_))`. `after_event_with` asks
  `should_refresh` with `AgentSettings::is_consented` of the resolved program (it never asks the
  owner and never calls `ensure_consent`'s dialog), and for an agent id runs the refresh unless
  one runs for that agent (`None` then, and for no agent id); it answers the refresh's result.
- **Never otherwise.** Nothing lists at start, on a timer, or on the file watcher's events.

## Interfaces

As P6-T02 states them for `SessionSource`, `ListedSession`, `Listed`, `replace_listed`,
`is_plain_local_folder`, `MAX_LISTED_PER_AGENT`, `SessionRow`, `HistoryReport`,
`AppState::index_path`, `forget_in`, `after_event`, and lane B's stubs, plus, in
`agents/history.rs`:

```rust
pub fn refresh(index: &Path, launch: &Launch,
    list: impl FnOnce(&Launch) -> Result<serde_json::Value, String>)
    -> Result<HistoryReport, String>;
pub fn refresh_command(index: Option<&Path>,
    resolve: impl FnOnce() -> Result<Launch, String>,          // resolve and consent, lane B's
    list: impl FnOnce(&Launch) -> Result<serde_json::Value, String>)
    -> Result<HistoryReport, String>;
pub fn forget_in(index: &Path, agent_id: &str) -> Result<(), String>;
pub fn should_refresh(live: &LiveSession, event: &serde_json::Value,
    consented: impl Fn(&str) -> bool) -> Option<String>;       // the agent id to refresh
pub fn refresh_agent(agents: &AgentsState, host: &AgentHost, index: Option<&Path>, data: &Path,
    consent: &dyn AgentConsent, id: &str, path: &OsStr, pathext: Option<&OsStr>)
    -> Result<HistoryReport, String>;                          // the command's body
pub fn after_event_with(agents: &AgentsState, host: &AgentHost, index: Option<&Path>,
    data: &Path, live: &LiveSession, event: &serde_json::Value)
    -> Option<Result<HistoryReport, String>>;                  // after_event's body; never asks
pub fn after_event(app: &AppHandle, key: &str, event: &serde_json::Value);
```

`refresh` decodes the sidecar's `Listing` (`supported`, `sessions` of `sessionId`, `cwd`, `title`,
`updatedMs`, `truncated`, `dropped`), dropping an entry the store's rules refuse and counting it
in `dropped`. Tests call `refresh`, `refresh_command`, `forget_in` and `should_refresh` with fakes
and an index on a temporary file; `refresh_agent` and `after_event_with` compile here against
P6-T02's stubs and are tested end to end in P6-T13.

## Tests

`crates/peroun-index/tests/listed.rs` (a store on a temporary file, synthetic rows):

- `listed_is_a_session_source`: through the trait, `Listed { …, store }.sync()` inserts the rows
  into that store's file, and a second connection on the file sees them.
- `replace_listed_swaps_one_agents_rows`: a second listing of `beta-agent` replaces its first;
  `gamma-agent`'s rows stay.
- `listed_rows_never_touch_file_rows`: the default agent's indexed rows and `files` entries are
  identical before and after; an agent of "claude-code" or "a/b" is refused.
- `listed_titles_are_searchable`: a title word finds the row; a word only in another field does
  not.
- `untitled_rows_get_the_placeholder`: a row without a title is "(untitled)".
- `listed_rows_carry_agent_and_agent_session_id`: `agent`, `agentSessionId` and `listed`.
- `listed_rows_are_capped`: 5,001 rows keep the first 5,000.
- `listed_rows_skip_network_folders_and_bad_ids`: rows with `\\host\x`, `//host/x` and an id with
  a space are skipped; the answer counts only the inserted rows.
- `clear_keeps_listed_rows`: after `clear()`, file rows are gone and listed rows, with their
  title search, remain.
- `a_refresh_waits_for_the_indexer`: with another connection holding a write transaction for
  200 ms, `replace_listed` on its own connection waits and then succeeds; the reader sees the
  old rows until it commits.

`app/src-tauri/tests/agents_history.rs` (a fake `list`, a fake consent):

- `refresh_needs_consent`: when the injected resolve step answers "The agent was not started",
  `refresh_command` answers that and `list` is never called.
- `refresh_of_an_agent_that_does_not_list_keeps_its_rows`: `supported: false` leaves earlier rows.
- `refresh_without_an_index_says_so`: `refresh_command(None, …)` answers "The session index is
  not available" and calls neither step.
- `forgetting_removes_one_agents_rows`: `forget_in(index, "custom-2")` removes `custom-2`'s rows
  and leaves `custom-1`'s and the file rows.
- `refresh_after_close`: `should_refresh` answers the agent for `closed` of a consented agent's
  session, and `None` for one not consented, for a default-agent session and for other events.
- `history_dto_shapes`: `HistoryReport` in camel case; bad entries are counted in `dropped`.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commit `feat(P6-T09): …`; review; set this task `done`.
