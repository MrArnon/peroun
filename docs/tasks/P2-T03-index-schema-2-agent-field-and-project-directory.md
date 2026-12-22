---
id: P2-T03
title: "Index schema 2 - agent field and project directory"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: []
test_commit: 6f233b0
feat_commit: null
---

# P2-T03: Index schema 2 - agent field and project directory

**Files:** `crates/peroun-index/src/{session.rs,store.rs,indexer.rs}`, `app/src-tauri/src/pty.rs`,
the affected blind tests (updated by a test author, not the implementer).

**Interfaces (Changes):** `SessionMeta.provider` is renamed `agent` (value `"claude-code"`).
`SessionMeta` gains `project_cwd: Option<String>` = the FIRST non-empty `cwd` seen.
`Store::SCHEMA_VERSION = 2`; `PARSER_VERSION = 2`. `resume_spec` uses `project_cwd` when it
exists on disk, else `cwd` when it exists, else home.

**Tests (test author edits, blind):** in `tests/session.rs` rename `provider` → `agent` and add
`project_cwd_is_first_cwd`; in `tests/store.rs` add `project_cwd_roundtrip`; in
`app/src-tauri/tests/resume.rs` add `resume_prefers_project_cwd` and `resume_falls_back_to_cwd`.
