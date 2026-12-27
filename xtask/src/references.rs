use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use regex::Regex;

pub const SKIPPED: &[&str] = &["Cargo.lock", "package-lock.json", "THIRD_PARTY_NOTICES.md"];
pub const ALLOWED_EMAILS: &[&str] = &[
    "max.polyakov.vrn@gmail.com",
    "noreply@anthropic.com",
    "a@b.io",
    "me@corp.com",
];
pub const FILE_EXTENSIONS: &[&str] = &[
    "txt", "md", "png", "svg", "jpg", "json", "csv", "pdf", "rs", "ts", "tsx", "js",
];
pub const SYNTHETIC_USERS: &[&str] = &[
    "",
    "a",
    "demo",
    "fake",
    "fake-user",
    "me",
    "runner",
    "someone",
];
pub const PRIVATE_WORDS_VAR: &str = "PEROUN_PRIVATE_WORDS";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub path: String,
    pub line: usize,
    pub rule: String,
}

const RESERVED_LABELS: &[&str] = &["invalid", "test", "example", "localhost"];
const EXAMPLE_DOMAINS: &[&str] = &["example.com", "example.net", "example.org"];
const MASKED_PATH: &str = "<a path holding a private word>";
const TEXT_PROBE: usize = 8192;

fn address_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+").expect("address rule")
    })
}

fn home_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?:(?i:[a-z]:(?:\\\\|\\|/)users(?:\\\\|\\|/))|/Users/|/home/)([A-Za-z0-9._-]*)",
        )
        .expect("home folder rule")
    })
}

fn allowed_address(address: &str) -> bool {
    let domain = address.rsplit_once('@').map_or("", |(_, d)| d);
    let last = domain.rsplit('.').next().unwrap_or("");
    RESERVED_LABELS.contains(&last)
        || EXAMPLE_DOMAINS.contains(&domain)
        || ALLOWED_EMAILS
            .iter()
            .any(|a| a.eq_ignore_ascii_case(address))
        || FILE_EXTENSIONS.contains(&last)
        || (!last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()))
}

fn holds_word(text: &str, words: &[String]) -> bool {
    let lower = text.to_lowercase();
    words
        .iter()
        .any(|w| !w.is_empty() && lower.contains(&w.to_lowercase()))
}

/// A match is masked when it holds a word or any alphanumeric part of one, so a match that stops
/// inside a listed word shows none of it.
fn holds_part(text: &str, words: &[String]) -> bool {
    let lower = text.to_lowercase();
    holds_word(text, words)
        || words
            .iter()
            .flat_map(|w| w.split(|c: char| !c.is_alphanumeric()))
            .any(|part| !part.is_empty() && lower.contains(&part.to_lowercase()))
}

pub fn scan_text(path: &str, text: &str, words: &[String]) -> Vec<Finding> {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    let addresses = !SKIPPED.contains(&file_name);
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let mut rules = Vec::new();
        let mut masked = false;
        if addresses {
            for m in address_re().find_iter(line) {
                let address = m.as_str().to_lowercase();
                if allowed_address(&address) {
                    continue;
                }
                if holds_part(&address, words) {
                    masked = true;
                    rules.push("address holding a private word".to_string());
                } else {
                    rules.push(format!("address {address}"));
                }
            }
        }
        for caps in home_re().captures_iter(line) {
            let name = caps[1].to_lowercase();
            if SYNTHETIC_USERS.contains(&name.as_str()) {
                continue;
            }
            if holds_part(&caps[0], words) {
                masked = true;
                rules.push("home folder holding a private word".to_string());
            } else {
                rules.push(format!("home folder {}", &caps[0]));
            }
        }
        if !masked && holds_word(line, words) {
            rules.push("a private word".to_string());
        }
        found.extend(rules.into_iter().map(|rule| Finding {
            path: path.to_string(),
            line: index + 1,
            rule,
        }));
    }
    found
}

pub fn read_words(file: &Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(file)
        .map_err(|e| format!("cannot read the private words in {}: {e}", file.display()))?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect())
}

/// Every path `git ls-files` lists under `root`, with `/` separators.
pub(crate) fn tracked_files(root: &Path) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z"])
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git ls-files in {}: {}",
            root.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out
        .stdout
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .collect())
}

/// The file's text, or `None` when it is missing from the working tree or not text.
pub(crate) fn tracked_text(root: &Path, path: &str) -> Option<String> {
    let bytes = std::fs::read(root.join(path)).ok()?;
    if bytes[..bytes.len().min(TEXT_PROBE)].contains(&0) {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Tracked text files of `root` (by `git ls-files`) that exist, and every tracked path.
pub fn scan(root: &Path, words: &[String]) -> Result<Vec<Finding>, String> {
    let mut found = Vec::new();
    for path in tracked_files(root)? {
        let private_path = holds_word(&path, words);
        if private_path {
            found.push(Finding {
                path: MASKED_PATH.to_string(),
                line: 1,
                rule: "a private word in the path".to_string(),
            });
        }
        let Some(text) = tracked_text(root, &path) else {
            continue;
        };
        for mut f in scan_text(&path, &text, words) {
            if private_path {
                f.path = MASKED_PATH.to_string();
            }
            found.push(f);
        }
    }
    Ok(found)
}

/// The step's lines: "private words: not set" or "private words: <n>", then
/// `<path>:<line>: <rule>` per finding; or the error (an unreadable list names its path).
pub fn step(root: &Path, words_file: Option<&Path>) -> Result<Vec<String>, String> {
    let (words, note) = match words_file {
        None => (Vec::new(), "private words: not set".to_string()),
        Some(file) => {
            let words = read_words(file)?;
            let note = format!("private words: {}", words.len());
            (words, note)
        }
    };
    let mut lines = vec![note];
    lines.extend(
        scan(root, &words)?
            .into_iter()
            .map(|f| format!("{}:{}: {}", f.path, f.line, f.rule)),
    );
    Ok(lines)
}
