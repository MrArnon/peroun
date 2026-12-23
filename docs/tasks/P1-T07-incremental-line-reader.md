---
id: P1-T07
title: "Incremental line reader"
plan: plan-1-foundation
status: done
depends_on: [P1-T02]
test_commit: 5933f6c
feat_commit: 0f6f14b
---

# P1-T07: Incremental line reader

**Files:** `crates/peroun-index/src/read.rs`; Test: `crates/peroun-index/tests/read.rs`

**Interfaces (Produces):**

```rust
pub struct ReadResult { pub lines: Vec<Vec<u8>>, pub new_offset: u64, pub reset: bool }
pub fn read_new_lines(path: &Path, offset: u64) -> std::io::Result<ReadResult>
```

**Behaviour:** file length < `offset` → `reset = true`, read from 0. Returns only lines ending in
`\n` (without it); `new_offset` = byte after the last `\n`; a trailing partial line waits. Buffered
streaming.

**Tests:** `reads_complete_lines`, `partial_last_line_not_consumed`,
`second_read_returns_only_appended`, `truncated_file_resets`, `twenty_mb_single_line`, `empty_file`.

- [x] Blind-test protocol → green → check → task file done.
