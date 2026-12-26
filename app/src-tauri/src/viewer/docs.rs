use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::Path;

use serde::Serialize;
use tauri::AppHandle;

use super::access::granted;
use super::kind::open_regular;

const NOTEBOOK_LIMIT: u64 = 64 * 1024 * 1024;
const SLIDES_LIMIT: u64 = 200 * 1024 * 1024;
const TOO_LARGE: &str = "Too large to show here";
const UNREADABLE: &str = "The file could not be read";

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
        execution_count: Option<u64>,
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
    tauri::async_runtime::spawn_blocking(move || notebook_read_with(&granted(&app, &id)?.path))
        .await
        .map_err(|_| UNREADABLE.to_string())?
}

/// Reads at most `limit` bytes of the file, or says it is too large.
fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let file = open_regular(path).map_err(|_| UNREADABLE.to_string())?;
    if file.metadata().is_ok_and(|m| m.len() > limit) {
        return Err(TOO_LARGE.to_string());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| UNREADABLE.to_string())?;
    if bytes.len() as u64 > limit {
        return Err(TOO_LARGE.to_string());
    }
    Ok(bytes)
}

pub fn notebook_read_with(path: &Path) -> Result<Notebook, String> {
    let bytes = read_bounded(path, NOTEBOOK_LIMIT)?;
    let notebook = peroun_docs::read_notebook(&bytes).map_err(|e| e.message().to_string())?;
    Ok(Notebook::from(notebook))
}

#[tauri::command]
pub async fn slides_read(app: AppHandle, id: String) -> Result<SlideDeck, String> {
    tauri::async_runtime::spawn_blocking(move || slides_read_with(&granted(&app, &id)?.path))
        .await
        .map_err(|_| UNREADABLE.to_string())?
}

/// The deck is read in place: its parts are looked up by name and bounded as they unpack.
pub fn slides_read_with(path: &Path) -> Result<SlideDeck, String> {
    let file = open_regular(path).map_err(|_| UNREADABLE.to_string())?;
    let size = file.metadata().map_err(|_| UNREADABLE.to_string())?.len();
    if size > SLIDES_LIMIT {
        return Err(TOO_LARGE.to_string());
    }
    let deck = peroun_docs::read_slides_from(file).map_err(|e| e.message().to_string())?;
    Ok(SlideDeck::from(deck))
}

impl From<peroun_docs::Image> for NotebookImage {
    fn from(image: peroun_docs::Image) -> Self {
        Self {
            media_type: image.media_type.to_string(),
            data_base64: image.data_base64,
        }
    }
}

impl From<peroun_docs::Output> for NotebookOutput {
    fn from(output: peroun_docs::Output) -> Self {
        use peroun_docs::{Output, Stream};
        match output {
            Output::Text { stream, text } => Self::Text {
                stream: stream.map(|stream| match stream {
                    Stream::Stdout => NotebookStream::Stdout,
                    Stream::Stderr => NotebookStream::Stderr,
                }),
                text,
            },
            Output::Image(image) => Self::Image(image.into()),
            Output::Html(html) => Self::Html { html },
            Output::Markdown(text) => Self::Markdown { text },
            Output::Error {
                name,
                value,
                traceback,
            } => Self::Error {
                name,
                value,
                traceback,
            },
            Output::Omitted { media_types } => Self::Omitted { media_types },
        }
    }
}

impl From<peroun_docs::Cell> for NotebookCell {
    fn from(cell: peroun_docs::Cell) -> Self {
        use peroun_docs::Cell;
        match cell {
            Cell::Markdown {
                source,
                attachments,
            } => Self::Markdown {
                source,
                attachments: attachments
                    .into_iter()
                    .map(|(name, image)| (name, image.into()))
                    .collect(),
            },
            Cell::Code {
                source,
                execution_count,
                outputs,
            } => Self::Code {
                source,
                execution_count,
                outputs: outputs.into_iter().map(Into::into).collect(),
            },
            Cell::Raw { source } => Self::Raw { source },
        }
    }
}

impl From<peroun_docs::Notebook> for Notebook {
    fn from(notebook: peroun_docs::Notebook) -> Self {
        Self {
            language: notebook.language,
            cells: notebook.cells.into_iter().map(Into::into).collect(),
            truncated: notebook.truncated,
        }
    }
}

impl From<peroun_docs::Block> for SlideBlock {
    fn from(block: peroun_docs::Block) -> Self {
        use peroun_docs::Block;
        match block {
            Block::Text(paragraphs) => Self::Text {
                paragraphs: paragraphs
                    .into_iter()
                    .map(|p| SlideParagraph {
                        level: u32::from(p.level),
                        bullet: p.bullet,
                        text: p.text,
                    })
                    .collect(),
            },
            Block::Table(rows) => Self::Table { rows },
            Block::Picture(name) => Self::Picture { name },
        }
    }
}

impl From<peroun_docs::Deck> for SlideDeck {
    fn from(deck: peroun_docs::Deck) -> Self {
        Self {
            slides: deck
                .slides
                .into_iter()
                .map(|slide| Slide {
                    number: slide.number,
                    hidden: slide.hidden,
                    title: slide.title,
                    blocks: slide.blocks.into_iter().map(Into::into).collect(),
                    notes: slide.notes,
                })
                .collect(),
            thumbnail: deck.thumbnail.map(Into::into),
            truncated: deck.truncated,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_fifo_in_place_of_a_document_does_not_block_a_read() {
        let dir = tempfile::tempdir().unwrap();
        let fifo = dir.path().join("pipe");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let notebook = notebook_read_with(&fifo).map(|_| ());
            let slides = slides_read_with(&fifo).map(|_| ());
            let _ = tx.send((notebook, slides));
        });
        let (notebook, slides) = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("a read of a FIFO returned");
        assert_eq!(notebook, Err(UNREADABLE.to_string()));
        assert_eq!(slides, Err(UNREADABLE.to_string()));
    }
}
