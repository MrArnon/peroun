use std::path::{Path, PathBuf};

use peroun_cli::text::clean_line;
use serde::Deserialize;
use serde_json::Value;

use super::valid_permission_mode;
use crate::attachments::plain;

/// Paths listed in the rewind dialog before "and N more".
pub const SHOWN_FILES: usize = 15;
const PATH_BYTES: usize = 300;
pub(super) const NOTHING_CHANGED: &str = "No files changed since this message";
const CANNOT_REWIND: &str = "The agent cannot rewind these files";
const ERROR_BYTES: usize = 500;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct RewindResult {
    pub can_rewind: bool,
    pub error: Option<String>,
    pub files_changed: Vec<String>,
    files_total: u64,
    pub insertions: u64,
    pub deletions: u64,
    pub skipped: u64,
}

impl RewindResult {
    /// Every file the agent listed; the sidecar sends at most a bounded list of them.
    pub fn total(&self) -> usize {
        usize::try_from(self.files_total)
            .unwrap_or(usize::MAX)
            .max(self.files_changed.len())
    }

    pub fn refusal(&self) -> String {
        self.error
            .as_deref()
            .map(|e| clean_line(e, ERROR_BYTES))
            .filter(|e| !e.is_empty())
            .unwrap_or_else(|| CANNOT_REWIND.to_string())
    }
}

fn files_phrase(n: usize) -> String {
    if n == 1 {
        "1 file".to_string()
    } else {
        format!("{n} files")
    }
}

/// `total` counts every file that changes, `files` only those that can be named.
pub fn rewind_body(files: &[String], total: usize, insertions: u64, deletions: u64) -> String {
    let total = total.max(files.len());
    let mut body = format!(
        "Files go back to how they were before this message. {} will change (+{insertions} \
         \u{2212}{deletions}):",
        files_phrase(total)
    );
    let shown = files.iter().take(SHOWN_FILES);
    let more = total - shown.len();
    for file in shown {
        body.push('\n');
        body.push_str(&clean_line(file, PATH_BYTES));
    }
    if more > 0 {
        body.push_str(&format!("\nand {more} more"));
    }
    body.push_str("\nFiles created after it are deleted. The conversation stays as it is.");
    body
}

pub(super) fn rewound_notice(files: usize, skipped: u64) -> String {
    let mut text = format!("Files rewound: {}", files_phrase(files));
    if skipped == 1 {
        text.push_str(" 1 file was left as it is.");
    } else if skipped > 1 {
        text.push_str(&format!(" {skipped} files were left as they are."));
    }
    text
}

// A file the rewind deletes or creates may not exist, so its nearest existing folder is resolved.
fn canonical(path: &Path) -> PathBuf {
    let mut rest = Vec::new();
    for ancestor in path.ancestors() {
        if let Ok(real) = ancestor.canonicalize() {
            let mut out = plain(real);
            out.extend(rest.iter().rev());
            return out;
        }
        if let Some(name) = ancestor.file_name() {
            rest.push(name.to_os_string());
        }
    }
    path.to_path_buf()
}

/// A dry run's path as the dialog shows it: relative to the session's folder, with `/`, when inside it.
pub fn shown_path(cwd: &Path, path: &str) -> String {
    let given = Path::new(path);
    let file = canonical(&if given.is_absolute() {
        given.to_path_buf()
    } else {
        cwd.join(given)
    });
    let shown = match file.strip_prefix(canonical(cwd)) {
        Ok(rel) if !rel.as_os_str().is_empty() => rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
        _ => file.to_string_lossy().into_owned(),
    };
    clean_line(&shown, PATH_BYTES)
}

/// A fork's mode by the restart rule: none when the session started without one, else the newest
/// mode the agent reported when Peroun may send it, else the started mode.
pub fn fork_mode(history: &[Value], started: Option<&str>) -> Option<String> {
    let started = started?;
    let reported = history.iter().rev().find_map(|entry| {
        let event = &entry["event"];
        match event["kind"].as_str() {
            Some("ready") => event["permissionMode"].as_str(),
            Some("modeChanged") => event["mode"].as_str(),
            _ => None,
        }
    });
    let mode = reported
        .filter(|m| valid_permission_mode(m))
        .unwrap_or(started);
    valid_permission_mode(mode).then(|| mode.to_string())
}
