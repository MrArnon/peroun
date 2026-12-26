//! The file viewer: opening files by the access rule, reading them, and the readers behind the
//! table, notebook and slide views.

pub mod access;
pub mod diff;
pub mod docs;
pub mod kind;
pub mod quicklook;
pub mod read;
pub mod tables;

use serde::Serialize;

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileStamp {
    pub bytes: u64,
    pub modified_ms: u64,
}
