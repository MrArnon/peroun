//! The editor's commands: opening and saving files, the file tree, search in files, git status
//! and language servers.

use serde::{Deserialize, Serialize};

pub mod consent;
pub mod files;
pub mod git;
pub mod guard;
pub mod lsp;
pub mod lsp_types;
pub mod save;
pub mod scm;
pub mod search;
pub mod tree;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LineEnds {
    Lf,
    Crlf,
    Mixed,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WriteEnds {
    Lf,
    Crlf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditBase {
    /// SHA-256 of the bytes on disk, as hex.
    pub hash: String,
    pub bytes: u64,
    pub modified_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorText {
    pub text: String,
    pub encoding: crate::viewer::TextEncoding,
    pub line_ends: LineEnds,
    pub base: EditBase,
    pub writable: bool,
    /// Why the file opens read-only, shown as a fixed line.
    pub read_only: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SaveOutcome {
    Saved {
        base: EditBase,
    },
    Conflict {
        disk: Option<EditBase>,
    },
    /// A config file whose new text fails its checks; nothing was written.
    Invalid {
        problems: Vec<peroun_config::Problem>,
    },
    /// The owner cancelled a native confirmation; nothing was written.
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryKind {
    File,
    Folder,
    Link,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderEntry {
    pub name: String,
    pub kind: EntryKind,
    pub inside: bool,
    pub repo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderList {
    /// The folder, canonical, in plain form.
    pub root: String,
    pub entries: Vec<FolderEntry>,
    pub total: u32,
    pub unreadable: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    pub text: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub regex: bool,
    pub include: Option<String>,
}

/// `column`, `length` and `cut` count UTF-16 units.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub line: u32,
    pub column: u32,
    pub length: u32,
    pub text: String,
    pub cut: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchFile {
    pub path: String,
    pub hits: Vec<SearchHit>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub files: Vec<SearchFile>,
    pub matches: u32,
    pub capped: bool,
    pub timed_out: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StatusMark {
    Added,
    Modified,
    Deleted,
    Renamed,
    TypeChanged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusEntry {
    pub path: String,
    pub old_path: Option<String>,
    pub staged: Option<StatusMark>,
    pub unstaged: Option<StatusMark>,
    pub untracked: bool,
    pub ignored: bool,
    pub conflicted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusList {
    pub repo: bool,
    pub branch: Option<String>,
    pub entries: Vec<StatusEntry>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiffSide {
    Staged,
    Unstaged,
}
