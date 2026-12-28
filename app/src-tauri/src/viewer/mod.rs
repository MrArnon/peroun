//! The file viewer: opening files by the access rule, reading them, and the readers behind the
//! table, notebook and slide views.

pub mod access;
pub mod cmap_names;
pub mod cmaps;
pub mod diff;
pub mod docs;
pub mod dropped;
pub mod hunks;
pub mod isolated;
pub mod kind;
pub mod limits;
pub mod prefs;
pub mod preview;
pub mod query;
pub mod quicklook;
pub mod read;
pub mod tables;

use std::path::PathBuf;

use serde::Serialize;

/// The answer when the app's state for the viewers is missing.
pub use crate::NOT_AVAILABLE;

const READER_NAME: &str = if cfg!(windows) {
    "peroun-reader.exe"
} else {
    "peroun-reader"
};

/// In debug builds `PEROUN_READER` when set (the tests'), else the reader beside the app's
/// executable; a release build never lets its environment choose the program.
pub fn reader_program() -> Option<PathBuf> {
    if cfg!(debug_assertions)
        && let Some(program) = std::env::var_os("PEROUN_READER")
    {
        return Some(PathBuf::from(program));
    }
    let beside = std::env::current_exe().ok()?.parent()?.join(READER_NAME);
    beside.is_file().then_some(beside)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ViewKind {
    Code,
    Markdown,
    Html,
    Image,
    Pdf,
    Table,
    Notebook,
    Docx,
    Pptx,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoPath {
    pub cwd: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerFile {
    pub id: String,
    /// Canonical, without a Windows `\\?\` prefix.
    pub path: String,
    pub name: String,
    pub kind: ViewKind,
    pub bytes: u64,
    pub modified_ms: u64,
    pub media_type: Option<String>,
    /// A hint from the name ("ts", "dockerfile"), not a grammar.
    pub language: Option<String>,
    pub too_large: bool,
    pub repo: Option<RepoPath>,
    pub relative: Option<String>,
    pub quick_look: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TextEncoding {
    #[serde(rename = "utf-8")]
    Utf8,
    #[serde(rename = "utf-8-bom")]
    Utf8Bom,
    #[serde(rename = "utf-16le")]
    Utf16Le,
    #[serde(rename = "utf-16be")]
    Utf16Be,
    Lossy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextContent {
    pub text: String,
    pub encoding: TextEncoding,
    pub crlf: bool,
    /// Hex SHA-256 of the bytes read, as the editor's base hash.
    pub hash: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileStamp {
    pub bytes: u64,
    pub modified_ms: u64,
}
