//! Generates the dependency part of THIRD_PARTY_NOTICES.md from cargo metadata and the installed
//! npm packages that ship in the app.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const NOTICES: &str = "THIRD_PARTY_NOTICES.md";
pub const START: &str = "<!-- dependencies:start -->";
pub const END: &str = "<!-- dependencies:end -->";

/// The app and the key helper it ships.
const RUST_ROOTS: [&str; 3] = ["peroun", "peroun-reader", "peroun-secrets"];
const SDK: &str = "@anthropic-ai/claude-agent-sdk";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Notice {
    pub ecosystem: &'static str,
    pub name: String,
    pub version: String,
    pub license: String,
    pub source: String,
    pub copyright: Vec<String>,
    /// License file texts without their copyright lines.
    pub texts: Vec<String>,
}

/// Copyright lines from a license file, and the rest of its text.
pub fn split_copyright(text: &str) -> (Vec<String>, String) {
    let mut lines = Vec::new();
    let mut rest = Vec::new();
    let text = text.replace("\r\n", "\n").replace('\t', "    ");
    for line in text.lines() {
        let t = line.trim();
        let marker = t.starts_with("Copyright") || t.starts_with("(c)") || t.starts_with('©');
        let has_owner = t.chars().filter(char::is_ascii_digit).count() >= 4
            || t.contains("(c)")
            || t.contains("(C)")
            || t.contains('©');
        if marker && has_owner && !t.contains("[yyyy]") && !t.contains("{yyyy}") {
            lines.push(t.to_string());
        } else {
            rest.push(line.trim_end());
        }
    }
    (lines, rest.join("\n").trim().to_string())
}

fn license_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_uppercase())
                .unwrap_or_default();
            ["LICENSE", "LICENCE", "COPYING", "UNLICENSE", "COPYRIGHT"]
                .iter()
                .any(|prefix| name.starts_with(prefix))
        })
        .collect();
    files.sort();
    files
}

fn read_texts(dir: &Path, notice: &mut Notice) {
    let mut seen = BTreeSet::new();
    for file in license_files(dir) {
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        let (copyright, rest) = split_copyright(&text);
        for line in copyright {
            if seen.insert(line.clone()) {
                notice.copyright.push(line);
            }
        }
        if !rest.is_empty() {
            notice.texts.push(rest);
        }
    }
}

/// Every non-workspace crate the shipped binaries link, on any target.
pub fn rust_notices(metadata: &serde_json::Value) -> Result<Vec<Notice>, String> {
    let packages = metadata["packages"]
        .as_array()
        .ok_or("cargo metadata has no packages")?;
    let by_id: BTreeMap<&str, &serde_json::Value> = packages
        .iter()
        .filter_map(|p| Some((p["id"].as_str()?, p)))
        .collect();
    let nodes: BTreeMap<&str, &serde_json::Value> = metadata["resolve"]["nodes"]
        .as_array()
        .ok_or("cargo metadata has no resolve graph")?
        .iter()
        .filter_map(|n| Some((n["id"].as_str()?, n)))
        .collect();
    let mut todo: Vec<&str> = packages
        .iter()
        .filter(|p| p["source"].is_null())
        .filter(|p| RUST_ROOTS.contains(&p["name"].as_str().unwrap_or("")))
        .filter_map(|p| p["id"].as_str())
        .collect();
    let mut reached = BTreeSet::new();
    while let Some(id) = todo.pop() {
        if !reached.insert(id) {
            continue;
        }
        let deps = nodes.get(id).and_then(|n| n["deps"].as_array());
        for dep in deps.into_iter().flatten() {
            let normal = dep["dep_kinds"]
                .as_array()
                .is_some_and(|kinds| kinds.iter().any(|k| k["kind"].is_null()));
            if normal && let Some(pkg) = dep["pkg"].as_str() {
                todo.push(pkg);
            }
        }
    }
    let mut out = Vec::new();
    for id in reached {
        let Some(p) = by_id.get(id) else { continue };
        if p["source"].is_null() {
            continue;
        }
        let field = |k: &str| p[k].as_str().unwrap_or("").to_string();
        let name = field("name");
        let version = field("version");
        let source = match p["repository"].as_str() {
            Some(r) if !r.is_empty() => r.to_string(),
            _ => format!("https://crates.io/crates/{name}/{version}"),
        };
        let mut notice = Notice {
            ecosystem: "Rust",
            license: p["license"].as_str().unwrap_or("UNKNOWN").to_string(),
            name,
            version,
            source,
            copyright: Vec::new(),
            texts: Vec::new(),
        };
        if let Some(dir) = p["manifest_path"]
            .as_str()
            .and_then(|m| Path::new(m).parent())
        {
            read_texts(dir, &mut notice);
        }
        if notice.copyright.is_empty()
            && let Some(authors) = p["authors"].as_array()
        {
            let names: Vec<&str> = authors.iter().filter_map(|a| a.as_str()).collect();
            if !names.is_empty() {
                notice
                    .copyright
                    .push(format!("Authors: {}", names.join(", ")));
            }
        }
        out.push(notice);
    }
    Ok(out)
}

fn read_json(path: &Path) -> Result<serde_json::Value, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Node's lookup: `node_modules/<name>` in `from` and each folder above it, up to `root`.
fn resolve_package(root: &Path, from: &Path, name: &str) -> Option<PathBuf> {
    let mut dir = Some(from);
    while let Some(d) = dir {
        let candidate = d.join("node_modules").join(name);
        if candidate.join("package.json").is_file() {
            return Some(candidate);
        }
        if d == root {
            break;
        }
        dir = d.parent();
    }
    None
}

fn npm_notice(dir: &Path, json: &serde_json::Value) -> Notice {
    let field = |k: &str| json[k].as_str().unwrap_or("").to_string();
    let name = field("name");
    let version = field("version");
    let repo = match &json["repository"] {
        serde_json::Value::String(s) => s.clone(),
        v => v["url"].as_str().unwrap_or("").to_string(),
    };
    let repo = repo
        .trim_start_matches("git+")
        .trim_end_matches(".git")
        .replace("git://", "https://")
        .replace("ssh://git@", "https://");
    let source = if repo.starts_with("https://") {
        repo
    } else {
        format!("https://www.npmjs.com/package/{name}/v/{version}")
    };
    let license = match &json["license"] {
        serde_json::Value::String(s) => s.clone(),
        v => v["type"].as_str().unwrap_or("UNKNOWN").to_string(),
    };
    let mut notice = Notice {
        ecosystem: "npm",
        name,
        version,
        license,
        source,
        copyright: Vec::new(),
        texts: Vec::new(),
    };
    read_texts(dir, &mut notice);
    if notice.copyright.is_empty() {
        let author = match &json["author"] {
            serde_json::Value::String(s) => s.clone(),
            v => v["name"].as_str().unwrap_or("").to_string(),
        };
        if !author.is_empty() {
            notice.copyright.push(format!("Author: {author}"));
        }
    }
    notice
}

/// The UI's production dependencies, followed through the installed packages, and the Agent
/// SDK that the sidecar ships. The SDK's platform packages are not shipped.
pub fn npm_notices(root: &Path) -> Result<Vec<Notice>, String> {
    let ui = root.join("app/ui");
    let manifest = read_json(&ui.join("package.json"))?;
    let mut todo: Vec<(PathBuf, String)> = manifest["dependencies"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, _)| (ui.clone(), name.clone()))
        .collect();
    todo.push((root.join("sidecar"), SDK.to_string()));
    let mut seen: BTreeMap<PathBuf, Notice> = BTreeMap::new();
    while let Some((from, name)) = todo.pop() {
        let Some(dir) = resolve_package(root, &from, &name) else {
            return Err(format!("{name} is not installed; run `npm ci`"));
        };
        if seen.contains_key(&dir) {
            continue;
        }
        let json = read_json(&dir.join("package.json"))?;
        seen.insert(dir.clone(), npm_notice(&dir, &json));
        if name == SDK {
            continue;
        }
        let required = json["dependencies"].as_object().into_iter().flatten();
        let optional: BTreeSet<&String> = json["optionalDependencies"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(n, _)| n)
            .collect();
        for (dep, _) in required {
            if optional.contains(dep) && resolve_package(root, &dir, dep).is_none() {
                continue;
            }
            todo.push((dir.clone(), dep.clone()));
        }
    }
    Ok(seen.into_values().collect())
}

/// The generated section, between the markers.
pub fn render(mut notices: Vec<Notice>) -> String {
    notices.sort();
    notices
        .dedup_by(|a, b| a.ecosystem == b.ecosystem && a.name == b.name && a.version == b.version);
    let mut texts: Vec<String> = Vec::new();
    let mut keys: BTreeMap<String, usize> = BTreeMap::new();
    let mut refs: Vec<Vec<usize>> = Vec::new();
    for n in &notices {
        let mut mine = Vec::new();
        for t in &n.texts {
            let key = t.split_whitespace().collect::<Vec<_>>().join(" ");
            let id = *keys.entry(key).or_insert_with(|| {
                texts.push(t.clone());
                texts.len()
            });
            if !mine.contains(&id) {
                mine.push(id);
            }
        }
        refs.push(mine);
    }
    let mut out = String::new();
    out.push_str(START);
    out.push_str("\n\n");
    out.push_str(
        "Generated by `cargo xtask notices` from cargo metadata and the installed npm packages;\n\
         do not edit by hand.\n",
    );
    let rust = notices.iter().filter(|n| n.ecosystem == "Rust").count();
    out.push_str(&format!(
        "It lists {rust} Rust crates and {} npm packages.\n",
        notices.len() - rust
    ));
    for (ecosystem, heading) in [("Rust", "Rust crates"), ("npm", "npm packages")] {
        out.push_str(&format!("\n### {heading}\n"));
        for (n, mine) in notices
            .iter()
            .zip(&refs)
            .filter(|(n, _)| n.ecosystem == ecosystem)
        {
            out.push_str(&format!("\n#### {} {}\n\n", n.name, n.version));
            out.push_str(&format!("- License: {}\n", n.license));
            out.push_str(&format!("- Source: <{}>\n", n.source));
            if n.license.contains("MPL-2.0") {
                out.push_str(
                    "- Used unmodified under the MPL-2.0; its source code is available at the \
                     address above.\n",
                );
            }
            if !mine.is_empty() {
                let list: Vec<String> = mine
                    .iter()
                    .map(|i| format!("[{i}](#license-text-{i})"))
                    .collect();
                out.push_str(&format!("- License text: {}\n", list.join(", ")));
            }
            if !n.copyright.is_empty() {
                out.push_str("\n```text\n");
                for line in &n.copyright {
                    out.push_str(line);
                    out.push('\n');
                }
                out.push_str("```\n");
            }
        }
    }
    out.push_str("\n### License texts\n");
    for (i, t) in texts.iter().enumerate() {
        let i = i + 1;
        out.push_str(&format!("\n#### License text {i}\n\n````text\n{t}\n````\n"));
    }
    out.push('\n');
    out.push_str(END);
    out
}

/// `current` with the generated section replaced, or `None` when the markers are missing.
pub fn splice(current: &str, section: &str) -> Option<String> {
    let current = current.replace("\r\n", "\n");
    let start = current.find(START)?;
    let end = current.find(END)? + END.len();
    if end < start {
        return None;
    }
    Some(format!("{}{section}{}", &current[..start], &current[end..]))
}

/// The notices file as it should be now.
pub fn expected(root: &Path) -> Result<(String, String), String> {
    let path = root.join(NOTICES);
    let current = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let metadata = crate::bundle::output(
        root,
        "cargo",
        &["metadata", "--format-version", "1", "--locked"],
    )?;
    let metadata: serde_json::Value =
        serde_json::from_str(&metadata).map_err(|e| format!("cargo metadata JSON: {e}"))?;
    let mut notices = rust_notices(&metadata)?;
    notices.extend(npm_notices(root)?);
    let updated = splice(&current, &render(notices))
        .ok_or_else(|| format!("{NOTICES} lacks the {START} / {END} markers"))?;
    Ok((current.replace("\r\n", "\n"), updated))
}
