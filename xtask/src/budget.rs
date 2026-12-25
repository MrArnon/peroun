use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::GzEncoder;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub path: String,
    pub gzip_bytes: u64,
    pub initial: bool,
}

fn gzip_len(bytes: &[u8]) -> Result<u64, String> {
    let mut enc = GzEncoder::new(Vec::new(), Compression::best());
    enc.write_all(bytes).map_err(|e| e.to_string())?;
    let out = enc.finish().map_err(|e| e.to_string())?;
    Ok(out.len() as u64)
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() {
            collect(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=");
    let at = tag.find(&needle)? + needle.len();
    let rest = &tag[at..];
    let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let rest = &rest[1..];
    Some(&rest[..rest.find(quote)?])
}

fn initial_refs(html: &str) -> BTreeSet<String> {
    let mut refs = BTreeSet::new();
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        let Some(len) = rest[open..].find('>') else {
            break;
        };
        let tag = &rest[open..open + len];
        rest = &rest[open + len..];
        let target = if tag.starts_with("<script") {
            attr(tag, "src")
        } else if tag.starts_with("<link")
            && matches!(attr(tag, "rel"), Some("stylesheet" | "modulepreload"))
        {
            attr(tag, "href")
        } else {
            None
        };
        if let Some(t) = target {
            let t = t.split(['?', '#']).next().unwrap_or(t);
            refs.insert(
                t.trim_start_matches("./")
                    .trim_start_matches('/')
                    .to_string(),
            );
        }
    }
    refs
}

/// Measures every `.js`, `.mjs` and `.css` file under `dist`, marking the ones `index.html` loads
/// up front.
pub fn measure(dist: &Path) -> Result<Vec<Chunk>, String> {
    let index = dist.join("index.html");
    let html = fs::read_to_string(&index).map_err(|e| format!("{}: {e}", index.display()))?;
    let initial = initial_refs(&html);
    let mut files = Vec::new();
    collect(dist, &mut files)?;
    files.sort();
    let mut chunks = Vec::new();
    for file in files {
        let ext = file.extension().and_then(|e| e.to_str());
        if !matches!(ext, Some("js" | "mjs" | "css")) {
            continue;
        }
        let rel = file
            .strip_prefix(dist)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        chunks.push(Chunk {
            gzip_bytes: gzip_len(&bytes)?,
            initial: initial.contains(&rel),
            path: rel,
        });
    }
    Ok(chunks)
}

/// Fails with a line per initial chunk whose gzip size exceeds its budget (KB = 1024 bytes).
pub fn check(chunks: &[Chunk], js_kb: u32, css_kb: u32) -> Result<(), String> {
    for (ext, kind) in [(".js", "JavaScript"), (".css", "CSS")] {
        if !chunks.iter().any(|c| c.initial && c.path.ends_with(ext)) {
            return Err(format!(
                "no initial {kind} chunk found in index.html; the budget would measure nothing"
            ));
        }
    }
    let mut over = Vec::new();
    for c in chunks.iter().filter(|c| c.initial) {
        let limit_kb = if c.path.ends_with(".css") {
            css_kb
        } else {
            js_kb
        };
        if c.gzip_bytes > u64::from(limit_kb) * 1024 {
            over.push(format!(
                "  {}: {:.1} KB gzip exceeds {limit_kb} KB",
                c.path,
                c.gzip_bytes as f64 / 1024.0
            ));
        }
    }
    if over.is_empty() {
        Ok(())
    } else {
        Err(format!("bundle over budget:\n{}", over.join("\n")))
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Reads `<dir>/<Name>.json` files (`{ "kb": <positive integer> }`) as lazy chunk budgets, in
/// name order. A missing folder has no budgets.
pub fn lazy_budgets(dir: &Path) -> Result<Vec<(String, u32)>, String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", dir.display())),
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json") {
            files.push(path);
        }
    }
    files.sort();
    let mut budgets = Vec::new();
    for path in files {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("{}: file name is not valid text", path.display()))?
            .to_string();
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let kb = value
            .get("kb")
            .and_then(serde_json::Value::as_u64)
            .filter(|kb| *kb > 0)
            .and_then(|kb| u32::try_from(kb).ok())
            .ok_or_else(|| {
                format!(
                    "{}: expected {{ \"kb\": <positive whole number> }}",
                    path.display()
                )
            })?;
        budgets.push((name, kb));
    }
    Ok(budgets)
}

/// [`lazy_budgets`] for the repository's own folder, which always has some: a missing or empty
/// folder would turn the lazy chunk gate off without a failure.
pub fn required_lazy_budgets(dir: &Path) -> Result<Vec<(String, u32)>, String> {
    if !dir.is_dir() {
        return Err(format!("{}: lazy chunk budgets are missing", dir.display()));
    }
    let budgets = lazy_budgets(dir)?;
    if budgets.is_empty() {
        return Err(format!("{}: no lazy chunk budgets", dir.display()));
    }
    Ok(budgets)
}

fn is_script(path: &str) -> bool {
    path.ends_with(".js") || path.ends_with(".mjs")
}

/// Whether the file at `path` belongs to the budget `name`: `<name>-<hash>` or exactly `<name>`,
/// as `.js` or `.mjs`.
pub fn budget_matches(path: &str, name: &str) -> bool {
    let file = file_name(path);
    let Some(stem) = file
        .strip_suffix(".mjs")
        .or_else(|| file.strip_suffix(".js"))
    else {
        return false;
    };
    stem == name
        || stem
            .strip_prefix(name)
            .is_some_and(|rest| rest.len() > 1 && rest.starts_with('-'))
}

/// Fails on a lazy chunk over its budget, on a budgeted chunk that loads up front, and on any
/// lazy script that no budget names. A budget whose chunk is not built passes; the report lists
/// every budget's state.
pub fn check_lazy(chunks: &[Chunk], budgets: &[(&str, u32)]) -> Result<Vec<String>, String> {
    let mut errors = Vec::new();
    let mut report = Vec::new();
    for (name, limit_kb) in budgets {
        let (name, limit_kb) = (*name, *limit_kb);
        let found: Vec<&Chunk> = chunks
            .iter()
            .filter(|c| budget_matches(&c.path, name))
            .collect();
        if found.is_empty() {
            report.push(format!("{name}: not built"));
            continue;
        }
        if found.iter().any(|c| c.initial) {
            errors.push(format!("{name} must load lazily"));
            continue;
        }
        let bytes: u64 = found.iter().map(|c| c.gzip_bytes).sum();
        if bytes > u64::from(limit_kb) * 1024 {
            errors.push(format!(
                "{name} is {:.1} KB, over its {limit_kb} KB budget",
                bytes as f64 / 1024.0
            ));
        } else {
            report.push(format!(
                "{name}: {:.1} KB of {limit_kb} KB",
                bytes as f64 / 1024.0
            ));
        }
    }
    for c in chunks.iter().filter(|c| !c.initial && is_script(&c.path)) {
        if !budgets.iter().any(|(n, _)| budget_matches(&c.path, n)) {
            errors.push(format!("{}: lazy chunk without a budget", c.path));
        }
    }
    if errors.is_empty() {
        Ok(report)
    } else {
        Err(errors.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(path: &str, initial: bool) -> Chunk {
        Chunk {
            path: path.into(),
            gzip_bytes: 10,
            initial,
        }
    }

    #[test]
    fn check_fails_without_initial_chunks() {
        let none = [chunk("a.js", false), chunk("a.css", false)];
        assert!(check(&none, 170, 20).unwrap_err().contains("JavaScript"));
        let no_css = [chunk("a.js", true), chunk("a.css", false)];
        assert!(check(&no_css, 170, 20).unwrap_err().contains("CSS"));
        let ok = [chunk("a.js", true), chunk("a.css", true)];
        check(&ok, 170, 20).unwrap();
    }

    #[test]
    fn modulepreload_links_are_initial() {
        let refs = initial_refs(
            r#"<script type="module" src="/assets/i.js"></script>
<link rel="modulepreload" crossorigin href="/assets/vendor.js">
<link rel="stylesheet" href="/assets/i.css">
<link rel="icon" href="/favicon.svg">"#,
        );
        let want: BTreeSet<String> = ["assets/i.js", "assets/vendor.js", "assets/i.css"]
            .map(String::from)
            .into();
        assert_eq!(refs, want);
    }

    #[test]
    fn fractional_budget_asks_for_a_whole_number() {
        let dir = std::env::temp_dir().join(format!("lazy-frac-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Half.json"), r#"{ "kb": 12.5 }"#).unwrap();
        let err = lazy_budgets(&dir).unwrap_err();
        fs::remove_dir_all(&dir).unwrap();
        assert!(
            err.contains("Half.json") && err.contains("positive whole number"),
            "{err}"
        );
    }
}
