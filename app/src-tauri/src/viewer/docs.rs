use std::collections::BTreeMap;

use peroun_docs as _;
use serde::Serialize;
use tauri::AppHandle;

use crate::NOT_AVAILABLE;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotebookImage {
    /// "image/png", "image/jpeg", "image/gif" or "image/svg+xml".
    pub media_type: String,
    pub data_base64: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NotebookStream {
    Stdout,
    Stderr,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum NotebookOutput {
    Text {
        stream: Option<NotebookStream>,
        text: String,
    },
    Image(NotebookImage),
    Html {
        html: String,
    },
    Markdown {
        text: String,
    },
    Error {
        name: String,
        value: String,
        traceback: Vec<String>,
    },
    Omitted {
        media_types: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum NotebookCell {
    Markdown {
        source: String,
        attachments: BTreeMap<String, NotebookImage>,
    },
    Code {
        source: String,
        execution_count: Option<u32>,
        outputs: Vec<NotebookOutput>,
    },
    Raw {
        source: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notebook {
    pub language: Option<String>,
    pub cells: Vec<NotebookCell>,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlideParagraph {
    pub level: u32,
    pub bullet: bool,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SlideBlock {
    Text { paragraphs: Vec<SlideParagraph> },
    Table { rows: Vec<Vec<String>> },
    Picture { name: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Slide {
    pub number: u32,
    pub hidden: bool,
    pub title: Option<String>,
    pub blocks: Vec<SlideBlock>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlideDeck {
    pub slides: Vec<Slide>,
    pub thumbnail: Option<NotebookImage>,
    pub truncated: bool,
}

#[tauri::command]
pub async fn notebook_read(app: AppHandle, id: String) -> Result<Notebook, String> {
    let _ = (app, id);
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn slides_read(app: AppHandle, id: String) -> Result<SlideDeck, String> {
    let _ = (app, id);
    Err(NOT_AVAILABLE.to_string())
}
