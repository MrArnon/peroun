---
id: P2-T01
title: "Production license exception for the Agent SDK"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: []
test_commit: 7f18db9
feat_commit: null
---

# P2-T01: Production license exception for the Agent SDK

**Files:** `docs/adr/0008-agent-sdk-production-exception.md`, `xtask/src/licenses.rs`,
`CONTRIBUTING.md`, `deny.toml`; Tests: `xtask/tests/licenses.rs`.

**Interfaces (Produces):**

```rust
pub struct ProductionException { pub package: String, pub major: u64, pub license: String }
pub fn production_exceptions() -> &'static [ProductionException];
pub fn allowlist() -> &'static [&'static str];
pub fn deny_toml_allowlist(deny_toml: &str) -> Result<Vec<String>, String>;
pub fn contributing_allowlist(contributing_md: &str) -> Result<Vec<String>, String>;
```

**Behaviour:** `allowlist()` is the single list in xtask. `deny_toml_allowlist` returns the
`[licenses].allow` entries; `contributing_allowlist` parses the license list sentence in
CONTRIBUTING.md's "Dependencies and licenses" section into SPDX ids. The gate fails when the three
lists differ. A production package matches an exception only by exact name, major version and the
license string found in its `package.json` (`SEE LICENSE IN README.md` for the SDK).

**Tests:** `allowlists_agree_with_repo_files` (reads the real `deny.toml` and CONTRIBUTING.md),
`deny_toml_parse`, `contributing_parse`, `exception_requires_name_major_and_license`,
`exception_list_contains_only_agent_sdk`.
