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
    e.package == name && major == Some(e.major) && e.license == license
}

fn production_exception_for(name: &str, version: &str, license: &str) -> bool {
    production_exceptions()
        .iter()
        .any(|e| exception_matches(e, name, version, license))
}

/// The `[licenses].allow` entries of a `deny.toml`.
pub fn deny_toml_allowlist(deny_toml: &str) -> Result<Vec<String>, String> {
    let mut in_licenses = false;
    let mut found_table = false;
    let mut collecting = false;
    let mut found_allow = false;
    let mut out = Vec::new();
    for raw in deny_toml.lines() {
        let line = raw.trim();
        if collecting {
            let (body, closed) = match line.split_once(']') {
                Some((b, _)) => (b, true),
                None => (line, false),
            };
            quoted_strings(body, &mut out)?;
            collecting = !closed;
            continue;
        }
        if line.starts_with('[') {
            if !line.ends_with(']') {
                return Err(format!("malformed table header: {line}"));
            }
            in_licenses = line == "[licenses]";
            found_table |= in_licenses;
            continue;
        }
        if in_licenses {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if key.trim() != "allow" {
                continue;
            }
            let value = value.trim();
            let Some(rest) = value.strip_prefix('[') else {
                return Err("`allow` is not an array".into());
            };
            found_allow = true;
            let (body, closed) = match rest.split_once(']') {
                Some((b, _)) => (b, true),
                None => (rest, false),
            };
            quoted_strings(body, &mut out)?;
            collecting = !closed;
        }
    }
    if collecting {
        return Err("unterminated `allow` array".into());
    }
    if !found_table {
        return Err("no [licenses] table".into());
    }
    if !found_allow {
        return Err("no `allow` key in [licenses]".into());
    }
    Ok(out)
}

fn quoted_strings(text: &str, out: &mut Vec<String>) -> Result<(), String> {
    let text = text.split('#').next().unwrap_or("");
    let mut rest = text;
    while let Some(start) = rest.find('"') {
        let after = &rest[start + 1..];
        let end = after.find('"').ok_or("unterminated string")?;
        out.push(after[..end].to_string());
        rest = &after[end + 1..];
    }
    Ok(())
}

/// The SPDX ids in the license sentence of CONTRIBUTING.md's "Dependencies and licenses" section.
pub fn contributing_allowlist(contributing_md: &str) -> Result<Vec<String>, String> {
    let mut lines = contributing_md.lines().map(str::trim_end);
    if !lines.any(|l| l == "## Dependencies and licenses") {
        return Err("no \"Dependencies and licenses\" section".into());
    }
    let section: Vec<&str> = lines.take_while(|l| !l.starts_with("## ")).collect();
    let text = section.join(" ");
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
            (true, _) if production_exception_for(&pkg.name, &pkg.version, &pkg.license) => {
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
