//! Git worktrees for parallel agent sessions, a repository for folders that have none, and the
//! file list a session's folder offers for mentions, and what changed in it.

#[cfg(test)]
use serde_json as _;
pub mod branch;
mod changes;
pub mod commit;
mod ensure;
mod files;
mod full;
mod grep;
pub mod hunks;
mod rules;
mod run;
pub mod stage;
pub mod state;
mod status;
pub mod step;
pub mod sync;
mod worktree;

pub use changes::{
    ChangeList, ChangeStatus, ChangedFile, DiffLine, FileDiff, Hunk, MAX_CHANGED_FILES,
    MAX_DIFF_BYTES, MAX_DIFF_LINES, changes, diff_no_index, file_diff, parse_patch,
};
pub use ensure::{
    EnsureRepo, NO_GIT, REFUSED, ensure_repo, ensure_repo_guarded, ensure_repo_with_git,
    git_program, init_target, pick_git,
};
pub use files::{
    Entry, EntryKind, FileList, MAX_LISTED_FILES, WALK_MAX_DEPTH, WALK_MAX_ENTRIES, list_files,
    rank, walk_files,
};
pub use full::file_diff_full;
pub use grep::{
    GrepFile, GrepHit, GrepQuery, GrepResult, HIT_TEXT_CHARS, MAX_GREP_FILES, MAX_GREP_MATCHES,
    MAX_QUERY_CHARS, grep,
};
pub use rules::{
    Worktree, WorktreeRequest, WorktreeRule, branch_name, default_rule, rule_for, slugify,
};
pub use run::{DEFAULT_LIMITS, GitError, Limits, run_git};
pub use status::{
    MAX_STATUS_ENTRIES, Side, Status, StatusEntry, StatusMark, file_diff_side, side_diff_raw,
    status,
};
pub use worktree::{create, list, remove};
