use std::fs;
use std::path::Path;
use std::process::Command;

use xtask::unsafe_code::{
    Exception, exceptions, manifest_findings, members, scan, unsafe_findings,
};

const WORKSPACE: &str = r#"[workspace]
members = ["crates/*", "app/src-tauri", "xtask"]
resolver = "3"

[workspace.lints.rust]
unsafe_code = "forbid"
rust_2018_idioms = { level = "warn", priority = -1 }
unused_qualifications = "warn"

[workspace.lints.clippy]
dbg_macro = "warn"
todo = "warn"
unimplemented = "warn"
"#;

const PACKAGE: &str = r#"[package]
name = "peroun-winproc"
version = "0.9.0"
edition.workspace = true
license.workspace = true
"#;

const EXCEPTION_RUST: &str = r#"
[lints.rust]
unsafe_code = "deny"
rust_2018_idioms = { level = "warn", priority = -1 }
unused_qualifications = "warn"
"#;

const EXCEPTION_CLIPPY: &str = r#"
[lints.clippy]
dbg_macro = "warn"
todo = "warn"
unimplemented = "warn"
undocumented_unsafe_blocks = "deny"
multiple_unsafe_ops_per_block = "deny"
"#;

fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

fn rules(findings: &[xtask::references::Finding]) -> Vec<&str> {
    findings.iter().map(|f| f.rule.as_str()).collect()
}

fn agents_md(table: &str) -> String {
    format!(
        "# Agents\n\nIntro.\n\n## Unsafe code\n\n\
         A crate is listed here before it is added; the `unsafe code` step checks this table.\n\n\
         {table}\n## Commits\n\nUse Conventional Commits.\n"
    )
}

#[test]
fn exceptions_are_read_from_agents_md() {
    let header = "| Crate | Files | Reason |\n| --- | --- | --- |\n";
    let one = format!(
        "{header}| `peroun-winproc` | `crates/peroun-winproc/src/windows.rs` | Windows job objects |\n"
    );
    assert_eq!(
        exceptions(&agents_md(&one)).unwrap(),
        vec![Exception {
            krate: "peroun-winproc".into(),
            files: vec!["crates/peroun-winproc/src/windows.rs".into()],
            reason: "Windows job objects".into(),
        }]
    );

    let two = format!(
        "{header}| `peroun-winproc` | `crates/peroun-winproc/src/windows.rs`, \
         `crates/peroun-winproc/build.rs` | Windows job objects |\n"
    );
    let found = exceptions(&agents_md(&two)).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].files,
        vec![
            "crates/peroun-winproc/src/windows.rs".to_string(),
            "crates/peroun-winproc/build.rs".to_string(),
        ]
    );

    assert_eq!(exceptions(&agents_md("None yet.\n")).unwrap(), vec![]);
    assert!(exceptions("# Agents\n\n## Commits\n\nUse Conventional Commits.\n").is_err());
}

fn git_repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    for args in [&["init", "-q"][..], &["add", "-A"][..]] {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    }
    dir
}

fn member_manifest(name: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.0.0\"\n\n[lints]\nworkspace = true\n")
}

#[test]
fn members_come_from_the_workspace_globs() {
    let dir = git_repo(&[
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/*\", \"app\"]\nresolver = \"3\"\n",
        ),
        ("crates/a/Cargo.toml", member_manifest("a").as_str()),
        ("crates/b/Cargo.toml", member_manifest("b").as_str()),
        ("crates/notes/README.md", "No manifest here.\n"),
        ("app/Cargo.toml", member_manifest("app").as_str()),
        ("fixtures/x/Cargo.toml", member_manifest("x").as_str()),
    ]);
    assert_eq!(
        members(dir.path()).unwrap(),
        vec!["app", "crates/a", "crates/b"]
    );
}

#[test]
fn members_use_the_workspace_lints() {
    let path = "crates/peroun-sample/Cargo.toml";
    let on = member_manifest("peroun-sample");
    assert_eq!(manifest_findings(path, &on, WORKSPACE, false), vec![]);

    let off = "[package]\nname = \"peroun-sample\"\nversion = \"0.0.0\"\n";
    let findings = manifest_findings(path, off, WORKSPACE, false);
    assert_eq!(
        rules(&findings),
        vec!["peroun-sample: not on the workspace lints"]
    );
    assert_eq!(findings[0].path, path);
}

#[test]
fn an_excepted_crate_denies_and_documents() {
    let path = "crates/peroun-winproc/Cargo.toml";
    let good = format!("{PACKAGE}{EXCEPTION_RUST}{EXCEPTION_CLIPPY}");
    let findings = manifest_findings(path, &good, WORKSPACE, true);
    assert!(findings.is_empty(), "{findings:?}");

    let allowed = good.replace("unsafe_code = \"deny\"", "unsafe_code = \"allow\"");
    let undocumented = good.replace("undocumented_unsafe_blocks = \"deny\"\n", "");
    let no_idioms = good.replace(
        "rust_2018_idioms = { level = \"warn\", priority = -1 }\n",
        "",
    );
    let workspace =
        format!("{PACKAGE}\n[lints]\nworkspace = true\n{EXCEPTION_RUST}{EXCEPTION_CLIPPY}");
    for bad in [allowed, undocumented, no_idioms, workspace] {
        assert_ne!(bad, good);
        let findings = manifest_findings(path, &bad, WORKSPACE, true);
        assert_eq!(
            rules(&findings),
            vec!["peroun-winproc: lints differ from the exception's"],
            "{bad}"
        );
        assert_eq!(findings[0].path, path);
    }
}

const UNSAFE_FORMS: &[&str] = &[
    "#![allow(unsafe_code)]",
    "#[allow(dead_code, unsafe_code)]",
    "#[expect(unsafe_code)]",
    "#[warn(unsafe_code)]",
    "#[cfg_attr(windows, allow(unsafe_code))]",
    "unsafe { f() }",
    "unsafe fn f() {}",
    "unsafe impl Send for T {}",
    "unsafe extern \"C\" {}",
    "unsafe trait T {}",
];

#[test]
fn unsafe_outside_the_listed_files_is_found() {
    let listed = vec!["crates/x/src/windows.rs".to_string()];
    for form in UNSAFE_FORMS {
        let text = format!("fn g() {{}}\n{form}\nfn h() {{}}\n");
        let findings = unsafe_findings("crates/x/src/other.rs", &text, &listed);
        assert_eq!(findings.len(), 1, "{form}: {findings:?}");
        assert_eq!(findings[0].path, "crates/x/src/other.rs");
        assert_eq!(findings[0].line, 2, "{form}");
        assert_eq!(findings[0].rule, "unsafe code outside an exception");

        let findings = unsafe_findings("crates/x/src/windows.rs", &text, &listed);
        assert!(findings.is_empty(), "{form}: {findings:?}");
    }

    let findings = unsafe_findings("crates/x/tests/t.rs", "fn unsafe_ish() {}\n", &listed);
    assert!(findings.is_empty(), "{findings:?}");
    let findings = unsafe_findings(
        "crates/x/tests/t.rs",
        "fn t() {\n    unsafe { f() }\n}\n",
        &listed,
    );
    assert_eq!(rules(&findings), vec!["unsafe code outside an exception"]);
    assert_eq!(findings[0].line, 2);
}

#[test]
fn the_repository_follows_the_unsafe_rule() {
    let root = repository_root();
    let findings = scan(root).unwrap();
    assert!(findings.is_empty(), "{findings:?}");

    let agents = fs::read_to_string(root.join("AGENTS.md")).unwrap();
    let krates: Vec<String> = exceptions(&agents)
        .unwrap()
        .into_iter()
        .map(|e| e.krate)
        .collect();
    assert_eq!(krates, vec!["peroun-winproc", "peroun-reader"]);
}

#[test]
fn a_workspace_that_does_not_forbid_unsafe_code_is_found() {
    let agents = agents_md("None yet.\n");
    let member = member_manifest("a");
    let forbid_line = WORKSPACE
        .lines()
        .position(|l| l.starts_with("unsafe_code"))
        .unwrap()
        + 1;
    let level = "unsafe_code = { level = \"forbid\", priority = 0 }";
    let lowered = [
        (WORKSPACE.replace("\"forbid\"", "\"deny\""), forbid_line),
        (WORKSPACE.replace("\"forbid\"", "\"allow\""), forbid_line),
        (WORKSPACE.replace("unsafe_code = \"forbid\"\n", ""), 5),
        (
            "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"3\"\n".to_string(),
            1,
        ),
    ];
    for (workspace, line) in lowered {
        let dir = git_repo(&[
            ("Cargo.toml", workspace.as_str()),
            ("AGENTS.md", agents.as_str()),
            ("crates/a/Cargo.toml", member.as_str()),
        ]);
        let findings = scan(dir.path()).unwrap();
        assert_eq!(
            findings,
            vec![xtask::references::Finding {
                path: "Cargo.toml".into(),
                line,
                rule: "workspace unsafe_code is not forbid".into(),
            }],
            "{workspace}"
        );
    }

    for workspace in [
        WORKSPACE.to_string(),
        WORKSPACE.replace("unsafe_code = \"forbid\"", level),
    ] {
        let dir = git_repo(&[
            ("Cargo.toml", workspace.as_str()),
            ("AGENTS.md", agents.as_str()),
            ("crates/a/Cargo.toml", member.as_str()),
        ]);
        assert_eq!(scan(dir.path()).unwrap(), vec![], "{workspace}");
    }
}
