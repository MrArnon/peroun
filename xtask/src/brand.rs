use std::path::Path;

use crate::references::{Finding, tracked_files, tracked_text};

pub const TEMPLATE_FILES: &[&str] = &["vite.svg", "tauri.svg", "react.svg"];
pub const FAVICON_LINK: &str = r#"<link rel="icon" type="image/svg+xml" href="/favicon.svg" />"#;

const MARK: &str = "brand/mark.svg";
const FAVICON: &str = "app/ui/public/favicon.svg";
const PAGES: &[&str] = &["app/ui/index.html", "app/ui/demo.html"];
const UI: &str = "app/ui/";
const TEMPLATE_REFERENCES: &[&str] = &["/vite.svg", "/tauri.svg"];

fn finding(path: &str, line: usize, rule: &str) -> Finding {
    Finding {
        path: path.to_string(),
        line,
        rule: rule.to_string(),
    }
}

fn unix_lines(root: &Path, path: &str) -> Option<Vec<u8>> {
    let bytes = std::fs::read(root.join(path)).ok()?;
    let mut out = Vec::with_capacity(bytes.len());
    let mut iter = bytes.iter().peekable();
    while let Some(&b) = iter.next() {
        if !(b == b'\r' && iter.peek() == Some(&&b'\n')) {
            out.push(b);
        }
    }
    Some(out)
}

pub fn scan(root: &Path) -> Result<Vec<Finding>, String> {
    let tracked = tracked_files(root)?;
    let mut found = Vec::new();
    let mark = unix_lines(root, MARK);
    if mark.is_none() || mark != unix_lines(root, FAVICON) {
        found.push(finding(FAVICON, 1, "favicon is not the brand mark"));
    }
    for page in PAGES {
        let linked =
            std::fs::read_to_string(root.join(page)).is_ok_and(|t| t.contains(FAVICON_LINK));
        if !linked {
            found.push(finding(page, 1, "no favicon link"));
        }
    }
    for path in &tracked {
        let name = path.rsplit('/').next().unwrap_or(path);
        if TEMPLATE_FILES.contains(&name) {
            found.push(finding(path, 1, "template file"));
        }
        if !path.starts_with(UI) {
            continue;
        }
        let Some(text) = tracked_text(root, path) else {
            continue;
        };
        for (index, line) in text.lines().enumerate() {
            if TEMPLATE_REFERENCES.iter().any(|r| line.contains(r)) {
                found.push(finding(path, index + 1, "template file"));
            }
        }
    }
    Ok(found)
}
