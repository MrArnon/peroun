use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use crate::check::program;

/// The project allowlist (CONTRIBUTING.md); `deny.toml` holds the same list for Rust.
const ALLOWED: &[&str] = &[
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

/// Off-list licenses accepted for development tooling that is never shipped (ADR 0007), matched
/// by package name, major version and exact license string. A production dependency never
/// qualifies. Re-check this list whenever an npm dependency is updated.
pub const DEV_TOOLING_EXCEPTIONS: &[DevException] = &[
    DevException {
        name: "argparse",
        major: "3",
        license: "PSF-2.0",
        via: "markdownlint-cli2 -> js-yaml, markdown-it",
    },
    DevException {
        name: "@csstools/color-helpers",
        major: "5",
        license: "MIT-0",
        via: "jsdom -> cssstyle (Vitest environment)",
    },
];

/// A production package accepted off the allowlist by name, major version and license string
/// (ADR 0008).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductionException {
    pub package: String,
    pub major: u64,
    pub license: String,
}

pub fn production_exceptions() -> &'static [ProductionException] {
    static LIST: OnceLock<Vec<ProductionException>> = OnceLock::new();
    LIST.get_or_init(|| {
        vec![ProductionException {
            package: "@anthropic-ai/claude-agent-sdk".into(),
            major: 0,
            license: "SEE LICENSE IN README.md".into(),
        }]
    })
}

pub fn allowlist() -> &'static [&'static str] {
    ALLOWED
}

pub fn exception_matches(
    e: &ProductionException,
    name: &str,
    version: &str,
    license: &str,
) -> bool {
    let major = version
        .split('.')
        .next()
        .and_then(|m| m.parse::<u64>().ok());
    major == Some(e.major) && e.package == name && e.license == license
}

/// The platform packages the SDK publishes as optional dependencies.
const PLATFORM_SUFFIXES: [&str; 8] = [
    "darwin-arm64",
    "darwin-x64",
    "linux-arm64",
    "linux-arm64-musl",
    "linux-x64",
    "linux-x64-musl",
    "win32-arm64",
    "win32-x64",
];

/// A platform package of the excepted SDK: exact name, the main package's exact version, and
/// either license text.
pub fn platform_exception_matches(
    e: &ProductionException,
    name: &str,
    version: &str,
    license: &str,
    main_version: Option<&str>,
) -> bool {
    main_version == Some(version)
        && (license == e.license || license == "SEE LICENSE IN LICENSE.md")
        && PLATFORM_SUFFIXES.iter().any(|p| {
            name.strip_prefix(&e.package)
                .and_then(|r| r.strip_prefix('-'))
                == Some(p)
        })
}

fn is_production_exception(
    name: &str,
    version: &str,
    license: &str,
    all: &BTreeMap<String, Package>,
) -> bool {
    production_exceptions().iter().any(|e| {
        let main_version = all
            .values()
            .find(|p| p.name == e.package)
            .map(|p| p.version.as_str());
        exception_matches(e, name, version, license)
            || platform_exception_matches(e, name, version, license, main_version)
    })
}

/// The `[licenses].allow` entries of a `deny.toml`.
pub fn deny_toml_allowlist(deny_toml: &str) -> Result<Vec<String>, String> {
    let doc: toml::Value = toml::from_str(deny_toml).map_err(|e| format!("invalid TOML: {e}"))?;
    let licenses = doc.get("licenses").ok_or("no [licenses] table")?;
    let allow = licenses
        .get("allow")
        .ok_or("no `allow` key in [licenses]")?
        .as_array()
        .ok_or("`allow` is not an array")?;
    allow
        .iter()
        .map(|v| {
            v.as_str()
                .map(str::to_string)
                .ok_or_else(|| "`allow` holds a non-string entry".to_string())
        })
        .collect()
}

/// The SPDX ids in the license sentence of CONTRIBUTING.md's "Dependencies and licenses" section.
pub fn contributing_allowlist(contributing_md: &str) -> Result<Vec<String>, String> {
    let mut lines = contributing_md.lines().map(str::trim_end);
    if !lines.any(|l| l == "## Dependencies and licenses") {
        return Err("no \"Dependencies and licenses\" section".into());
    }
    let section: Vec<&str> = lines.take_while(|l| !l.starts_with("## ")).collect();
    let text = section
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let (_, list) = text
        .split_once("licenses:")
        .ok_or("no license list sentence")?;
    let list = list.split_once(". ").map_or(list, |(l, _)| l);
    let mut list = list.replace(
        "Apache-2.0 (with or without LLVM exception)",
        "Apache-2.0, Apache-2.0 WITH LLVM-exception",
    );
    while let (Some(open), Some(close)) = (list.find('('), list.find(')')) {
        if close < open {
            break;
        }
        list.replace_range(open..=close, "");
    }
    let ids: Vec<String> = list
        .split(',')
        .map(|item| {
            let item = item.split_whitespace().collect::<Vec<_>>().join(" ");
            item.strip_prefix("or ").unwrap_or(&item).trim().to_string()
        })
        .filter(|item| !item.is_empty())
        .collect();
    if ids.is_empty() {
        return Err("empty license list".into());
    }
    Ok(ids)
}

/// Fails when the code, `deny.toml` and CONTRIBUTING.md allowlists differ.
pub fn check_allowlists(root: &Path) -> Result<String, String> {
    let read = |name: &str| fs::read_to_string(root.join(name)).map_err(|e| format!("{name}: {e}"));
    let code: BTreeSet<String> = allowlist().iter().map(|s| s.to_string()).collect();
    let deny: BTreeSet<String> = deny_toml_allowlist(&read("deny.toml")?)
        .map_err(|e| format!("deny.toml: {e}"))?
        .into_iter()
        .collect();
    let doc: BTreeSet<String> = contributing_allowlist(&read("CONTRIBUTING.md")?)
        .map_err(|e| format!("CONTRIBUTING.md: {e}"))?
        .into_iter()
        .collect();
    let mut problems = Vec::new();
    for (name, set) in [("deny.toml", &deny), ("CONTRIBUTING.md", &doc)] {
        for id in code.difference(set) {
            problems.push(format!("{id}: in xtask but missing from {name}"));
        }
        for id in set.difference(&code) {
            problems.push(format!("{id}: in {name} but missing from xtask"));
        }
    }
    if problems.is_empty() {
        Ok(format!(
            "    {} licenses agree across xtask, deny.toml and CONTRIBUTING.md",
            code.len()
        ))
    } else {
        Err(format!(
            "license lists differ:\n  - {}",
            problems.join("\n  - ")
        ))
    }
}

pub struct DevException {
    pub name: &'static str,
    pub major: &'static str,
    pub license: &'static str,
    pub via: &'static str,
}

fn exception_for(name: &str, version: &str, license: &str) -> Option<&'static DevException> {
    let major = version.split('.').next().unwrap_or(version);
    DEV_TOOLING_EXCEPTIONS
        .iter()
        .find(|e| e.name == name && e.major == major && e.license == license)
}

/// Whether an SPDX expression is satisfied by the allowlist.
pub fn spdx_allowed(expr: &str) -> bool {
    let tokens = tokenize(expr);
    let mut pos = 0;
    match parse_or(&tokens, &mut pos) {
        Some(ok) if pos == tokens.len() => ok,
        _ => false,
    }
}

fn tokenize(expr: &str) -> Vec<String> {
    expr.replace('(', " ( ")
        .replace(')', " ) ")
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn parse_or(t: &[String], pos: &mut usize) -> Option<bool> {
    let mut ok = parse_and(t, pos)?;
    while t.get(*pos).is_some_and(|s| s.eq_ignore_ascii_case("OR")) {
        *pos += 1;
        ok |= parse_and(t, pos)?;
    }
    Some(ok)
}

fn parse_and(t: &[String], pos: &mut usize) -> Option<bool> {
    let mut ok = parse_atom(t, pos)?;
    while t.get(*pos).is_some_and(|s| s.eq_ignore_ascii_case("AND")) {
        *pos += 1;
        ok &= parse_atom(t, pos)?;
    }
    Some(ok)
}

fn parse_atom(t: &[String], pos: &mut usize) -> Option<bool> {
    let tok = t.get(*pos)?;
    *pos += 1;
    if tok == "(" {
        let ok = parse_or(t, pos)?;
        if t.get(*pos).map(String::as_str) != Some(")") {
            return None;
        }
        *pos += 1;
        return Some(ok);
    }
    if [")", "AND", "OR", "WITH"].contains(&tok.to_ascii_uppercase().as_str()) {
        return None;
    }
    let mut id = tok.clone();
    if t.get(*pos).is_some_and(|s| s.eq_ignore_ascii_case("WITH")) {
        id = format!("{id} WITH {}", t.get(*pos + 1)?);
        *pos += 2;
    }
    Some(ALLOWED.contains(&id.as_str()))
}

struct Package {
    name: String,
    version: String,
    license: String,
}

/// Every package installed under `node_modules` (nested ones included), keyed `name@version`.
/// Private packages (the workspaces themselves) are skipped; symlinks are not followed.
fn installed_packages(root: &Path) -> Result<BTreeMap<String, Package>, String> {
    let mut out = BTreeMap::new();
    scan_node_modules(&root.join("node_modules"), &mut out)?;
    Ok(out)
}

fn read_dir_paths(dir: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        paths.push(entry.map_err(|e| format!("{}: {e}", dir.display()))?.path());
    }
    paths.sort();
    Ok(paths)
}

fn scan_node_modules(dir: &Path, out: &mut BTreeMap<String, Package>) -> Result<(), String> {
    for path in read_dir_paths(dir)? {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name.starts_with('.') {
            continue;
        }
        if name.starts_with('@') {
            if path.is_dir() {
                for scoped in read_dir_paths(&path)? {
                    scan_package(&scoped, out)?;
                }
            }
        } else {
            scan_package(&path, out)?;
        }
    }
    Ok(())
}

fn scan_package(dir: &Path, out: &mut BTreeMap<String, Package>) -> Result<(), String> {
    let meta = fs::symlink_metadata(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Ok(());
    }
    let manifest = dir.join("package.json");
    let text = fs::read_to_string(&manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", manifest.display()))?;
    if json["private"].as_bool() != Some(true) {
        let field = |k: &str| json[k].as_str().unwrap_or("").to_string();
        let pkg = Package {
            name: field("name"),
            version: field("version"),
            license: license_text(&json),
        };
        if pkg.name.is_empty() || pkg.version.is_empty() {
            return Err(format!("{}: missing name or version", manifest.display()));
        }
        out.insert(format!("{}@{}", pkg.name, pkg.version), pkg);
    }
    let nested = dir.join("node_modules");
    if nested.is_dir() {
        scan_node_modules(&nested, out)?;
    }
    Ok(())
}

/// The `license` field, or the legacy `licenses` array (alternatives, so joined with OR).
fn license_text(manifest: &serde_json::Value) -> String {
    let one = |v: &serde_json::Value| {
        v.as_str()
            .or_else(|| v["type"].as_str())
            .map(str::to_string)
    };
    if let Some(l) = one(&manifest["license"]) {
        return l;
    }
    let legacy: Vec<String> = manifest["licenses"]
        .as_array()
        .map(|items| items.iter().filter_map(one).collect())
        .unwrap_or_default();
    match legacy.len() {
        0 => "UNKNOWN".to_string(),
        1 => legacy[0].clone(),
        _ => format!("({})", legacy.join(" OR ")),
    }
}

fn npm_output(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program("npm"))
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("could not start npm: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "`npm {}` failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Checks every installed npm package; production packages must be on the allowlist.
pub fn check_npm(root: &Path) -> Result<String, String> {
    let all = installed_packages(root)?;

    let prod_json = npm_output(root, &["query", ".prod"])?;
    let prod_nodes: Vec<serde_json::Value> =
        serde_json::from_str(&prod_json).map_err(|e| format!("npm query JSON: {e}"))?;
    let prod: BTreeSet<String> = prod_nodes
        .iter()
        .filter(|n| {
            n["location"]
                .as_str()
                .is_some_and(|l| l.contains("node_modules"))
        })
        .filter_map(|n| {
            Some(format!(
                "{}@{}",
                n["name"].as_str()?,
                n["version"].as_str()?
            ))
        })
        .collect();

    let mut errors = Vec::new();
    let mut excepted = Vec::new();
    for key in &prod {
        if !all.contains_key(key) {
            errors.push(format!(
                "{key}: not found under node_modules (production dependency)"
            ));
        }
    }
    for (key, pkg) in &all {
        if spdx_allowed(&pkg.license) {
            continue;
        }
        let is_prod = prod.contains(key);
        match (
            is_prod,
            exception_for(&pkg.name, &pkg.version, &pkg.license),
        ) {
            (false, Some(e)) => excepted.push(format!("{key} ({}): {}", pkg.license, e.via)),
            (true, _) if is_production_exception(&pkg.name, &pkg.version, &pkg.license, &all) => {
                excepted.push(format!("{key} ({}): production exception", pkg.license));
            }
            (true, _) => errors.push(format!("{key}: {} (production dependency)", pkg.license)),
            (false, None) => errors.push(format!("{key}: {}", pkg.license)),
        }
    }

    if !errors.is_empty() {
        return Err(format!(
            "licenses outside the allowlist:\n  - {}",
            errors.join("\n  - ")
        ));
    }
    let mut report = format!(
        "    {} packages checked, {} in production, all production licenses allowlisted",
        all.len(),
        prod.len()
    );
    if !excepted.is_empty() {
        report.push_str("\n    license exceptions (ADR 0007, ADR 0008):\n      - ");
        report.push_str(&excepted.join("\n      - "));
    }
    Ok(report)
}

#[cfg(test)]
mod exception_tests {
    use super::*;

    const MAIN: &str = "@anthropic-ai/claude-agent-sdk";
    const README: &str = "SEE LICENSE IN README.md";
    const LICENSE: &str = "SEE LICENSE IN LICENSE.md";

    fn ok(name: &str, version: &str, license: &str, main_version: Option<&str>) -> bool {
        production_exceptions().iter().any(|e| {
            exception_matches(e, name, version, license)
                || platform_exception_matches(e, name, version, license, main_version)
        })
    }

    #[test]
    fn main_package_matches_exactly() {
        assert!(ok(MAIN, "0.3.353", README, None));
        assert!(!ok(MAIN, "0.3.353", LICENSE, None));
        assert!(!ok(MAIN, "1.0.0", README, None));
    }

    #[test]
    fn every_published_platform_matches_at_the_main_version() {
        for p in PLATFORM_SUFFIXES {
            let name = format!("{MAIN}-{p}");
            assert!(ok(&name, "0.3.353", LICENSE, Some("0.3.353")), "{name}");
            assert!(ok(&name, "0.3.353", README, Some("0.3.353")), "{name}");
            assert!(!ok(&name, "0.3.353", "GPL-3.0", Some("0.3.353")), "{name}");
        }
    }

    #[test]
    fn platform_version_must_equal_the_main_version() {
        let n = format!("{MAIN}-darwin-arm64");
        assert!(!ok(&n, "0.3.354", LICENSE, Some("0.3.353")));
        assert!(!ok(&n, "0.3.353", LICENSE, None));
    }

    #[test]
    fn lookalikes_and_unrelated_packages_are_rejected() {
        let v = Some("0.3.353");
        for n in [
            "@anthropic-ai/claude-agent-sdk-evil",
            "@anthropic-ai/claude-agent-sdk-linux-x64-evil",
            "@anthropic-ai/claude-agent-sdk-darwin-arm64x",
            "@anthropic-ai/claude-agent-sdk-freebsd-x64",
            "@evil/claude-agent-sdk-darwin-arm64",
            "left-pad",
        ] {
            assert!(!ok(n, "0.3.353", LICENSE, v), "{n}");
            assert!(!ok(n, "0.3.353", README, v), "{n}");
        }
    }
}
