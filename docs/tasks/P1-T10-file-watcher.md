---
id: P1-T10
title: "File watcher"
plan: plan-1-foundation
status: done
depends_on: [P1-T02]
test_commit: 9eed19a
feat_commit: 04b3d07
---

# P1-T10: File watcher

**Files:** `crates/peroun-index/src/watch.rs`; Test: `crates/peroun-index/tests/watch.rs`

**Interfaces (Produces):**

```rust
pub struct WatcherHandle; // drop stops watching
pub fn spawn_watcher(projects_dir: PathBuf, debounce: Duration,
    on_change: impl Fn(Vec<PathBuf>) + Send + 'static) -> anyhow::Result<WatcherHandle>
```

**Behaviour:** recursive; only `.jsonl` paths, deduplicated per debounce window.

**Tests:** `append_reported_within_2s`, `new_nested_subagent_file_reported`,
`non_jsonl_not_reported`, `drop_stops_callbacks`.

- [x] Blind-test protocol → green → check → task file done.
