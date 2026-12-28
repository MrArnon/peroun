use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::de::{DeserializeSeed, IgnoredAny, MapAccess, SeqAccess};

use crate::ansi::{AnsiSpan, Split, cut_spans, split, strip_ansi};
use crate::lenient::{Field, Lenient, Pick, Str, Text, U64, skip_map, skip_seq};
use crate::limits::MAX_SPANS;
use crate::widgets::{self, Capped, Host, STATE, Saved, StateLeft, VIEW, WidgetNode, Widgets};

pub const MAX_CELLS: usize = 2_000;
pub const MAX_OUTPUT_TEXT: usize = 1_000_000;
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_NOTEBOOK_IMAGES: usize = 20 * 1024 * 1024;

/// Outputs, traceback lines, attachments and unknown media types kept in one notebook.
const MAX_ITEMS: usize = 100_000;

/// Images first, in order of preference, then HTML, Markdown and plain text.
const KNOWN: [&str; 7] = [
    "image/png",
    "image/jpeg",
    "image/gif",
    SVG,
    "text/html",
    "text/markdown",
    "text/plain",
];
const SVG: &str = "image/svg+xml";
const IMAGES: usize = 4;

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

/// Image bytes a notebook may still show, outputs and widgets together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageBudget {
    pub left: usize,
}

impl Default for ImageBudget {
    fn default() -> ImageBudget {
        ImageBudget {
            left: MAX_NOTEBOOK_IMAGES,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    Text {
        stream: Option<Stream>,
        text: String,
        spans: Option<Vec<AnsiSpan>>,
    },
    Image(Image),
    Html(String),
    Markdown(String),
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

/// Reads an nbformat 4 notebook into the bounded model.
pub fn read_notebook(bytes: &[u8]) -> Result<Notebook, NotebookError> {
    let (notebook, reader) = read_with(bytes, None)?;
    if !reader.early_view || reader.widgets.saved.is_missing() {
        return Ok(notebook);
    }
    drop(notebook);
    read_with(bytes, Some(reader.widgets.saved)).map(|(notebook, _)| notebook)
}

/// One pass; widget views met before the saved state ask for a second pass with it known.
fn read_with(bytes: &[u8], saved: Option<Saved>) -> Result<(Notebook, Reader), NotebookError> {
    let mut reader = Reader {
        images: ImageBudget::default(),
        items: MAX_ITEMS,
        truncated: false,
        state_known: saved.is_some(),
        early_view: false,
        widgets: Widgets::new(saved.unwrap_or_default()),
    };
    let mut json = serde_json::Deserializer::from_slice(bytes);
    let root = Lenient(Root(&mut reader))
        .deserialize(&mut json)
        .and_then(|root| json.end().map(|()| root))
        .map_err(|_| NotebookError::Unreadable)?;
    if !root.object {
        return Err(NotebookError::Unreadable);
    }
    match root.nbformat {
        Some(0..=3) => return Err(NotebookError::TooOld),
        Some(4) => {}
        _ => return Err(NotebookError::Unreadable),
    }
    let notebook = Notebook {
        language: root.language,
        cells: root.cells.ok_or(NotebookError::Unreadable)?,
        truncated: reader.truncated,
    };
    Ok((notebook, reader))
}

/// The widget the model `id` gives, from `saved`, spending `budget`.
pub(crate) fn resolve_view(id: &str, saved: Saved, budget: &mut ImageBudget) -> Output {
    let mut reader = Reader {
        images: *budget,
        items: MAX_ITEMS,
        truncated: false,
        state_known: true,
        early_view: false,
        widgets: Widgets::new(saved),
    };
    let output = widgets::view(&mut reader, id);
    *budget = reader.images;
    output
}

struct Reader {
    images: ImageBudget,
    items: usize,
    truncated: bool,
    /// The saved widget state has been read, or was given.
    state_known: bool,
    /// A widget view came before the saved widget state.
    early_view: bool,
    widgets: Widgets,
}

#[derive(Default)]
struct RawCell {
    cell_type: Option<String>,
    source: Option<String>,
    execution_count: Option<u64>,
    outputs: Vec<RawOutput>,
    attachments: BTreeMap<String, Option<RawBundle>>,
}

#[derive(Default)]
struct RawOutput {
    output_type: Option<String>,
    name: Option<String>,
    text: Option<String>,
    ename: Option<String>,
    evalue: Option<String>,
    traceback: Vec<String>,
    data: RawBundle,
}

#[derive(Default)]
struct RawBundle {
    /// Text values of known media types, by index in `KNOWN`.
    values: Vec<(usize, String)>,
    /// A bit per index in `KNOWN` whose key appeared.
    known: u8,
    unknown: Vec<String>,
    unknown_cut: bool,
    /// The model a widget view names.
    model_id: Option<String>,
}

#[derive(Default)]
struct RootOut {
    object: bool,
    nbformat: Option<u64>,
    language: Option<String>,
    cells: Option<Vec<Cell>>,
}

struct Root<'r>(&'r mut Reader);

impl<'de> Pick<'de> for Root<'_> {
    type Out = RootOut;

    fn map<A: MapAccess<'de>>(self, mut map: A) -> Result<RootOut, A::Error> {
        let mut root = RootOut {
            object: true,
            ..RootOut::default()
        };
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "nbformat" => root.nbformat = map.next_value_seed(Lenient(U64))?,
                "metadata" => {
                    root.language = map.next_value_seed(Lenient(Metadata(&mut *self.0)))?;
                    self.0.state_known = true;
                }
                "cells" => root.cells = map.next_value_seed(Lenient(Cells(&mut *self.0)))?,
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(root)
    }
}

struct Metadata<'r>(&'r mut Reader);

impl<'de> Pick<'de> for Metadata<'_> {
    type Out = Option<String>;

    fn map<A: MapAccess<'de>>(self, mut map: A) -> Result<Option<String>, A::Error> {
        let (mut kernel, mut info) = (None, None);
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "kernelspec" => kernel = map.next_value_seed(Lenient(Field("language")))?,
                "language_info" => info = map.next_value_seed(Lenient(Field("name")))?,
                "widgets" if !self.0.state_known => {
                    self.0.widgets.saved = map.next_value_seed(Lenient(WidgetMetadata))?;
                }
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok([kernel, info]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
            .map(|name| name.to_lowercase()))
    }
}

/// `metadata.widgets`: the saved state of schema version 2, within `StateLeft::full()`.
struct WidgetMetadata;

impl<'de> Pick<'de> for WidgetMetadata {
    type Out = Saved;

    fn map<A: MapAccess<'de>>(self, mut map: A) -> Result<Saved, A::Error> {
        let mut saved = Saved::Missing;
        while let Some(key) = map.next_key::<String>()? {
            if key == STATE {
                saved = map.next_value_seed(Lenient(WidgetState))?;
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(saved)
    }
}

struct WidgetState;

impl<'de> Pick<'de> for WidgetState {
    type Out = Saved;

    fn map<A: MapAccess<'de>>(self, mut map: A) -> Result<Saved, A::Error> {
        let (mut version, mut state) = (None, Some(None));
        let mut left = StateLeft::full();
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "version_major" => version = map.next_value_seed(Lenient(U64))?,
                "state" => state = map.next_value_seed(Capped(&mut left))?.map(Some),
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(Saved::of(version, state))
    }
}

struct Cells<'r>(&'r mut Reader);

impl<'de> Pick<'de> for Cells<'_> {
    type Out = Option<Vec<Cell>>;

    fn seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Option<Vec<Cell>>, A::Error> {
        let reader = self.0;
        let mut cells = Vec::new();
        while cells.len() < MAX_CELLS {
            let Some(raw) = seq.next_element_seed(Lenient(CellPick(&mut *reader)))? else {
                return Ok(Some(cells));
            };
            cells.push(reader.cell(raw));
        }
        if seq.next_element::<IgnoredAny>()?.is_some() {
            reader.truncated = true;
            skip_seq(seq)?;
        }
        Ok(Some(cells))
    }
}

struct CellPick<'r>(&'r mut Reader);

impl<'de> Pick<'de> for CellPick<'_> {
    type Out = RawCell;

    fn map<A: MapAccess<'de>>(self, mut map: A) -> Result<RawCell, A::Error> {
        let mut cell = RawCell::default();
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "cell_type" => cell.cell_type = map.next_value_seed(Lenient(Str))?,
                "source" => cell.source = map.next_value_seed(Lenient(Text))?,
                "execution_count" => cell.execution_count = map.next_value_seed(Lenient(U64))?,
                "outputs" => cell.outputs = map.next_value_seed(Lenient(Outputs(&mut *self.0)))?,
                "attachments" => {
                    cell.attachments = map.next_value_seed(Lenient(Attachments(&mut *self.0)))?;
                }
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(cell)
    }
}

struct Outputs<'r>(&'r mut Reader);

impl<'de> Pick<'de> for Outputs<'_> {
    type Out = Vec<RawOutput>;

    fn seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Vec<RawOutput>, A::Error> {
        self.0.bounded_seq(seq, |reader, seq| {
            seq.next_element_seed(Lenient(OutputPick(reader)))
        })
    }
}

struct Traceback<'r>(&'r mut Reader);

impl<'de> Pick<'de> for Traceback<'_> {
    type Out = Vec<String>;

    fn seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Vec<String>, A::Error> {
        self.0.bounded_seq(seq, |_, seq| {
            Ok(seq
                .next_element_seed(Lenient(Str))?
                .map(Option::unwrap_or_default))
        })
    }
}

struct OutputPick<'r>(&'r mut Reader);

impl<'de> Pick<'de> for OutputPick<'_> {
    type Out = RawOutput;

    fn map<A: MapAccess<'de>>(self, mut map: A) -> Result<RawOutput, A::Error> {
        let mut output = RawOutput::default();
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "output_type" => output.output_type = map.next_value_seed(Lenient(Str))?,
                "name" => output.name = map.next_value_seed(Lenient(Str))?,
                "text" => output.text = map.next_value_seed(Lenient(Text))?,
                "ename" => output.ename = map.next_value_seed(Lenient(Str))?,
                "evalue" => output.evalue = map.next_value_seed(Lenient(Str))?,
                "traceback" => {
                    output.traceback = map.next_value_seed(Lenient(Traceback(&mut *self.0)))?;
                }
                "data" => {
                    output.data = map
                        .next_value_seed(Lenient(Bundle(&mut *self.0)))?
                        .unwrap_or_default();
                }
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(output)
    }
}

struct Attachments<'r>(&'r mut Reader);

impl<'de> Pick<'de> for Attachments<'_> {
    type Out = BTreeMap<String, Option<RawBundle>>;

    fn map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Out, A::Error> {
        let reader = self.0;
        let mut attachments = BTreeMap::new();
        while reader.items > 0 {
            let Some(name) = map.next_key::<String>()? else {
                return Ok(attachments);
            };
            let bundle = map.next_value_seed(Lenient(Bundle(&mut *reader)))?;
            reader.items = reader.items.saturating_sub(1);
            attachments.insert(name, bundle);
        }
        if map.next_key::<IgnoredAny>()?.is_some() {
            map.next_value::<IgnoredAny>()?;
            reader.truncated = true;
            skip_map(map)?;
        }
        Ok(attachments)
    }
}

struct Bundle<'r>(&'r mut Reader);

impl<'de> Pick<'de> for Bundle<'_> {
    type Out = Option<RawBundle>;

    fn map<A: MapAccess<'de>>(self, mut map: A) -> Result<Option<RawBundle>, A::Error> {
        let mut bundle = RawBundle::default();
        while let Some(key) = map.next_key::<String>()? {
            if let Some(index) = KNOWN.iter().position(|known| *known == key) {
                let value = map.next_value_seed(Lenient(Text))?;
                bundle.take(index);
                bundle.values.extend(value.map(|value| (index, value)));
                bundle.known |= 1 << index;
                continue;
            }
            if key == VIEW {
                bundle.model_id = map.next_value_seed(Lenient(Field("model_id")))?;
                if bundle.model_id.is_some() {
                    continue;
                }
            } else {
                map.next_value::<IgnoredAny>()?;
            }
            if self.0.items == 0 {
                bundle.unknown_cut = true;
            } else {
                self.0.items -= 1;
                bundle.unknown.push(key);
            }
        }
        Ok(Some(bundle))
    }
}

impl Reader {
    /// The list's items while the notebook's item budget lasts; the rest are skipped unstored.
    fn bounded_seq<'de, A, T>(
        &mut self,
        mut seq: A,
        mut next: impl FnMut(&mut Self, &mut A) -> Result<Option<T>, A::Error>,
    ) -> Result<Vec<T>, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut items = Vec::new();
        while self.items > 0 {
            let Some(item) = next(self, &mut seq)? else {
                return Ok(items);
            };
            self.items = self.items.saturating_sub(1);
            items.push(item);
        }
        if seq.next_element::<IgnoredAny>()?.is_some() {
            self.truncated = true;
            skip_seq(seq)?;
        }
        Ok(items)
    }

    fn cell(&mut self, cell: RawCell) -> Cell {
        let source = cell.source.unwrap_or_default();
        match cell.cell_type.as_deref() {
            Some("markdown") => Cell::Markdown {
                source,
                attachments: self.attachments(cell.attachments),
            },
            Some("code") => Cell::Code {
                source,
                execution_count: cell.execution_count,
                outputs: cell
                    .outputs
                    .into_iter()
                    .map(|output| self.output(output))
                    .collect(),
            },
            _ => Cell::Raw { source },
        }
    }

    fn attachments(
        &mut self,
        attachments: BTreeMap<String, Option<RawBundle>>,
    ) -> BTreeMap<String, Image> {
        attachments
            .into_iter()
            .filter_map(|(name, bundle)| {
                let (media_type, value) = bundle?.best_image()?;
                let image = self.image(media_type, value).ok()?;
                Some((name, image))
            })
            .collect()
    }

    fn output(&mut self, output: RawOutput) -> Output {
        match output.output_type.as_deref() {
            Some("stream") => {
                let stream = match output.name.as_deref() {
                    Some("stdout") => Some(Stream::Stdout),
                    Some("stderr") => Some(Stream::Stderr),
                    _ => None,
                };
                let (text, spans) = self.coloured(&output.text.unwrap_or_default());
                Output::Text {
                    stream,
                    text,
                    spans,
                }
            }
            Some("error") => self.error(output),
            _ => self.bundle(output.data),
        }
    }

    fn error(&mut self, output: RawOutput) -> Output {
        let name = self.bounded(strip_ansi(&output.ename.unwrap_or_default()));
        let value = self.bounded(strip_ansi(&output.evalue.unwrap_or_default()));
        let mut budget = MAX_OUTPUT_TEXT;
        let mut traceback = Vec::new();
        let mut lines = Vec::new();
        let (mut styled, mut over, mut count) = (false, false, 0usize);
        for line in output.traceback {
            if budget == 0 {
                self.truncated = true;
                break;
            }
            let line = split(&line, false);
            let (text, spans) = (self.bounded_to(line.text, budget), line.spans);
            budget -= text.len();
            styled |= spans.is_some();
            over |= line.over;
            let mut spans = spans.unwrap_or_else(|| plain_spans(&text));
            cut_spans(&mut spans, text.len());
            count += spans.len();
            traceback.push(text);
            lines.push(spans);
        }
        Output::Error {
            name,
            value,
            traceback,
            traceback_spans: (styled && !over && count <= MAX_SPANS).then_some(lines),
        }
    }

    fn bundle(&mut self, mut bundle: RawBundle) -> Output {
        if let Some(id) = bundle.model_id.take() {
            self.early_view |= !self.state_known;
            return widgets::view(self, &id);
        }
        if let Some((media_type, value)) = bundle.best_image() {
            return match self.image(media_type, value) {
                Ok(image) => Output::Image(image),
                Err(()) => Output::Omitted {
                    media_types: vec![media_type.to_string()],
                },
            };
        }
        if let Some(html) = bundle.take(IMAGES) {
            return Output::Html(self.bounded(html));
        }
        if let Some(markdown) = bundle.take(IMAGES + 1) {
            return Output::Markdown(self.bounded(markdown));
        }
        if let Some(text) = bundle.take(IMAGES + 2) {
            let (text, spans) = self.coloured(&text);
            return Output::Text {
                stream: None,
                text,
                spans,
            };
        }
        self.truncated |= bundle.unknown_cut;
        let mut media_types = bundle.unknown;
        media_types.extend(
            (0..KNOWN.len())
                .filter(|index| bundle.known & (1 << index) != 0)
                .map(|index| KNOWN[index].to_string()),
        );
        media_types.sort_unstable();
        media_types.dedup();
        Output::Omitted { media_types }
    }

    /// The image, or `Err` when its data is not base64 or a bound leaves it out.
    fn image(&mut self, media_type: &'static str, value: String) -> Result<Image, ()> {
        let size = if media_type == SVG {
            value.len()
        } else {
            base64_len(&value).ok_or(())?
        };
        if size > MAX_IMAGE_BYTES || size > self.images.left {
            self.truncated = true;
            return Err(());
        }
        self.images.left -= size;
        let data_base64 = if media_type == SVG {
            STANDARD.encode(value.as_bytes())
        } else {
            padded_base64(&value)
        };
        Ok(Image {
            media_type,
            data_base64,
        })
    }

    /// Stream or plain text without escape sequences, with its colour spans when it has any.
    fn coloured(&mut self, raw: &str) -> (String, Option<Vec<AnsiSpan>>) {
        let Split {
            text, mut spans, ..
        } = split(raw, true);
        let text = self.bounded(text);
        if let Some(spans) = &mut spans {
            cut_spans(spans, text.len());
        }
        (text, spans)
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
            text.shrink_to_fit();
            self.truncated = true;
        }
        text
    }
}

impl Host for Reader {
    fn widgets(&mut self) -> &mut Widgets {
        &mut self.widgets
    }

    fn image(&mut self, media_type: &'static str, data: &str) -> Option<Image> {
        Reader::image(self, media_type, data.to_string()).ok()
    }

    fn outputs(&mut self, outputs: &[serde_json::Value]) -> Vec<Output> {
        let mut read = Vec::new();
        for output in outputs {
            if self.items == 0 {
                self.truncated = true;
                break;
            }
            self.items -= 1;
            if let Ok(raw) = Lenient(OutputPick(&mut *self)).deserialize(output) {
                read.push(self.output(raw));
            }
        }
        read
    }

    fn cut(&mut self) {
        self.truncated = true;
    }
}

impl RawBundle {
    fn take(&mut self, index: usize) -> Option<String> {
        let at = self.values.iter().position(|(known, _)| *known == index)?;
        Some(self.values.swap_remove(at).1)
    }

    fn best_image(&mut self) -> Option<(&'static str, String)> {
        (0..IMAGES).find_map(|index| Some((KNOWN[index], self.take(index)?)))
    }
}

/// Text as one span without colour or style, or no span when it is empty.
fn plain_spans(text: &str) -> Vec<AnsiSpan> {
    if text.is_empty() {
        return Vec::new();
    }
    vec![AnsiSpan {
        text: text.to_string(),
        fg: None,
        bg: None,
        bold: false,
        italic: false,
        underline: false,
    }]
}

fn base64_chars(value: &str) -> impl Iterator<Item = u8> + '_ {
    value.bytes().filter(|b| !b.is_ascii_whitespace())
}

/// The decoded size of standard base64, padded or not, ignoring ASCII whitespace.
fn base64_len(value: &str) -> Option<usize> {
    let (mut body, mut padding) = (0usize, 0usize);
    for byte in base64_chars(value) {
        match byte {
            b'=' => padding += 1,
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'+' | b'/' if padding == 0 => body += 1,
            _ => return None,
        }
    }
    let tail = match body % 4 {
        0 => 0,
        2 => 1,
        3 => 2,
        _ => return None,
    };
    if padding != 0 && (padding > 2 || !(body + padding).is_multiple_of(4)) {
        return None;
    }
    Some(body / 4 * 3 + tail)
}

/// Whitespace removed and `=` added to a multiple of four characters.
fn padded_base64(value: &str) -> String {
    let mut data: String = base64_chars(value).map(char::from).collect();
    while !data.len().is_multiple_of(4) {
        data.push('=');
    }
    data
}
