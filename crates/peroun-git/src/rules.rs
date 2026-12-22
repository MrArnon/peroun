use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeRule {
    pub path_prefix: PathBuf,
    pub branch_template: String,
    pub base_command: Option<Vec<String>>,
    pub fetch_command: Option<Vec<String>>,
    pub requires_ticket: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeRequest {
    pub repo: PathBuf,
    pub slug: String,
    pub ticket: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    pub branch: String,
    pub base: String,
}

const MAX_SLUG: usize = 40;

pub fn default_rule() -> WorktreeRule {
    WorktreeRule {
        path_prefix: PathBuf::new(),
        branch_template: "peroun/{slug}".to_string(),
        base_command: None,
        fetch_command: None,
        requires_ticket: false,
    }
}

pub fn rule_for(repo: &Path, rules: &[WorktreeRule]) -> WorktreeRule {
    rules
        .iter()
        .filter(|r| !r.path_prefix.as_os_str().is_empty() && repo.starts_with(&r.path_prefix))
        .max_by_key(|r| r.path_prefix.components().count())
        .cloned()
        .unwrap_or_else(default_rule)
}

pub fn slugify(text: &str) -> String {
    let mut slug = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let mut slug = slug.trim_matches('-').to_string();
    if slug.len() > MAX_SLUG {
        // Prefer ending on a word boundary over cutting a word in half.
        let at_boundary = slug.as_bytes()[MAX_SLUG] == b'-';
        slug.truncate(MAX_SLUG);
        if !at_boundary && let Some(i) = slug.rfind('-') {
            slug.truncate(i);
        }
    }
    slug.trim_matches('-').to_string()
}

pub fn branch_name(rule: &WorktreeRule, req: &WorktreeRequest) -> Result<String, String> {
    let ticket = req
        .ticket
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty());
    if rule.requires_ticket && ticket.is_none() {
        return Err("this rule requires a ticket, but none was given".to_string());
    }
    Ok(rule
        .branch_template
        .replace("{slug}", &req.slug)
        .replace("{ticket}", ticket.unwrap_or("")))
}
