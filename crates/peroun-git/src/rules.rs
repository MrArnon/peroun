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
    if let Some(t) = ticket {
        validate_ticket(t)?;
    }
    if (rule.requires_ticket || rule.branch_template.contains("{ticket}")) && ticket.is_none() {
        return Err("this rule requires a ticket, but none was given".to_string());
    }
    // One pass, so substituted values are never expanded again.
    let mut out = String::new();
    let mut rest = rule.branch_template.as_str();
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if let Some(tail) = rest.strip_prefix("{slug}") {
            out.push_str(&req.slug);
            rest = tail;
        } else if let Some(tail) = rest.strip_prefix("{ticket}") {
            out.push_str(ticket.unwrap_or_default());
            rest = tail;
        } else {
            out.push('{');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    Ok(out)
}

fn validate_ticket(ticket: &str) -> Result<(), String> {
    let chars_ok = ticket
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !chars_ok || ticket.starts_with('-') || ticket.contains("..") {
        return Err(format!(
            "ticket `{ticket}` may only use letters, digits, '.', '_' and '-', and cannot start with '-' or contain '..'"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(template: &str, requires_ticket: bool) -> WorktreeRule {
        WorktreeRule {
            branch_template: template.to_string(),
            requires_ticket,
            ..default_rule()
        }
    }

    fn req(slug: &str, ticket: Option<&str>) -> WorktreeRequest {
        WorktreeRequest {
            repo: PathBuf::new(),
            slug: slug.to_string(),
            ticket: ticket.map(str::to_string),
        }
    }

    #[test]
    fn rejects_unsafe_tickets() {
        for bad in ["-x", "a b", "a..b", "a/b", "a\tb", "a~1"] {
            let err = branch_name(&rule("t/{ticket}", true), &req("s", Some(bad)));
            assert!(err.is_err(), "{bad}");
        }
        assert!(branch_name(&rule("t/{ticket}", true), &req("s", Some("AB-1.2_x"))).is_ok());
    }

    #[test]
    fn template_needing_ticket_without_one_fails() {
        let err = branch_name(&rule("t/{ticket}-{slug}", false), &req("s", None)).unwrap_err();
        assert!(err.contains("ticket"));
    }

    #[test]
    fn substitution_is_single_pass() {
        let name = branch_name(
            &rule("{slug}/{ticket}", false),
            &req("{ticket}", Some("T-1")),
        );
        assert_eq!(name.unwrap(), "{ticket}/T-1");
        let name = branch_name(&rule("a{b}/{slug}", false), &req("s", None));
        assert_eq!(name.unwrap(), "a{b}/s");
    }
}
