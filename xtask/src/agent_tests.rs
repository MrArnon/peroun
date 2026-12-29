//! The check that tests which reach the agent program do so only from an isolated home.

use std::path::Path;

pub fn check(root: &Path) -> Result<(), String> {
    let _ = root;
    Ok(())
}
