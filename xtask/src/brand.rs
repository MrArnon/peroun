use std::path::Path;

use crate::references::Finding;

pub const TEMPLATE_FILES: &[&str] = &["vite.svg", "tauri.svg", "react.svg"];
pub const FAVICON_LINK: &str = r#"<link rel="icon" type="image/svg+xml" href="/favicon.svg" />"#;

pub fn scan(root: &Path) -> Result<Vec<Finding>, String> {
    let _ = root;
    Ok(vec![])
}
