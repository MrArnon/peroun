use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use xtask::{
    allowlist, contributing_allowlist, deny_toml_allowlist, exception_matches,
    production_exceptions,
};

const SDK: &str = "@anthropic-ai/claude-agent-sdk";
const SDK_LICENSE: &str = "SEE LICENSE IN README.md";

const EXPECTED: [&str; 15] = [
    "MIT",
    "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "0BSD",
    "Zlib",
    "Unicode-3.0",
    "Unicode-DFS-2016",
    "CC0-1.0",
    "Unlicense",
    "BlueOak-1.0.0",
    "BSL-1.0",
    "MPL-2.0",
];

fn repo_file(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn set<S: AsRef<str>>(items: &[S]) -> BTreeSet<String> {
    items.iter().map(|s| s.as_ref().to_string()).collect()
}

fn expected() -> BTreeSet<String> {
    set(&EXPECTED)
}

#[test]
fn allowlists_agree_with_repo_files() {
    let code = set(allowlist());
    let deny = set(&deny_toml_allowlist(&repo_file("deny.toml")).unwrap());
    let contributing = set(&contributing_allowlist(&repo_file("CONTRIBUTING.md")).unwrap());

    assert_eq!(code, expected());
    assert_eq!(deny, code);
    assert_eq!(contributing, code);
}

#[test]
fn deny_toml_parse() {
    let text = "[advisories]\nyanked = \"deny\"\n\n[licenses]\nallow = [\n  \"MIT\",\n  \"Apache-2.0 WITH LLVM-exception\",\n  \"ISC\",\n]\nconfidence-threshold = 0.93\n\n[bans]\nmultiple-versions = \"allow\"\n";
    let parsed = deny_toml_allowlist(text).unwrap();
    assert_eq!(
        set(&parsed),
        set(&["MIT", "Apache-2.0 WITH LLVM-exception", "ISC"])
    );

    assert!(deny_toml_allowlist("[advisories]\nyanked = \"deny\"\n").is_err());
    assert!(deny_toml_allowlist("[licenses\nallow = [").is_err());
}

#[test]
fn contributing_parse() {
    let text = "# Guide\n\n## Dependencies and licenses\n\nThis project is Apache-2.0. A dependency must use one of these\nlicenses: MIT, Apache-2.0 (with or without LLVM exception), BSD-2-Clause, BSD-3-Clause, ISC, 0BSD,\nZlib, Unicode-3.0, Unicode-DFS-2016, CC0-1.0, Unlicense, BlueOak-1.0.0, BSL-1.0, or MPL-2.0 (as\nan unmodified dependency only). Everything else, including GPL, is not accepted.\n\n## Next section\n\nMIT-licensed text here is ignored.\n";
    let parsed = contributing_allowlist(text).unwrap();
    assert_eq!(set(&parsed), expected());

    let crlf = text.replace('\n', "\r\n");
    let parsed = contributing_allowlist(&crlf).unwrap();
    assert_eq!(set(&parsed), expected());

    assert!(contributing_allowlist("# Guide\n\nNothing about licenses.\n").is_err());
}

#[test]
fn exception_requires_name_major_and_license() {
    let exceptions = production_exceptions();
    let e = &exceptions[0];

    assert!(exception_matches(e, SDK, "0.3.353", SDK_LICENSE));
    assert!(exception_matches(e, SDK, "0.0.1", SDK_LICENSE));

    assert!(!exception_matches(
        e,
        "@anthropic-ai/other-package",
        "0.3.353",
        SDK_LICENSE
    ));
    assert!(!exception_matches(
        e,
        "claude-agent-sdk",
        "0.3.353",
        SDK_LICENSE
    ));
    assert!(!exception_matches(e, SDK, "1.0.0", SDK_LICENSE));
    assert!(!exception_matches(e, SDK, "2.4.1", SDK_LICENSE));
    assert!(!exception_matches(e, SDK, "0.3.353", "MIT"));
    assert!(!exception_matches(e, SDK, "0.3.353", ""));
    assert!(!exception_matches(
        e,
        SDK,
        "0.3.353",
        "see license in readme.md"
    ));
}

#[test]
fn exception_list_contains_only_agent_sdk() {
    let exceptions = production_exceptions();
    assert_eq!(exceptions.len(), 1);
    assert_eq!(exceptions[0].package, SDK);
    assert_eq!(exceptions[0].major, 0);
    assert_eq!(exceptions[0].license, SDK_LICENSE);
}
