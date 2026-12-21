---
id: P1-T04
title: "simargl-index line parser"
plan: plan-1-foundation
status: in-progress
depends_on: [P1-T02]
test_commit: 5d35125
feat_commit: null
---

# P1-T04: simargl-index line parser

**Files:** `crates/simargl-index/src/{lib.rs,parse.rs}`; Test: `crates/simargl-index/tests/parse.rs`

**Interfaces (Produces):**

```rust
pub enum ParsedLine { Entry(Entry), Ignored, Malformed }
pub enum EntryKind { User, Assistant, AiTitle, Other }
pub struct Entry {
    pub kind: EntryKind, pub session_id: Option<String>, pub timestamp_ms: Option<i64>,
    pub cwd: Option<String>, pub git_branch: Option<String>, pub user_text: Option<String>,
    pub ai_title: Option<String>, pub model: Option<String>,
    pub input_tokens: u64, pub output_tokens: u64, pub tool_files: Vec<String>,
}
pub fn parse_line(line: &[u8]) -> ParsedLine
```

**Behaviour:** strip trailing `\r`; empty/whitespace → `Ignored`; invalid UTF-8 or JSON, or a
non-object → `Malformed`. Fields: `type`, `sessionId`, `timestamp` (RFC 3339 → epoch ms), `cwd`,
`gitBranch`. `type:"user"`: `user_text` = `message.content` when a string, else `text` blocks
joined with `\n`; `None` when only `tool_result` blocks, when `isMeta` is true, or when the text
starts with `<command-` or `<local-command`. `type:"assistant"`: `model` = `message.model`; tokens
from `message.usage.input_tokens` / `output_tokens` (missing → 0); `tool_files` = string
`input.file_path`, `input.notebook_path` or `input.path` of each `tool_use` block.
`type:"ai-title"`: `ai_title` = `aiTitle`. Other types → `Other` with the common fields.

**Tests:** `user_string_content`, `user_text_blocks_joined`, `tool_result_only_user_has_no_text`,
`meta_and_command_prompts_have_no_text`, `assistant_model_tokens_and_files`,
`missing_usage_is_zero`, `ai_title_line`, `unknown_type_is_other_with_common_fields`,
`timestamp_rfc3339_to_ms` (`"2026-12-21T10:00:00.000Z"` → `1797847200000`), `crlf_is_tolerated`,
`blank_is_ignored`, `broken_json_is_malformed`, `invalid_utf8_is_malformed`,
`json_array_is_malformed`.

- [ ] Blind-test protocol → green → check → task file done.
