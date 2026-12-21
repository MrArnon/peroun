---
id: P1-T06
title: "File discovery"
plan: plan-1-foundation
status: in-progress
depends_on: [P1-T02]
test_commit: 5d35125
feat_commit: null
---

# P1-T06: File discovery

**Files:** `crates/simargl-index/src/scan.rs`; Test: `crates/simargl-index/tests/scan.rs`

**Interfaces (Produces):**

```rust
pub enum FileRole { Session, Subagent { parent_session_id: String } }
pub struct SessionFile { pub path: PathBuf, pub id: String, pub role: FileRole }
pub fn discover(projects_dir: &Path) -> std::io::Result<Vec<SessionFile>>
```

**Behaviour:** `<projects>/<dir>/<id>.jsonl` → `Session`, id = stem. Any `.jsonl` at any depth under
`<projects>/<dir>/<sid>/subagents/` → `Subagent`, parent = `<sid>`, id = `<sid>/<path relative to
<sid>, '/'-separated, without .jsonl>`. Other files ignored; symlinks not followed; missing dir →
empty. Sorted by path.

**Tests:** `top_level_session`, `subagent_direct`, `subagent_nested_workflow_dir`,
`ids_use_forward_slashes_on_every_os`, `ignores_non_jsonl_and_stray_jsonl`, `missing_dir_is_empty`,
`sorted_by_path`.

- [ ] Blind-test protocol → green → check → task file done.
