//! Repository tooling behind `cargo xtask`.

pub mod changelog;
pub mod check;
pub mod docker;
pub mod hooks;
pub mod licenses;
pub mod prereqs;
pub mod tasks;

pub use changelog::assemble_changelog;
pub use hooks::check_commit_msg;
pub use tasks::{Status, TaskError, TaskFile, load_tasks, render_progress};
