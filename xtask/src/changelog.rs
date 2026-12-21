use std::fs;
use std::path::{Path, PathBuf};

const KINDS: [(&str, &str); 5] = [
    ("added", "Added"),
    ("changed", "Changed"),
    ("fixed", "Fixed"),
    ("removed", "Removed"),
    ("security", "Security"),
];

const UNRELEASED: &str = "## [Unreleased]";

/// Fragment files `<name>.<kind>.md` with a known kind, sorted by file name.
pub fn fragment_paths(fragments_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries =
        fs::read_dir(fragments_dir).map_err(|e| format!("{}: {e}", fragments_dir.display()))?;
    let mut paths = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|e| format!("{}: {e}", fragments_dir.display()))?
            .path();
        if path.is_file() && fragment_kind(&path).is_some() {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

fn fragment_kind(path: &Path) -> Option<&'static str> {
    let name = path.file_name()?.to_str()?;
    let stem = name.strip_suffix(".md")?;
    let (base, kind) = stem.rsplit_once('.')?;
    if base.is_empty() {
        return None;
    }
    KINDS.iter().find(|(k, _)| *k == kind).map(|(k, _)| *k)
}

/// Infallible form of [`try_assemble_changelog`], kept for callers with known-good fragments.
///
/// # Panics
///
/// When the fragments directory or a fragment cannot be read.
pub fn assemble_changelog(
    fragments_dir: &Path,
    version: &str,
    date: &str,
    changelog: &str,
) -> String {
    try_assemble_changelog(fragments_dir, version, date, changelog)
        .unwrap_or_else(|e| panic!("cannot assemble the changelog: {e}"))
}

/// The new CHANGELOG text; fails, naming the file, when any fragment cannot be read.
pub fn try_assemble_changelog(
    fragments_dir: &Path,
    version: &str,
    date: &str,
    changelog: &str,
) -> Result<String, String> {
    let mut fragments = Vec::new();
    for path in fragment_paths(fragments_dir)? {
        let text = fs::read_to_string(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .replace("\r\n", "\n");
        fragments.push((fragment_kind(&path), text));
    }
    let mut sections = Vec::new();
    for (kind, heading) in KINDS {
        let mut body = String::new();
        for (_, text) in fragments.iter().filter(|(k, _)| *k == Some(kind)) {
            let text = text.trim_matches('\n');
            if text.is_empty() {
                continue;
            }
            body.push_str(text);
            body.push('\n');
        }
        if !body.is_empty() {
            sections.push(format!("### {heading}\n\n{body}"));
        }
    }
    let release = format!("## [{version}] - {date}\n\n{}", sections.join("\n"));

    let changelog = changelog.replace("\r\n", "\n");
    let (head, rest) = match changelog.find(UNRELEASED) {
        Some(at) => {
            let line_end = changelog[at..]
                .find('\n')
                .map_or(changelog.len(), |i| at + i + 1);
            let (head, rest) = changelog.split_at(line_end);
            let head = if head.ends_with('\n') {
                head.to_string()
            } else {
                format!("{head}\n")
            };
            (head, rest.trim_start_matches('\n').to_string())
        }
        None => {
            let base = changelog.trim_end_matches('\n');
            let sep = if base.is_empty() { "" } else { "\n\n" };
            (format!("{base}{sep}{UNRELEASED}\n"), String::new())
        }
    };
    Ok(if rest.is_empty() {
        format!("{head}\n{release}")
    } else {
        format!("{head}\n{release}\n{rest}")
    })
}
