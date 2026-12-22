use std::path::{Path, PathBuf};

use peroun_git::{WorktreeRequest, WorktreeRule, branch_name, default_rule, rule_for, slugify};

fn rule(prefix: &str, template: &str, requires_ticket: bool) -> WorktreeRule {
    WorktreeRule {
        path_prefix: PathBuf::from(prefix),
        branch_template: template.to_string(),
        base_command: None,
        fetch_command: None,
        requires_ticket,
    }
}

fn request(slug: &str, ticket: Option<&str>) -> WorktreeRequest {
    WorktreeRequest {
        repo: PathBuf::from("/work/repo"),
        slug: slug.to_string(),
        ticket: ticket.map(str::to_string),
    }
}

#[test]
fn slugify_rules() {
    assert_eq!(slugify("Fix the Login Bug"), "fix-the-login-bug");
    assert_eq!(slugify("  --Hello,   World!!  "), "hello-world");
    assert_eq!(slugify("a___b///c"), "a-b-c");
    assert_eq!(slugify("Ünïcode café 42"), "n-code-caf-42");
    assert_eq!(slugify("v2.0 Release"), "v2-0-release");
    assert_eq!(slugify("!!!"), "");

    let long = "word ".repeat(30);
    let slug = slugify(&long);
    assert!(slug.len() <= 40, "too long: {slug}");
    assert!(!slug.starts_with('-') && !slug.ends_with('-'), "{slug}");
    assert!(slug.starts_with("word-word"), "{slug}");
    assert!(
        slug.split('-').all(|part| part == "word"),
        "cut inside a word: {slug}"
    );

    let unbroken = "x".repeat(100);
    assert_eq!(slugify(&unbroken), "x".repeat(40));
}

#[test]
fn rule_for_longest_prefix() {
    let rules = vec![
        rule("/work", "work/{slug}", false),
        rule("/work/team", "team/{slug}", false),
        rule("/other", "other/{slug}", false),
    ];
    assert_eq!(
        rule_for(Path::new("/work/team/repo"), &rules).branch_template,
        "team/{slug}"
    );
    assert_eq!(
        rule_for(Path::new("/work/solo"), &rules).branch_template,
        "work/{slug}"
    );
    assert_eq!(
        rule_for(Path::new("/elsewhere/repo"), &rules),
        default_rule()
    );
    assert_eq!(rule_for(Path::new("/work/repo"), &[]), default_rule());
}

#[test]
fn branch_template_with_ticket() {
    let r = rule("", "feature/{ticket}-{slug}", true);
    let name = branch_name(&r, &request("login-fix", Some("ABC-123"))).unwrap();
    assert_eq!(name, "feature/ABC-123-login-fix");

    let default = branch_name(&default_rule(), &request("login-fix", None)).unwrap();
    assert_eq!(default, "peroun/login-fix");
}

#[test]
fn missing_ticket_rejected() {
    let r = rule("", "feature/{ticket}-{slug}", true);
    let err = branch_name(&r, &request("login-fix", None)).unwrap_err();
    assert!(err.to_lowercase().contains("ticket"), "{err}");
}
