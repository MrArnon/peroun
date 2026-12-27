use std::collections::HashSet;
use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;

use crate::references::{Finding, tracked_files, tracked_text};

fn pinned_image_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[^@\s]+@sha256:[0-9a-f]{64}$").expect("image rule"))
}

fn download_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(curl|wget)\b").expect("download rule"))
}

fn uses_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\s*(?:-\s+)?uses:\s*(.*)$").expect("uses rule"))
}

fn pinned_action_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+(/[^@\s]+)?@[0-9a-f]{40}$")
            .expect("action rule")
    })
}

fn finding(path: &str, line: usize, rule: &str) -> Finding {
    Finding {
        path: path.to_string(),
        line,
        rule: rule.to_string(),
    }
}

/// Instructions with their continuation lines joined, each with its first line's number.
fn instructions(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut current: Option<(usize, String)> = None;
    for (index, raw) in text.lines().enumerate() {
        let trimmed = raw.trim();
        if trimmed.starts_with('#') || (current.is_none() && trimmed.is_empty()) {
            continue;
        }
        let (body, continues) = match trimmed.strip_suffix('\\') {
            Some(body) => (body, true),
            None => (trimmed, false),
        };
        let entry = current.get_or_insert_with(|| (index + 1, String::new()));
        entry.1.push_str(body);
        entry.1.push(' ');
        if !continues {
            out.extend(current.take());
        }
    }
    out.extend(current);
    out
}

pub fn dockerfile_findings(path: &str, text: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut stages = HashSet::new();
    for (line, instruction) in instructions(text) {
        let mut words = instruction.split_whitespace();
        let keyword = words.next().unwrap_or("").to_ascii_uppercase();
        match keyword.as_str() {
            "FROM" => {
                let mut args = words.skip_while(|w| w.starts_with("--"));
                let image = args.next().unwrap_or("");
                let staged = stages.contains(&image.to_ascii_lowercase());
                if !staged && !pinned_image_re().is_match(image) {
                    found.push(finding(path, line, "FROM without a digest"));
                }
                if let (Some(as_word), Some(stage)) = (args.next(), args.next())
                    && as_word.eq_ignore_ascii_case("AS")
                {
                    stages.insert(stage.to_ascii_lowercase());
                }
            }
            "RUN" => {
                let checked = instruction.contains("sha256sum -c")
                    || instruction.contains("sha256sum --check");
                if download_re().is_match(&instruction) && !checked {
                    found.push(finding(path, line, "download without a checksum"));
                }
            }
            _ => {}
        }
    }
    found
}

pub fn workflow_findings(path: &str, text: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let Some(caps) = uses_re().captures(line) else {
            continue;
        };
        let value = caps[1].split(" #").next().unwrap_or("").trim();
        let value = value.trim_matches(|c| c == '"' || c == '\'');
        if !(value.starts_with("./") || pinned_action_re().is_match(value)) {
            found.push(finding(path, index + 1, "action not pinned by SHA"));
        }
    }
    found
}

fn is_dockerfile(path: &str) -> bool {
    path.strip_prefix("xtask/docker/")
        .is_some_and(|name| !name.contains('/') && name.ends_with(".Dockerfile"))
}

fn is_workflow(path: &str) -> bool {
    path.strip_prefix(".github/workflows/")
        .is_some_and(|name| !name.contains('/') && name.ends_with(".yml"))
}

pub fn scan(root: &Path) -> Result<Vec<Finding>, String> {
    let mut found = Vec::new();
    for path in tracked_files(root)? {
        let rule: fn(&str, &str) -> Vec<Finding> = if is_dockerfile(&path) {
            dockerfile_findings
        } else if is_workflow(&path) {
            workflow_findings
        } else {
            continue;
        };
        if let Some(text) = tracked_text(root, &path) {
            found.extend(rule(&path, &text));
        }
    }
    Ok(found)
}
