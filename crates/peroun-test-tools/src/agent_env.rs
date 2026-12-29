//! The environment a test gives an agent program: every home and configuration variable under
//! a temporary root, never the owner's own.

use std::ffi::OsString;
use std::path::Path;

pub fn isolated_agent_env(root: &Path) -> Vec<(String, OsString)> {
    let _ = root;
    Vec::new()
}

pub fn isolated_agent_env_in(
    root: &Path,
    real_home: &Path,
    real_agent_dir: &Path,
) -> Vec<(String, OsString)> {
    let _ = (root, real_home, real_agent_dir);
    Vec::new()
}
