use std::path::Path;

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
pub const SYNTHETIC_USERS: &[&str] = &["", "a", "demo", "fake-user", "me", "runner", "someone"];
pub const PRIVATE_WORDS_VAR: &str = "PEROUN_PRIVATE_WORDS";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub path: String,
    pub line: usize,
    pub rule: String,
}

pub fn scan_text(path: &str, text: &str, words: &[String]) -> Vec<Finding> {
    let _ = (path, text, words);
    vec![]
}

pub fn read_words(file: &Path) -> Result<Vec<String>, String> {
    let _ = file;
    Ok(vec![])
}

/// Tracked text files of `root` (by `git ls-files`) that exist, and every tracked path.
pub fn scan(root: &Path, words: &[String]) -> Result<Vec<Finding>, String> {
    let _ = (root, words);
    Ok(vec![])
}

/// The step's lines: "private words: not set" or "private words: <n>", then
/// `<path>:<line>: <rule>` per finding; or the error (an unreadable list names its path).
pub fn step(root: &Path, words_file: Option<&Path>) -> Result<Vec<String>, String> {
    let _ = (root, words_file);
    Ok(vec!["private words: not set".into()])
}
