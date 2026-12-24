//! Parses the marketplace list output.

use std::fmt;

use serde_json::{Map, Value};

use crate::command::{Name, hide_userinfo};
use crate::plugins::lines;
use crate::text::clean_line;

const MAX_SOURCE: usize = 2048;
const MAX_ITEMS: usize = 10_000;

#[derive(Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Marketplace {
    pub name: String,
    pub source: String,
    pub kind: SourceKind,
    pub plugins: Option<u32>,
}

impl fmt::Debug for Marketplace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Marketplace")
            .field("name", &self.name)
            .field("source", &hide_userinfo(&self.source))
            .field("kind", &self.kind)
            .field("plugins", &self.plugins)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
    GitHub,
    Git,
    Directory,
    File,
    Url,
    Other,
}

/// Reads `plugin marketplace list`, as JSON when the output starts with `[`, else as text.
pub fn parse_marketplace_list(stdout: &str) -> Vec<Marketplace> {
    let trimmed = stdout.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if trimmed.starts_with('[') {
        parse_json(trimmed)
    } else {
        parse_text(stdout)
    }
}

fn parse_json(json: &str) -> Vec<Marketplace> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(Value::as_object)
        .filter_map(json_entry)
        .take(MAX_ITEMS)
        .collect()
}

fn json_entry(map: &Map<String, Value>) -> Option<Marketplace> {
    let string = |key: &str| map.get(key).and_then(Value::as_str);
    let name = Name::parse(string("name")?).ok()?;
    let shown = ["repo", "url", "path"]
        .iter()
        .find_map(|k| string(k))
        .map(|s| clean_line(s, MAX_SOURCE))
        .unwrap_or_default();
    let kind = match string("source").map(str::to_ascii_lowercase).as_deref() {
        Some("directory") => SourceKind::Directory,
        Some("url") => SourceKind::Url,
        Some("github") => SourceKind::GitHub,
        Some("git") => SourceKind::Git,
        Some("file") => SourceKind::File,
        _ => source_kind(&shown),
    };
    Some(Marketplace {
        name: name.as_str().to_string(),
        source: shown,
        kind,
        plugins: None,
    })
}

fn parse_text(text: &str) -> Vec<Marketplace> {
    let mut out = Vec::new();
    let mut pending: Option<String> = None;
    for raw in lines(text) {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('\u{276f}') {
            pending = Name::parse(name.trim())
                .ok()
                .map(|n| n.as_str().to_string());
            continue;
        }
        let name = pending.take();
        if let (Some(name), Some(rest)) = (name, line.strip_prefix("Source:"))
            && let Some(entry) = text_entry(name, rest.trim())
        {
            out.push(entry);
            if out.len() == MAX_ITEMS {
                break;
            }
        }
    }
    out
}

/// `Folder (/home/demo/market)`; a `Built in (…)` entry gives nothing.
fn text_entry(name: String, rest: &str) -> Option<Marketplace> {
    let open = rest.find('(')?;
    let close = rest.rfind(')').filter(|&c| c > open)?;
    let source = clean_line(&rest[open + 1..close], MAX_SOURCE);
    let kind = match rest[..open].trim().to_ascii_lowercase().as_str() {
        "built in" | "built-in" | "builtin" => return None,
        "folder" | "directory" => SourceKind::Directory,
        "url" => SourceKind::Url,
        "github" => SourceKind::GitHub,
        "git" => SourceKind::Git,
        "file" => SourceKind::File,
        _ => source_kind(&source),
    };
    Some(Marketplace {
        name,
        source,
        kind,
        plugins: None,
    })
}

/// Guesses the kind of a marketplace source from its spelling.
pub fn source_kind(source: &str) -> SourceKind {
    let lower = source.to_ascii_lowercase();
    let json = lower.ends_with(".json");
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return if json {
            SourceKind::Url
        } else {
            SourceKind::Git
        };
    }
    if lower.starts_with("ssh://") || lower.starts_with("git@") {
        return SourceKind::Git;
    }
    if is_path(source) {
        return if json {
            SourceKind::File
        } else {
            SourceKind::Directory
        };
    }
    if is_github(source) {
        return SourceKind::GitHub;
    }
    SourceKind::Other
}

fn is_path(s: &str) -> bool {
    let b = s.as_bytes();
    let drive =
        b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/');
    drive
        || ["/", "./", "../", ".\\", "..\\", "~"]
            .iter()
            .any(|p| s.starts_with(p))
}

/// `owner/repo` with an optional `#ref`.
fn is_github(s: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    };
    let (repo, reference) = match s.split_once('#') {
        Some((repo, reference)) => (repo, Some(reference)),
        None => (s, None),
    };
    let Some((owner, name)) = repo.split_once('/') else {
        return false;
    };
    part(owner) && part(name) && reference.is_none_or(part)
}
