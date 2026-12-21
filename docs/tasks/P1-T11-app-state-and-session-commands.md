---
id: P1-T11
title: "App state and session commands"
plan: plan-1-foundation
status: in-progress
depends_on: [P1-T03, P1-T09, P1-T10]
test_commit: 4207b0b
feat_commit: null
---

# P1-T11: App state and session commands

**Files:** `app/src-tauri/src/{lib.rs,state.rs,commands.rs}`; Test: `app/src-tauri/tests/commands.rs`

**Interfaces:** Consumes `Indexer`, `Store`, `spawn_watcher`. Produces:

```rust
pub struct IndexStatus { pub indexing: bool, pub files_done: u32, pub files_total: u32, pub last_error: Option<String> }
pub struct AppState;
impl AppState {
    pub fn new(db_path: &Path, projects_dir: &Path) -> anyhow::Result<AppState>;
    pub fn start_background(&self, on_update: impl Fn(SyncReport) + Send + 'static);
}
pub fn list_sessions(s: &AppState, q: ListQuery) -> Result<Vec<SessionRow>, String>;
pub fn search_sessions(s: &AppState, text: String, limit: u32) -> Result<Vec<SearchHit>, String>;
pub fn session_children(s: &AppState, id: String) -> Result<Vec<SessionRow>, String>;
pub fn index_status(s: &AppState) -> IndexStatus;
```

Tauri commands of the same names wrap these; event `index-updated` carries `SyncReport`; UI types
serialize camelCase.

**Behaviour:** commands use their own read connection, never waiting on indexing.
`start_background` runs `sync_all`, then the watcher → `sync_paths`. DB at Tauri `app_data_dir`
`/index.db`.

**Tests:** `lists_after_background_sync`, `search_through_command`,
`list_during_long_sync_returns_within_50ms`, `status_reports_progress_then_idle`,
`update_callback_fires_on_append`.

- [ ] Blind-test protocol → green → check → task file done.
