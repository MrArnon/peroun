---
id: P2-T12
title: "Worktrees"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: []
test_commit: 160642f
feat_commit: null
---

# P2-T12: Worktrees

**Files:** `crates/peroun-git/src/{lib.rs,rules.rs,worktree.rs}`, `app/src-tauri/src/settings.rs`;
Tests: `crates/peroun-git/tests/{rules.rs,worktree.rs}`.

**Interfaces (Produces):**

```rust
pub struct WorktreeRule { pub path_prefix: PathBuf, pub branch_template: String,
    pub base_command: Option<Vec<String>>, pub fetch_command: Option<Vec<String>>, pub requires_ticket: bool }
pub struct WorktreeRequest { pub repo: PathBuf, pub slug: String, pub ticket: Option<String> }
pub struct Worktree { pub path: PathBuf, pub branch: String, pub base: String }
pub fn default_rule() -> WorktreeRule;               // branch "peroun/{slug}", base = HEAD
pub fn rule_for(repo: &Path, rules: &[WorktreeRule]) -> WorktreeRule; // longest matching prefix
pub fn slugify(text: &str) -> String;                // lowercase ascii, '-', ≤ 40 chars
pub fn branch_name(rule: &WorktreeRule, req: &WorktreeRequest) -> Result<String, String>;
pub fn create(req: &WorktreeRequest, rule: &WorktreeRule) -> Result<Worktree, String>;
pub fn list(repo: &Path) -> Result<Vec<Worktree>, String>;
pub fn remove(path: &Path, force: bool) -> Result<(), String>;
```

**Behaviour:** `create` runs the rule's fetch command if any, takes the base from the base command
(its trimmed stdout) or `HEAD`, creates `<repo>/.claude/worktrees/<slug>` on a new branch from the
template (`{slug}`, `{ticket}`), and adds `.claude/worktrees/` to `.git/info/exclude`. Commands run
without a shell, in the repo. A missing ticket when required, an existing branch or path, or a
failing command → error naming it. `remove` refuses a dirty worktree unless `force`. Rules come
from the user settings file `settings.json` in the app data directory (`worktreeRules`); none ship
by default. The New Session dialog shows ticket and description fields when the rule needs them.

**Tests (temporary git repositories):** `slugify_rules`, `rule_for_longest_prefix`,
`branch_template_with_ticket`, `missing_ticket_rejected`, `create_from_head_default_rule`,
`create_uses_base_and_fetch_commands`, `excludes_worktrees_dir`, `existing_branch_rejected`,
`remove_refuses_dirty_unless_forced`, `list_shows_created`.
