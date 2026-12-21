---
id: P1-T09
title: "Indexer sync"
plan: plan-1-foundation
status: in-progress
depends_on: [P1-T04, P1-T05, P1-T06, P1-T07, P1-T08]
test_commit: a3fcfa2
feat_commit: null
---

# P1-T09: Indexer sync

**Files:** `crates/simargl-index/src/indexer.rs`; Test: `crates/simargl-index/tests/indexer.rs`

**Interfaces:** Consumes P1-T04…T08. Produces:

```rust
pub const PARSER_VERSION: u32 = 1;
pub struct SyncReport { pub files_seen: u32, pub files_changed: u32, pub files_removed: u32,
    pub bytes_read: u64, pub malformed_lines: u32 }
pub struct Indexer;
impl Indexer {
    pub fn new(store: Store, projects_dir: PathBuf) -> Self;
    pub fn sync_all(&mut self) -> anyhow::Result<SyncReport>;
    pub fn sync_paths(&mut self, paths: &[PathBuf]) -> anyhow::Result<SyncReport>;
    pub fn store(&self) -> &Store;
}
```

**Behaviour:** parser version mismatch → `clear` + full rebuild. Per file: read from stored offset,
apply to `Accumulator::from_meta` (or new), `put_session`. `reset` → rebuild that session from 0.
Files gone → `remove_file`. A second `sync_all` with no changes reads 0 bytes.

**Tests:** `indexes_sessions_and_subagents`, `second_sync_reads_nothing`,
`append_updates_only_that_file`, `deleted_file_removed`, `truncated_file_rebuilt`,
`parser_version_bump_rebuilds`, `malformed_lines_dont_stop_file`, `sync_paths_ignores_unknown`.
Perf (`#[ignore]`): synthetic 300 MB / 150 files → release `sync_all` < 20 s; re-sync < 300 ms.

- [ ] Blind-test protocol → green → check → task file done.
