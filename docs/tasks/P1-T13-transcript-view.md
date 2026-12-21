---
id: P1-T13
title: "Transcript view"
plan: plan-1-foundation
status: in-progress
depends_on: [P1-T11, P1-T12]
test_commit: 268bbb4
feat_commit: null
---

# P1-T13: Transcript view

**Files:** `crates/simargl-index/src/transcript.rs`, `app/src-tauri/src/commands.rs` (add
`get_transcript`), `app/ui/src/TranscriptView.tsx`; Tests: `crates/simargl-index/tests/transcript.rs`,
`app/ui/tests/TranscriptView.test.tsx`

**Interfaces (Produces):**

```rust
pub enum TranscriptItem {
    User { text: String, ts: Option<i64> }, Assistant { text: String, ts: Option<i64> },
    ToolCall { name: String, summary: String, ts: Option<i64> },
    ToolResult { text: String, is_error: bool }, Malformed,
}
pub fn read_transcript(path: &Path) -> std::io::Result<Vec<TranscriptItem>>
pub fn get_transcript(s: &AppState, id: String) -> Result<Vec<TranscriptItem>, String>
```

UI: `api.getTranscript(id)`; `<TranscriptView sessionId={string} />`.

**Behaviour:** user text as in P1-T04; assistant `text` blocks; `tool_use` → `ToolCall`, summary =
`file_path` for Read/Edit/Write, first line of `command` (≤ 200 chars) for Bash, else the first
string input value; `tool_result` → `ToolResult` (≤ 4,000 chars, `is_error` from the block). Other
line types skipped. UI renders Markdown (react-markdown + remark-gfm), tool calls collapsed,
virtualized (react-virtuoso).

**Tests:** Rust `maps_user_assistant_tool_items`, `tool_summaries_by_tool`,
`tool_result_truncated_4000`, `other_types_skipped`, `malformed_line_item`; UI
`renders_markdown_text`, `tool_call_collapsed_then_expands`,
`ten_thousand_items_keep_dom_under_200_rows`.

- [ ] Blind-test protocol → green → check → task file done.
