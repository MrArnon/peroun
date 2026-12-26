//! `cargo xtask lsp`: installs and checks the pinned language servers.

use std::path::Path;

use peroun_lsp as _;

pub fn run(_root: &Path, _args: &[&str]) -> Result<(), String> {
    Err("cargo xtask lsp: not available yet".to_string())
}
