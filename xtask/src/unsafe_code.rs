use std::path::Path;

use crate::references::Finding;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exception {
    pub krate: String,
    pub files: Vec<String>,
    pub reason: String,
}

pub fn exceptions(agents_md: &str) -> Result<Vec<Exception>, String> {
    let _ = agents_md;
    Ok(vec![])
}

pub fn manifest_findings(
    path: &str,
    manifest: &str,
    workspace_manifest: &str,
    excepted: bool,
) -> Vec<Finding> {
    let _ = (path, manifest, workspace_manifest, excepted);
    vec![]
}

pub fn unsafe_findings(path: &str, text: &str, files: &[String]) -> Vec<Finding> {
    let _ = (path, text, files);
    vec![]
}

/// Member folders, relative to the root, from the root manifest's `[workspace] members` globs.
pub fn members(root: &Path) -> Result<Vec<String>, String> {
    let _ = root;
    Ok(vec![])
}

pub fn scan(root: &Path) -> Result<Vec<Finding>, String> {
    let _ = root;
    Ok(vec![])
}
