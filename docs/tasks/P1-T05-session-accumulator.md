---
id: P1-T05
title: "Session accumulator"
plan: plan-1-foundation
status: in-progress
depends_on: [P1-T04]
test_commit: 5d35125
feat_commit: null
---

# P1-T05: Session accumulator

**Files:** `crates/simargl-index/src/session.rs`; Test: `crates/simargl-index/tests/session.rs`

**Interfaces:** Consumes `ParsedLine`, `Entry`. Produces:

```rust
pub struct SessionMeta {
    pub id: String, pub parent_id: Option<String>, pub provider: String, pub file: PathBuf,
    pub cwd: Option<String>, pub git_branch: Option<String>, pub title: String,
    pub first_prompt: Option<String>, pub started_ms: Option<i64>, pub updated_ms: Option<i64>,
    pub model: Option<String>, pub input_tokens: u64, pub output_tokens: u64,
    pub files: BTreeSet<String>, pub user_messages: u32, pub malformed_lines: u32,
}
pub struct Accumulator;
impl Accumulator {
    pub fn new(id: String, parent_id: Option<String>, file: PathBuf) -> Self;
    pub fn from_meta(meta: SessionMeta) -> Self;
    pub fn apply(&mut self, line: &ParsedLine);
    pub fn take_new_prompts(&mut self) -> Vec<String>;
    pub fn meta(&self) -> SessionMeta;
}
```

**Behaviour:** `provider` = `"claude-code"`. Title: latest `ai_title`; else `first_prompt` cut to
120 chars on a char boundary with `…` appended when cut; else `"(untitled)"`. `started_ms` = min,
`updated_ms` = max timestamp. `cwd`, `git_branch`, `model` = latest non-empty. Tokens summed.
`files` = union of `tool_files`. `user_messages` counts entries with `user_text`. `Malformed`
increments `malformed_lines`. `take_new_prompts` returns user texts applied since the last call.
`from_meta` + further `apply` equals one pass.

**Tests:** `title_prefers_latest_ai_title`, `title_falls_back_to_first_prompt_truncated_120`,
`truncation_respects_multibyte_chars`, `untitled_when_no_prompt`, `start_end_times_min_max`,
`latest_cwd_branch_model_win`, `tokens_sum_and_files_union`, `malformed_counted`,
`take_new_prompts_drains`, `resume_from_meta_matches_single_pass`.

- [ ] Blind-test protocol → green → check → task file done.
