use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;
use toml::{Table, Value};

use crate::references::{Finding, tracked_files, tracked_text};

const SECTION: &str = "## Unsafe code";
const COLUMNS: [&str; 3] = ["Crate", "Files", "Reason"];
const EXCEPTION_CLIPPY: [&str; 2] = [
    "undocumented_unsafe_blocks",
    "multiple_unsafe_ops_per_block",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exception {
    pub krate: String,
    pub files: Vec<String>,
    pub reason: String,
}

fn unsafe_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\bunsafe_code\b|\bunsafe\s*(?:\{|(?:fn|impl|extern|trait)\b)")
            .expect("unsafe rule")
    })
}

fn cells(row: &str) -> Vec<String> {
    let row = row.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let row = row.strip_suffix('|').unwrap_or(row);
    row.split('|').map(|c| c.trim().to_string()).collect()
}

fn unquote(cell: &str) -> String {
    cell.trim().trim_matches('`').trim().to_string()
}

pub fn exceptions(agents_md: &str) -> Result<Vec<Exception>, String> {
    let mut lines = agents_md.lines().skip_while(|l| l.trim_end() != SECTION);
    if lines.next().is_none() {
        return Err(format!("AGENTS.md has no \"{SECTION}\" section"));
    }
    let mut fenced = false;
    let mut rows: Vec<Vec<String>> = Vec::new();
    for line in lines {
        let start = line.trim_start();
        if start.starts_with("```") || start.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if line.starts_with("# ") || line.starts_with("## ") {
            break;
        }
        if start.starts_with('|') {
            rows.push(cells(line));
        }
    }
    let Some((header, body)) = rows.split_first() else {
        return Ok(Vec::new());
    };
    if header.iter().map(String::as_str).ne(COLUMNS) {
        return Err(format!(
            "AGENTS.md: the \"{SECTION}\" table's columns are not {}",
            COLUMNS.join(", ")
        ));
    }
    let separator = |row: &Vec<String>| {
        row.iter()
            .all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':'))
    };
    body.iter()
        .filter(|row| !separator(row))
        .map(|row| match row.as_slice() {
            [krate, files, reason] => Ok(Exception {
                krate: unquote(krate),
                files: files
                    .split(',')
                    .map(unquote)
                    .filter(|f| !f.is_empty())
                    .collect(),
                reason: reason.clone(),
            }),
            _ => Err(format!(
                "AGENTS.md: a row of the \"{SECTION}\" table does not have three cells"
            )),
        })
        .collect()
}

fn table<'a>(root: &'a Table, keys: &[&str]) -> Option<&'a Table> {
    keys.iter()
        .try_fold(root, |t, k| t.get(*k).and_then(Value::as_table))
}

fn crate_name(path: &str, manifest: Option<&Table>) -> String {
    manifest
        .and_then(|m| table(m, &["package"]))
        .and_then(|p| p.get("name"))
        .and_then(Value::as_str)
        .map(String::from)
        .unwrap_or_else(|| {
            let folder = path.rsplit_once('/').map_or("", |(dir, _)| dir);
            folder.rsplit('/').next().unwrap_or(folder).to_string()
        })
}

/// The `[lints]` an excepted crate must hold, from the workspace's own tables.
fn exception_lints(workspace: &Table) -> Option<(Table, Table)> {
    let lints = table(workspace, &["workspace", "lints"])?;
    let mut rust = lints.get("rust")?.as_table()?.clone();
    rust.insert("unsafe_code".into(), Value::String("deny".into()));
    let mut clippy = lints.get("clippy")?.as_table()?.clone();
    for lint in EXCEPTION_CLIPPY {
        clippy.insert(lint.into(), Value::String("deny".into()));
    }
    Some((rust, clippy))
}

fn follows_exception(manifest: &Table, workspace: &Table) -> bool {
    let (Some(lints), Some((rust, clippy))) =
        (table(manifest, &["lints"]), exception_lints(workspace))
    else {
        return false;
    };
    !lints.contains_key("workspace")
        && lints.get("rust").and_then(Value::as_table) == Some(&rust)
        && lints.get("clippy").and_then(Value::as_table) == Some(&clippy)
}

fn forbids_unsafe_code(workspace: &Table) -> bool {
    let level =
        table(workspace, &["workspace", "lints", "rust"]).and_then(|r| r.get("unsafe_code"));
    let level = match level {
        Some(Value::Table(t)) => t.get("level"),
        other => other,
    };
    level.and_then(Value::as_str) == Some("forbid")
}

/// Every crate outside the exceptions relies on this lint, so the step checks it is still `forbid`.
fn workspace_findings(workspace_manifest: &str) -> Vec<Finding> {
    if workspace_manifest
        .parse::<Table>()
        .is_ok_and(|ws| forbids_unsafe_code(&ws))
    {
        return Vec::new();
    }
    let lines: Vec<String> = workspace_manifest
        .lines()
        .map(|l| l.chars().filter(|c| !c.is_whitespace()).collect())
        .collect();
    let line = lines
        .iter()
        .position(|l| l.starts_with("unsafe_code="))
        .or_else(|| lines.iter().position(|l| l == "[workspace.lints.rust]"))
        .map_or(1, |i| i + 1);
    vec![Finding {
        path: "Cargo.toml".to_string(),
        line,
        rule: "workspace unsafe_code is not forbid".to_string(),
    }]
}

pub fn manifest_findings(
    path: &str,
    manifest: &str,
    workspace_manifest: &str,
    excepted: bool,
) -> Vec<Finding> {
    let parsed = manifest.parse::<Table>().ok();
    let name = crate_name(path, parsed.as_ref());
    let ok = match (&parsed, excepted) {
        (None, _) => false,
        (Some(m), false) => {
            table(m, &["lints"])
                .and_then(|l| l.get("workspace"))
                .and_then(Value::as_bool)
                == Some(true)
        }
        (Some(m), true) => workspace_manifest
            .parse::<Table>()
            .is_ok_and(|ws| follows_exception(m, &ws)),
    };
    if ok {
        return Vec::new();
    }
    let rule = if excepted {
        format!("{name}: lints differ from the exception's")
    } else {
        format!("{name}: not on the workspace lints")
    };
    vec![Finding {
        path: path.to_string(),
        line: 1,
        rule,
    }]
}

pub fn unsafe_findings(path: &str, text: &str, files: &[String]) -> Vec<Finding> {
    if files.iter().any(|f| f == path) {
        return Vec::new();
    }
    text.lines()
        .enumerate()
        .filter(|(_, line)| unsafe_re().is_match(line))
        .map(|(index, _)| Finding {
            path: path.to_string(),
            line: index + 1,
            rule: "unsafe code outside an exception".to_string(),
        })
        .collect()
}

fn wildcard(pattern: &[u8], name: &[u8]) -> bool {
    match (pattern.split_first(), name.split_first()) {
        (None, None) => true,
        (Some((b'*', rest)), _) => {
            wildcard(rest, name) || (!name.is_empty() && wildcard(pattern, &name[1..]))
        }
        (Some((b'?', rest)), Some((_, tail))) => wildcard(rest, tail),
        (Some((p, rest)), Some((n, tail))) => p == n && wildcard(rest, tail),
        _ => false,
    }
}

fn expand(root: &Path, glob: &str) -> Vec<String> {
    let mut found = vec![String::new()];
    for segment in glob.split('/').filter(|s| !s.is_empty() && *s != ".") {
        let mut next = Vec::new();
        for base in &found {
            let join = |name: &str| {
                if base.is_empty() {
                    name.to_string()
                } else {
                    format!("{base}/{name}")
                }
            };
            if !segment.contains(['*', '?']) {
                next.push(join(segment));
                continue;
            }
            let Ok(entries) = std::fs::read_dir(root.join(base)) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if entry.path().is_dir() && wildcard(segment.as_bytes(), name.as_bytes()) {
                    next.push(join(&name));
                }
            }
        }
        found = next;
    }
    found
}

fn read(root: &Path, path: &str) -> Result<String, String> {
    std::fs::read_to_string(root.join(path)).map_err(|e| format!("{path}: {e}"))
}

fn workspace_list<'a>(workspace: &'a Table, key: &str) -> Vec<&'a str> {
    table(workspace, &["workspace"])
        .and_then(|w| w.get(key))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// Member folders, relative to the root, from the root manifest's `[workspace] members` globs.
pub fn members(root: &Path) -> Result<Vec<String>, String> {
    let workspace = read(root, "Cargo.toml")?
        .parse::<Table>()
        .map_err(|e| format!("Cargo.toml: {e}"))?;
    let excluded: Vec<String> = workspace_list(&workspace, "exclude")
        .into_iter()
        .flat_map(|g| expand(root, g))
        .collect();
    let mut found: Vec<String> = workspace_list(&workspace, "members")
        .into_iter()
        .flat_map(|g| expand(root, g))
        .filter(|m| !m.is_empty() && root.join(m).join("Cargo.toml").is_file())
        .filter(|m| {
            !excluded.iter().any(|e| {
                m == e
                    || m.strip_prefix(e.as_str())
                        .is_some_and(|r| r.starts_with('/'))
            })
        })
        .collect();
    found.sort();
    found.dedup();
    Ok(found)
}

fn row_line(agents_md: &str, krate: &str) -> usize {
    agents_md
        .lines()
        .position(|l| {
            l.trim_start().starts_with('|')
                && cells(l).first().map(|c| unquote(c)).as_deref() == Some(krate)
        })
        .map_or(1, |i| i + 1)
}

pub fn scan(root: &Path) -> Result<Vec<Finding>, String> {
    let agents_md = read(root, "AGENTS.md")?;
    let excepted = exceptions(&agents_md)?;
    let workspace = read(root, "Cargo.toml")?;
    let tracked = tracked_files(root)?;
    let mut found = workspace_findings(&workspace);
    let mut names = Vec::new();
    for member in members(root)? {
        let path = format!("{member}/Cargo.toml");
        let manifest = read(root, &path)?;
        let name = crate_name(&path, manifest.parse::<Table>().ok().as_ref());
        let exception = excepted.iter().find(|e| e.krate == name);
        found.extend(manifest_findings(
            &path,
            &manifest,
            &workspace,
            exception.is_some(),
        ));
        if let Some(exception) = exception {
            let prefix = format!("{member}/");
            for file in tracked
                .iter()
                .filter(|f| f.starts_with(&prefix) && f.ends_with(".rs"))
            {
                if let Some(text) = tracked_text(root, file) {
                    found.extend(unsafe_findings(file, &text, &exception.files));
                }
            }
        }
        names.push(name);
    }
    for exception in excepted.iter().filter(|e| !names.contains(&e.krate)) {
        found.push(Finding {
            path: "AGENTS.md".to_string(),
            line: row_line(&agents_md, &exception.krate),
            rule: format!("{}: no such crate", exception.krate),
        });
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_inside_a_code_block_does_not_end_the_section() {
        let md = "## Unsafe code\n\n```sh\n# a shell comment\n| not | a | row |\n```\n\n\
                  | Crate | Files | Reason |\n| --- | --- | --- |\n| `w` | `w/src/a.rs` | why |\n\n\
                  ## Next\n\n| `x` | `x.rs` | no |\n";
        let found = exceptions(md).expect("exceptions");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].krate, "w");
    }

    #[test]
    fn excluded_paths_drop_the_members_under_them() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let manifest = "[workspace]\nmembers = [\"crates/*\", \"crates/old/*\"]\n\
                        exclude = [\"crates/old\", \"crates/b\"]\n";
        std::fs::write(root.join("Cargo.toml"), manifest).expect("write");
        for member in ["crates/a", "crates/b", "crates/bc", "crates/old/x"] {
            std::fs::create_dir_all(root.join(member)).expect("mkdir");
            std::fs::write(root.join(member).join("Cargo.toml"), "").expect("write");
        }
        assert_eq!(members(root).expect("members"), ["crates/a", "crates/bc"]);
    }
}
