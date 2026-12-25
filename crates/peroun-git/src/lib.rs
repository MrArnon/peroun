//! Git worktrees for parallel agent sessions, a repository for folders that have none, and the
//! file list a session's folder offers for mentions.
mod ensure;
mod files;
mod rules;
mod run;
mod worktree;

pub use ensure::{
    EnsureRepo, NO_GIT, REFUSED, ensure_repo, ensure_repo_guarded, ensure_repo_with_git,
    git_program, init_target, pick_git,
};
pub use files::{
    Entry, EntryKind, FileList, MAX_LISTED_FILES, WALK_MAX_DEPTH, WALK_MAX_ENTRIES, list_files,
    rank, walk_files,
};
pub use rules::{
    Worktree, WorktreeRequest, WorktreeRule, branch_name, default_rule, rule_for, slugify,
};
pub use run::{DEFAULT_LIMITS, GitError, Limits, run_git};
pub use worktree::{create, list, remove};
