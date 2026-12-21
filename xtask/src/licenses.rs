use std::collections::{BTreeMap, BTreeSet};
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

/// Off-list licenses accepted only for development tooling that is never shipped, matched by
/// package name and exact license string. A production dependency never qualifies.
pub const DEV_TOOLING_EXCEPTIONS: &[(&str, &str, &str)] = &[
    (
        "argparse",
        "PSF-2.0",
        "markdownlint-cli2 -> js-yaml; command-line parsing in a lint tool",
    ),
    (
        "spdx-exceptions",
        "CC-BY-3.0",
        "license-checker-rseidelsohn; SPDX exception list data",
    ),
    (
        "spdx-ranges",
        "(MIT AND CC-BY-3.0)",
        "license-checker-rseidelsohn; SPDX range data",
    ),
    (
        "@csstools/color-helpers",
        "MIT-0",
        "jsdom -> cssstyle; test environment only",
    ),
];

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

fn license_text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .map(|i| i.as_str().unwrap_or("UNKNOWN").to_string())
                .collect();
            if parts.len() == 1 {
                parts[0].clone()
            } else {
                format!("({})", parts.join(" AND "))
            }
        }
        _ => "UNKNOWN".to_string(),
    }
}

/// Checks every installed npm package; production packages must be on the allowlist.
pub fn check_npm(root: &Path) -> Result<String, String> {
    let listing = npm_output(
        root,
        &[
            "exec",
            "--no",
            "--",
            "license-checker-rseidelsohn",
            "--json",
            "--excludePrivatePackages",
        ],
    )?;
    let all: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(&listing).map_err(|e| format!("license-checker JSON: {e}"))?;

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
            errors.push(format!("{key}: no license data (production dependency)"));
        }
    }
    for (key, info) in &all {
        let license = license_text(&info["licenses"]);
        if spdx_allowed(&license) {
            continue;
        }
        let name = key.rsplit_once('@').map_or(key.as_str(), |(n, _)| n);
        let is_prod = prod.contains(key);
        let exception = DEV_TOOLING_EXCEPTIONS
            .iter()
            .find(|(n, l, _)| *n == name && *l == license);
        match (is_prod, exception) {
            (false, Some((_, _, why))) => excepted.push(format!("{key} ({license}): {why}")),
            (true, _) => errors.push(format!("{key}: {license} (production dependency)")),
            (false, None) => errors.push(format!("{key}: {license}")),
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
        report.push_str("\n    development-tooling exceptions:\n      - ");
        report.push_str(&excepted.join("\n      - "));
    }
    Ok(report)
}
