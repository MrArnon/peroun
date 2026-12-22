---
id: P2-T04
title: "Startup robustness and single instance"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: [P2-T03]
test_commit: 8fd9d0a
feat_commit: null
---

# P2-T04: Startup robustness and single instance

**Files:** `app/src-tauri/src/{state.rs,lib.rs}`, `crates/peroun-index/src/store.rs`, `xtask/src/check.rs`.

**Behaviour:** The writer's `open_or_rebuild` (with `quick_check`) runs on the index thread, not in
`setup`; until it finishes, commands answer from an empty in-memory store and `IndexStatus.indexing`
is true. A rebuild happens only for a schema mismatch or a corruption error (`SQLITE_CORRUPT`,
`SQLITE_NOTADB`, failing `quick_check`); other open errors are reported in `last_error` and leave
the files alone. A second app launch focuses the existing window (`tauri-plugin-single-instance`)
and exits. The coverage floor also gates `app/src-tauri`, excluding `src/ipc.rs` and `src/lib.rs`.

**Tests:** (blind) `app/src-tauri/tests/startup.rs`: `commands_answer_before_index_opens`,
`transient_open_error_keeps_files` (a db file locked by another connection for the first open),
`corrupt_db_is_rebuilt`, `schema_mismatch_is_rebuilt`.
