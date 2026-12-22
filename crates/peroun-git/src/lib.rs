//! Git worktrees for parallel agent sessions.
mod rules;
mod worktree;

pub use rules::{
    Worktree, WorktreeRequest, WorktreeRule, branch_name, default_rule, rule_for, slugify,
};
pub use worktree::{create, list, remove};
