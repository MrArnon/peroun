//! Git worktrees for parallel agent sessions, and a repository for folders that have none.
mod ensure;
mod rules;
mod worktree;

pub use ensure::{
    EnsureRepo, REFUSED, ensure_repo, ensure_repo_guarded, ensure_repo_with_git, init_target,
};
pub use rules::{
    Worktree, WorktreeRequest, WorktreeRule, branch_name, default_rule, rule_for, slugify,
};
pub use worktree::{create, list, remove};
