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
pub fn fragment_paths(fragments_dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(fragments_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && fragment_kind(p).is_some())
        .collect();
    paths.sort();
    paths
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

pub fn assemble_changelog(
    fragments_dir: &Path,
    version: &str,
    date: &str,
    changelog: &str,
) -> String {
    let fragments = fragment_paths(fragments_dir);
    let mut sections = Vec::new();
    for (kind, heading) in KINDS {
        let mut body = String::new();
        for path in fragments.iter().filter(|p| fragment_kind(p) == Some(kind)) {
            let text = fs::read_to_string(path)
                .unwrap_or_default()
                .replace("\r\n", "\n");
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
    if rest.is_empty() {
        format!("{head}\n{release}")
    } else {
        format!("{head}\n{release}\n{rest}")
    }
}
