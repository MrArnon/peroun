---
id: P1-T08
title: "SQLite store with FTS5"
plan: plan-1-foundation
status: in-progress
depends_on: [P1-T05]
test_commit: a3fcfa2
feat_commit: null
---

# P1-T08: SQLite store with FTS5

**Files:** `crates/simargl-index/src/store.rs`; Test: `crates/simargl-index/tests/store.rs`

**Interfaces:** Consumes `SessionMeta`. Produces:

```rust
pub struct FileState { pub offset: u64, pub size: u64 }
pub struct ListQuery { pub repo: Option<String>, pub limit: u32, pub offset: u32 }
pub struct SessionRow { pub id: String, pub parent_id: Option<String>, pub title: String,
    pub cwd: Option<String>, pub git_branch: Option<String>, pub updated_ms: Option<i64>,
    pub user_messages: u32, pub child_count: u32 }
pub enum MatchField { Title, Prompt, File }
pub struct SearchHit { pub session: SessionRow, pub matched_in: MatchField, pub via_child: Option<String> }
pub struct Store;
impl Store {
    pub const SCHEMA_VERSION: u32 = 1;
    pub fn open(path: &Path) -> anyhow::Result<Store>;
    pub fn open_in_memory() -> anyhow::Result<Store>;
    pub fn parser_version(&self) -> anyhow::Result<Option<u32>>;
    pub fn set_parser_version(&self, v: u32) -> anyhow::Result<()>;
    pub fn file_state(&self, path: &Path) -> anyhow::Result<Option<FileState>>;
    pub fn put_session(&mut self, meta: &SessionMeta, new_prompts: &[String], state: FileState) -> anyhow::Result<()>;
    pub fn remove_file(&mut self, path: &Path) -> anyhow::Result<()>;
    pub fn get(&self, id: &str) -> anyhow::Result<Option<SessionMeta>>;
    pub fn list(&self, q: &ListQuery) -> anyhow::Result<Vec<SessionRow>>;
    pub fn children(&self, parent_id: &str) -> anyhow::Result<Vec<SessionRow>>;
    pub fn search(&self, text: &str, limit: u32) -> anyhow::Result<Vec<SearchHit>>;
    pub fn clear(&mut self) -> anyhow::Result<()>;
}
```

**Behaviour:** WAL. `put_session` is one transaction: upsert meta, append prompts and new files to
the FTS table, save `FileState`. `list`: top-level only, `updated_ms` desc, `repo` = exact `cwd`;
`child_count` = subagents. `search` quotes each whitespace-separated term as an FTS5 phrase (prefix
on the last), ranks by bm25, maps subagent hits to the parent with `via_child`, one hit per parent.
`remove_file` deletes the session and, for a parent, its children.

**Tests:** `put_then_get_roundtrip`, `list_top_level_newest_first`, `list_filters_by_repo`,
`child_count_and_children`, `search_title_prompt_file`, `search_prefix_last_term`,
`subagent_hit_maps_to_parent`, `fts_special_chars_never_error` (`"`, `-x`, `a*`, `col:`, `(`),
`file_state_roundtrip`, `remove_file_cascades_children`, `reopen_file_db_keeps_data`.

- [ ] Blind-test protocol → green → check → task file done.
