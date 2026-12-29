//! Repository tooling behind `cargo xtask`.

pub mod agent_tests;
pub mod apt;
pub mod brand;
pub mod budget;
pub mod bundle;
pub mod changelog;
pub mod check;
pub mod cmaps;
pub mod docker;
pub mod hooks;
pub mod licenses;
pub mod llvm_cov;
pub mod lsp;
pub mod notices;
pub mod packages;
pub mod pins;
pub mod prereqs;
pub mod references;
pub mod tasks;
pub mod unsafe_code;

use regex as _;

pub use changelog::assemble_changelog;
pub use hooks::check_commit_msg;
pub use licenses::{
    ProductionException, allowlist, contributing_allowlist, deny_toml_allowlist, exception_matches,
    production_exceptions,
};
pub use tasks::{Status, TaskError, TaskFile, load_tasks, render_progress};
