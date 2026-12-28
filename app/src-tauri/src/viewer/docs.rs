use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};

use peroun_docs::DeckError;
use peroun_docs::ansi::AnsiSpan;
use peroun_docs::layout::{
    Background, LayoutDeck, LayoutSlide, Shape, ShapeKind, read_layout, read_media,
};
use serde::Serialize;
use tauri::AppHandle;

use super::ViewKind;
use super::access::{MAX_OPEN_IDS, ViewerState, granted};
use super::kind::{HEAD_BYTES, detect, open_regular};
use super::read::CHANGED;

const NOTEBOOK_LIMIT: u64 = 64 * 1024 * 1024;
const SLIDES_LIMIT: u64 = 200 * 1024 * 1024;
const TOO_LARGE: &str = "Too large to show here";
const UNREADABLE: &str = "The file could not be read";
const PICTURE_NOT_SHOWN: &str = "Picture not shown";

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
        spans: Option<Vec<AnsiSpan>>,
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
        traceback_spans: Option<Vec<Vec<AnsiSpan>>>,
    },
    Omitted {
        media_types: Vec<String>,
    },
    Widget {
        widget: Option<Box<WidgetNode>>,
        reason: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum WidgetValue {
    Text(String),
    Number(serde_json::Number),
    Bool(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetOrientation {
    Horizontal,
    Vertical,
}

/// A widget drawn from its saved state; `shown: false` reads "Widget not shown: <model>".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetNode {
    pub model: String,
    pub label: Option<String>,
    pub value: Option<WidgetValue>,
    pub min: Option<serde_json::Number>,
    pub max: Option<serde_json::Number>,
    pub options: Vec<String>,
    pub selected: Vec<u32>,
    pub orientation: Option<WidgetOrientation>,
    pub titles: Vec<String>,
    pub image: Option<NotebookImage>,
    pub html: Option<String>,
    pub outputs: Vec<NotebookOutput>,
    pub children: Vec<WidgetNode>,
    pub shown: bool,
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

/// The pictures each id's last layout named, the only parts its media command serves.
#[derive(Default)]
struct MediaNames {
    decks: HashMap<String, Arc<LayoutDeck>>,
    order: VecDeque<String>,
}

static MEDIA_NAMES: LazyLock<Mutex<MediaNames>> = LazyLock::new(Mutex::default);

fn media_names() -> std::sync::MutexGuard<'static, MediaNames> {
    MEDIA_NAMES.lock().unwrap_or_else(|e| e.into_inner())
}

/// The id's file on an opened handle, when it is still a deck: kind `pptx`, as when it opened.
fn open_deck(state: &ViewerState, id: &str) -> Result<File, String> {
    let (granted, opened) = state.granted_as(id)?;
    let mut file = open_regular(&granted.path).map_err(|_| UNREADABLE.to_string())?;
    let size = file.metadata().map_err(|_| UNREADABLE.to_string())?.len();
    if size > SLIDES_LIMIT {
        return Err(TOO_LARGE.to_string());
    }
    let mut head = Vec::with_capacity(HEAD_BYTES);
    (&mut file)
        .take(HEAD_BYTES as u64)
        .read_to_end(&mut head)
        .map_err(|_| UNREADABLE.to_string())?;
    let kind = detect(&granted.path, &head);
    if kind != ViewKind::Pptx {
        return Err(match opened {
            Some(_) => CHANGED,
            None => DeckError::Unreadable.message(),
        }
        .to_string());
    }
    if opened.is_some_and(|was| was != kind) {
        return Err(CHANGED.to_string());
    }
    file.seek(SeekFrom::Start(0))
        .map_err(|_| UNREADABLE.to_string())?;
    Ok(file)
}

pub fn slides_layout_with(state: &ViewerState, id: &str) -> Result<LayoutDeck, String> {
    let deck = read_layout(open_deck(state, id)?).map_err(|e| e.message().to_string())?;
    let mut names = media_names();
    names.order.retain(|held| held != id);
    names.order.push_back(id.to_string());
    names
        .decks
        .insert(id.to_string(), Arc::new(pictures_of(&deck)));
    while names.order.len() > MAX_OPEN_IDS {
        if let Some(old) = names.order.pop_front() {
            names.decks.remove(&old);
        }
    }
    Ok(deck)
}

pub fn slides_media_with(state: &ViewerState, id: &str, part: &str) -> Result<Vec<u8>, String> {
    let file = open_deck(state, id)?;
    let named = media_names().decks.get(id).cloned();
    let named = named.ok_or(PICTURE_NOT_SHOWN.to_string())?;
    read_media(file, part, &named).map_err(|_| PICTURE_NOT_SHOWN.to_string())
}

/// The deck with only what names a part: picture shapes, out of their groups, and backgrounds.
fn pictures_of(deck: &LayoutDeck) -> LayoutDeck {
    fn pictures(shapes: &[Shape], out: &mut Vec<Shape>) {
        for shape in shapes {
            match &shape.kind {
                ShapeKind::Picture { .. } => out.push(shape.clone()),
                ShapeKind::Group { shapes } => pictures(shapes, out),
                _ => {}
            }
        }
    }
    let slides = deck.slides.iter().map(|slide| {
        let mut shapes = Vec::new();
        pictures(&slide.shapes, &mut shapes);
        LayoutSlide {
            number: slide.number,
            hidden: slide.hidden,
            background: slide
                .background
                .clone()
                .filter(|bg| matches!(bg, Background::Part { .. })),
            shapes,
            notes: None,
        }
    });
    LayoutDeck {
        width: deck.width,
        height: deck.height,
        slides: slides.collect(),
        truncated: deck.truncated,
    }
}

fn viewer_state(app: &AppHandle) -> Result<tauri::State<'_, ViewerState>, String> {
    use tauri::Manager;
    app.try_state::<ViewerState>().ok_or(UNREADABLE.to_string())
}

#[tauri::command]
pub async fn slides_layout(app: AppHandle, id: String) -> Result<LayoutDeck, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = viewer_state(&app)?;
        slides_layout_with(&state, &id)
    })
    .await
    .map_err(|_| UNREADABLE.to_string())?
}

#[tauri::command]
pub async fn slides_media(
    app: AppHandle,
    id: String,
    part: String,
) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = viewer_state(&app)?;
        slides_media_with(&state, &id, &part).map(tauri::ipc::Response::new)
    })
    .await
    .map_err(|_| UNREADABLE.to_string())?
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
            Output::Text {
                stream,
                text,
                spans,
            } => Self::Text {
                stream: stream.map(|stream| match stream {
                    Stream::Stdout => NotebookStream::Stdout,
                    Stream::Stderr => NotebookStream::Stderr,
                }),
                text,
                spans,
            },
            Output::Image(image) => Self::Image(image.into()),
            Output::Html(html) => Self::Html { html },
            Output::Markdown(text) => Self::Markdown { text },
            Output::Error {
                name,
                value,
                traceback,
                traceback_spans,
            } => Self::Error {
                name,
                value,
                traceback,
                traceback_spans,
            },
            Output::Omitted { media_types } => Self::Omitted { media_types },
            Output::Widget { widget, reason } => Self::Widget {
                widget: widget.map(|w| Box::new((*w).into())),
                reason,
            },
        }
    }
}

impl From<peroun_docs::widgets::WidgetNode> for WidgetNode {
    fn from(node: peroun_docs::widgets::WidgetNode) -> Self {
        use peroun_docs::widgets::{Orientation, WidgetValue as Value};
        Self {
            model: node.model,
            label: node.label,
            value: node.value.map(|value| match value {
                Value::Text(text) => WidgetValue::Text(text),
                Value::Number(number) => WidgetValue::Number(number),
                Value::Bool(on) => WidgetValue::Bool(on),
            }),
            min: node.min,
            max: node.max,
            options: node.options,
            selected: node.selected,
            orientation: node.orientation.map(|o| match o {
                Orientation::Horizontal => WidgetOrientation::Horizontal,
                Orientation::Vertical => WidgetOrientation::Vertical,
            }),
            titles: node.titles,
            image: node.image.map(Into::into),
            html: node.html,
            outputs: node.outputs.into_iter().map(Into::into).collect(),
            children: node.children.into_iter().map(Into::into).collect(),
            shown: node.shown,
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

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
