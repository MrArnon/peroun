---
id: P6-T09
title: "History from agents"
plan: plan-6-other-providers
status: todo
depends_on: [P6-T02]
test_commit: null
feat_commit: null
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

- **Sources.** `Indexer` implements `SessionSource` with `agent()` "claude-code" and `sync` its
  `sync_all`; `Listed` with `agent()` its agent and `sync` `store.replace_listed(agent, rows)`,
  reporting the count as `SyncReport`'s indexed sessions.
- **`replace_listed(agent, rows)`.** In one transaction: delete every row whose `agent` is
  `agent` and whose `file` is `listed:<agent>`, with their search documents; insert at most
  `MAX_LISTED_PER_AGENT` rows (the first ones, by the listing's order) with id
  `acp:<agent>:<session_id>`, `agent` the agent, `file` `listed:<agent>`, `cwd` and `project_cwd`
  the folder, `title` the title or "(untitled)", `updated_ms` and `started_ms` the last activity,
  zero tokens, messages and malformed lines, no files; and the title as a search document
  (field title). Answers the number inserted. Rows of the default agent and of other agents, and
  the `files` table, are never touched; an `agent` that is empty, "claude-code" or holds a
  character outside `[A-Za-z0-9._-]` is refused with an error and nothing changes.
- **Rows.** For a listed row `SessionRow.listed` is true and `agent_session_id` the id after the
  `acp:<agent>:` prefix; `list` with `ListQuery.agent` returns only that agent's rows; `search`
  finds listed rows by title (and never by prompt or file, which they do not have); `children` of
  a listed row is empty; `count_sessions` counts them.
- **Refreshing** (`agents/history.rs`). `agents_refresh_history(id)` resolves the agent and asks
  for consent through lane B's `resolve` and `ensure_consent` (P6-T07), lists through
  `AgentHost::list_agent_sessions(launch, data folder)` (P6-T08), then runs `refresh`: the
  `Listing` decoded, `Listed { agent: id, rows }.sync` on the store, and the sidebar's refresh
  event (the one the file watcher sends); it answers `HistoryReport { supported, count, truncated,
  dropped }`. A listing with `supported: false` changes nothing and answers `supported: false`; an
  error changes nothing and answers the error. One refresh per agent runs at a time; a second call
  while one runs answers "Reading this agent's sessions already". The command is a thin wrapper of
  `refresh_command`, whose steps are injected, so lane C's tests need no other lane's code.
- **After a session closes.** `after_event(app, key, event)`: `should_refresh` answers the agent id
  for a `closed` event of a session whose `LiveSession.agent_id` is set and whose program is
  already consented (it never asks); a refresh of that agent then starts on a background thread
  unless one runs for it, and its result is dropped except for the sidebar's refresh event.
- **Never otherwise.** Nothing lists at start, on a timer, or on the file watcher's events.

## Interfaces

As P6-T02 states them for `SessionSource`, `ListedSession`, `Listed`, `replace_listed`,
`MAX_LISTED_PER_AGENT`, `SessionRow` and `HistoryReport`, plus, in `agents/history.rs`:

```rust
pub fn refresh(store: &Mutex<Store>, launch: &Launch,
    list: impl FnOnce(&Launch) -> Result<serde_json::Value, String>)
    -> Result<HistoryReport, String>;
pub fn refresh_command(store: &Mutex<Store>,
    resolve: impl FnOnce() -> Result<Launch, String>,          // resolve and consent, lane B's
    list: impl FnOnce(&Launch) -> Result<serde_json::Value, String>)
    -> Result<HistoryReport, String>;
pub fn should_refresh(live: &LiveSession, event: &serde_json::Value,
    consented: impl Fn(&str) -> bool) -> Option<String>;       // the agent id to refresh
pub fn after_event(app: &AppHandle, key: &str, event: &serde_json::Value);
```

`refresh` decodes the sidecar's `Listing` (`supported`, `sessions` of `sessionId`, `cwd`, `title`,
`updatedMs`, `truncated`, `dropped`), dropping an entry the store's rules refuse and counting it
in `dropped`. Tests call `refresh`, `refresh_command` and `should_refresh` with fakes.

## Tests

`crates/peroun-index/tests/listed.rs` (a store on a temporary file, synthetic rows):

- `indexer_is_a_session_source`: through the trait, `agent()` and `sync` index a synthetic
  projects folder as `sync_all` does.
- `listed_is_a_session_source`: through the trait, `sync` inserts the rows.
- `replace_listed_swaps_one_agents_rows`: a second listing of `beta-agent` replaces its first;
  `gamma-agent`'s rows stay.
- `listed_rows_never_touch_file_rows`: the default agent's indexed rows and `files` entries are
  identical before and after; an agent of "claude-code" or "a/b" is refused.
- `listed_titles_are_searchable`: a title word finds the row; a word only in another field does
  not.
- `untitled_rows_get_the_placeholder`: a row without a title is "(untitled)".
- `listed_rows_carry_agent_and_agent_session_id`: `agent`, `agentSessionId` and `listed`.
- `listed_rows_are_capped`: 5,001 rows keep the first 5,000.

`app/src-tauri/tests/agents_history.rs` (a fake `list`, a fake consent):

- `refresh_needs_consent`: when the injected resolve step answers "The agent was not started",
  `refresh_command` answers that and `list` is never called.
- `refresh_of_an_agent_that_does_not_list_keeps_its_rows`: `supported: false` leaves earlier rows.
- `refresh_after_close`: `should_refresh` answers the agent for `closed` of a consented agent's
  session, and `None` for one not consented, for a default-agent session and for other events.
- `history_dto_shapes`: `HistoryReport` in camel case; bad entries are counted in `dropped`.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commit `feat(P6-T09): …`; review; set this task `done`.
