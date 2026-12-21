use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::check::program;

/// The project allowlist (CONTRIBUTING.md); `deny.toml` holds the same list for Rust.
pub const ALLOWED: &[&str] = &[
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
        report.push_str("\n    development-tooling exceptions (ADR 0007):\n      - ");
        report.push_str(&excepted.join("\n      - "));
    }
    Ok(report)
}
