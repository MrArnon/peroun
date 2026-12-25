use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value};

use crate::ansi::strip_ansi;

pub const MAX_CELLS: usize = 2_000;
pub const MAX_OUTPUT_TEXT: usize = 1_000_000;
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_NOTEBOOK_IMAGES: usize = 20 * 1024 * 1024;

const BASE64_IMAGES: [&str; 3] = ["image/png", "image/jpeg", "image/gif"];
const SVG: &str = "image/svg+xml";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notebook {
    pub language: Option<String>,
    pub cells: Vec<Cell>,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Markdown {
        source: String,
        attachments: BTreeMap<String, Image>,
    },
    Code {
        source: String,
        execution_count: Option<u64>,
        outputs: Vec<Output>,
    },
    Raw {
        source: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub media_type: &'static str,
    pub data_base64: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    Text {
        stream: Option<Stream>,
        text: String,
    },
    Image(Image),
    Html(String),
    Markdown(String),
    Error {
        name: String,
        value: String,
        traceback: Vec<String>,
    },
    Omitted {
        media_types: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotebookError {
    Unreadable,
    TooOld,
}

impl NotebookError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::Unreadable => "This notebook could not be read",
            Self::TooOld => "This notebook format is too old to show here",
        }
    }
}

struct Reader {
    image_bytes: usize,
    truncated: bool,
}

/// Reads an nbformat 4 notebook into the bounded model.
pub fn read_notebook(bytes: &[u8]) -> Result<Notebook, NotebookError> {
    let root: Value = serde_json::from_slice(bytes).map_err(|_| NotebookError::Unreadable)?;
    let root = root.as_object().ok_or(NotebookError::Unreadable)?;
    match root.get("nbformat").and_then(Value::as_u64) {
        Some(0..=3) => return Err(NotebookError::TooOld),
        Some(4) => {}
        _ => return Err(NotebookError::Unreadable),
    }
    let cells = root
        .get("cells")
        .and_then(Value::as_array)
        .ok_or(NotebookError::Unreadable)?;
    let mut reader = Reader {
        image_bytes: 0,
        truncated: cells.len() > MAX_CELLS,
    };
    let cells = cells
        .iter()
        .take(MAX_CELLS)
        .map(|cell| reader.cell(cell))
        .collect();
    Ok(Notebook {
        language: language(root.get("metadata")),
        cells,
        truncated: reader.truncated,
    })
}

fn language(metadata: Option<&Value>) -> Option<String> {
    let metadata = metadata?;
    [
        metadata.pointer("/kernelspec/language"),
        metadata.pointer("/language_info/name"),
    ]
    .into_iter()
    .flatten()
    .filter_map(Value::as_str)
    .find(|name| !name.is_empty())
    .map(str::to_lowercase)
}

/// A string, or a list of strings joined as they are.
fn text_of(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Array(items) => Some(items.iter().filter_map(Value::as_str).collect()),
        _ => None,
    }
}

fn str_of(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

impl Reader {
    fn cell(&mut self, cell: &Value) -> Cell {
        let source = text_of(cell.get("source")).unwrap_or_default();
        match cell.get("cell_type").and_then(Value::as_str) {
            Some("markdown") => Cell::Markdown {
                source,
                attachments: self.attachments(cell.get("attachments")),
            },
            Some("code") => Cell::Code {
                source,
                execution_count: cell.get("execution_count").and_then(Value::as_u64),
                outputs: cell
                    .get("outputs")
                    .and_then(Value::as_array)
                    .map(|outputs| outputs.iter().map(|o| self.output(o)).collect())
                    .unwrap_or_default(),
            },
            _ => Cell::Raw { source },
        }
    }

    fn attachments(&mut self, attachments: Option<&Value>) -> BTreeMap<String, Image> {
        let Some(attachments) = attachments.and_then(Value::as_object) else {
            return BTreeMap::new();
        };
        attachments
            .iter()
            .filter_map(|(name, bundle)| {
                let bundle = bundle.as_object()?;
                let (media_type, value) = best_image(bundle)?;
                let image = self.image(media_type, value).ok()?;
                Some((name.clone(), image))
            })
            .collect()
    }

    fn output(&mut self, output: &Value) -> Output {
        match output.get("output_type").and_then(Value::as_str) {
            Some("stream") => {
                let stream = match output.get("name").and_then(Value::as_str) {
                    Some("stdout") => Some(Stream::Stdout),
                    Some("stderr") => Some(Stream::Stderr),
                    _ => None,
                };
                let text = text_of(output.get("text")).unwrap_or_default();
                Output::Text {
                    stream,
                    text: self.bounded(text),
                }
            }
            Some("error") => self.error(output),
            _ => {
                let empty = Map::new();
                let bundle = output
                    .get("data")
                    .and_then(Value::as_object)
                    .unwrap_or(&empty);
                self.bundle(bundle)
            }
        }
    }

    fn error(&mut self, output: &Value) -> Output {
        let name = self.bounded(strip_ansi(&str_of(output, "ename")));
        let value = self.bounded(strip_ansi(&str_of(output, "evalue")));
        let mut budget = MAX_OUTPUT_TEXT;
        let mut traceback = Vec::new();
        for line in output
            .get("traceback")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if budget == 0 {
                self.truncated = true;
                break;
            }
            let line = strip_ansi(line.as_str().unwrap_or_default());
            let line = self.bounded_to(line, budget);
            budget -= line.len();
            traceback.push(line);
        }
        Output::Error {
            name,
            value,
            traceback,
        }
    }

    fn bundle(&mut self, bundle: &Map<String, Value>) -> Output {
        if let Some((media_type, value)) = best_image(bundle) {
            return match self.image(media_type, value) {
                Ok(image) => Output::Image(image),
                Err(()) => Output::Omitted {
                    media_types: vec![media_type.to_string()],
                },
            };
        }
        if let Some(html) = text_of(bundle.get("text/html")) {
            return Output::Html(self.bounded(html));
        }
        if let Some(markdown) = text_of(bundle.get("text/markdown")) {
            return Output::Markdown(self.bounded(markdown));
        }
        if let Some(text) = text_of(bundle.get("text/plain")) {
            return Output::Text {
                stream: None,
                text: self.bounded(text),
            };
        }
        let mut media_types: Vec<String> = bundle.keys().cloned().collect();
        media_types.sort();
        Output::Omitted { media_types }
    }

    /// The image, or `Err` when its data is not base64 or a bound leaves it out.
    fn image(&mut self, media_type: &'static str, value: String) -> Result<Image, ()> {
        let (data_base64, size) = if media_type == SVG {
            (STANDARD.encode(value.as_bytes()), value.len())
        } else {
            let data: String = value.chars().filter(|c| !c.is_ascii_whitespace()).collect();
            let size = decoded_len(&data).ok_or(())?;
            (data, size)
        };
        if size > MAX_IMAGE_BYTES || self.image_bytes + size > MAX_NOTEBOOK_IMAGES {
            self.truncated = true;
            return Err(());
        }
        self.image_bytes += size;
        Ok(Image {
            media_type,
            data_base64,
        })
    }

    fn bounded(&mut self, text: String) -> String {
        self.bounded_to(text, MAX_OUTPUT_TEXT)
    }

    fn bounded_to(&mut self, mut text: String, limit: usize) -> String {
        if text.len() > limit {
            let mut end = limit;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
            self.truncated = true;
        }
        text
    }
}

fn best_image(bundle: &Map<String, Value>) -> Option<(&'static str, String)> {
    BASE64_IMAGES
        .into_iter()
        .chain([SVG])
        .find_map(|media_type| Some((media_type, text_of(bundle.get(media_type))?)))
}

/// The decoded size of padded standard base64, or `None` when it is not.
fn decoded_len(data: &str) -> Option<usize> {
    let bytes = data.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let padding = bytes.iter().rev().take_while(|&&b| b == b'=').count();
    if padding > 2 {
        return None;
    }
    let body = &bytes[..bytes.len() - padding];
    if !body
        .iter()
        .all(|&b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
    {
        return None;
    }
    Some(bytes.len() / 4 * 3 - padding)
}
