use std::path::Path;

use crate::references::Finding;

pub fn dockerfile_findings(path: &str, text: &str) -> Vec<Finding> {
    let _ = (path, text);
    vec![]
}

pub fn workflow_findings(path: &str, text: &str) -> Vec<Finding> {
    let _ = (path, text);
    vec![]
}

pub fn scan(root: &Path) -> Result<Vec<Finding>, String> {
    let _ = root;
    Ok(vec![])
}
