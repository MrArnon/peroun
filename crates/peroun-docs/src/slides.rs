use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::notebook::Image;
use crate::zipread::Package;

pub const MAX_PART_BYTES: u64 = 8 * 1024 * 1024;
pub const MAX_DECK_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_SLIDES: usize = 1_000;
pub const MAX_ZIP_ENTRIES: usize = 10_000;
pub const MAX_THUMBNAIL_BYTES: u64 = 2 * 1024 * 1024;

const PRESENTATION: &str = "ppt/presentation.xml";
const THUMBNAILS: [(&str, &str); 2] = [
    ("docProps/thumbnail.jpeg", "image/jpeg"),
    ("docProps/thumbnail.png", "image/png"),
];
const SLIDE_REL: &str = "/slide";
const NOTES_REL: &str = "/notesSlide";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paragraph {
    pub level: u8,
    pub bullet: bool,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Text(Vec<Paragraph>),
    Table(Vec<Vec<String>>),
    Picture(Option<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slide {
    pub number: u32,
    pub hidden: bool,
    pub title: Option<String>,
    pub blocks: Vec<Block>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deck {
    pub slides: Vec<Slide>,
    pub thumbnail: Option<Image>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckError {
    Unreadable,
    TooLarge,
}

impl DeckError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::Unreadable => "This deck could not be read",
            Self::TooLarge => "This deck is too large to show here",
        }
    }
}

impl From<quick_xml::Error> for DeckError {
    fn from(_: quick_xml::Error) -> Self {
        Self::Unreadable
    }
}

pub fn read_slides(path: &Path) -> Result<Deck, DeckError> {
    read_slides_from(File::open(path).map_err(|_| DeckError::Unreadable)?)
}

/// [`read_slides`] on a file the caller has already opened and checked.
pub fn read_slides_from(file: File) -> Result<Deck, DeckError> {
    let mut package = Package::from_file(file)?;
    let ids = slide_ids(&package.read(PRESENTATION)?)?;
    let rels = if ids.is_empty() {
        BTreeMap::new()
    } else {
        relationships(&package.read(&rels_name(PRESENTATION))?, PRESENTATION)?
    };
    let mut targets = Vec::new();
    for id in &ids {
        if let Some(rel) = rels.get(id).filter(|rel| rel.is(SLIDE_REL)) {
            targets.push(rel.target.clone());
            if targets.len() > MAX_SLIDES {
                break;
            }
        }
    }
    let truncated = targets.len() > MAX_SLIDES;
    targets.truncate(MAX_SLIDES);
    let mut slides = Vec::with_capacity(targets.len());
    for (number, part) in (1..).zip(&targets) {
        slides.push(read_slide(&mut package, part, number)?);
    }
    Ok(Deck {
        slides,
        thumbnail: thumbnail(&mut package)?,
        truncated,
    })
}

fn read_slide(package: &mut Package, part: &str, number: u32) -> Result<Slide, DeckError> {
    let slide = outline(&package.read(part)?)?;
    let mut notes = None;
    let rels = rels_name(part);
    if package.has(&rels) {
        let rels = relationships(&package.read(&rels)?, part)?;
        if let Some(rel) = rels.values().find(|rel| rel.is(NOTES_REL))
            && package.has(&rel.target)
        {
            notes = notes_text(outline(&package.read(&rel.target)?)?.items);
        }
    }
    let (title, blocks) = slide_blocks(slide.items);
    Ok(Slide {
        number,
        hidden: slide.hidden,
        title,
        blocks,
        notes,
    })
}

fn thumbnail(package: &mut Package) -> Result<Option<Image>, DeckError> {
    for (name, media_type) in THUMBNAILS {
        if !package.has(name) {
            continue;
        }
        if let Some(bytes) = package.read_optional(name, MAX_THUMBNAIL_BYTES)?
            && !bytes.is_empty()
        {
            return Ok(Some(Image {
                media_type,
                data_base64: STANDARD.encode(bytes),
            }));
        }
    }
    Ok(None)
}

struct Rel {
    kind: String,
    target: String,
}

impl Rel {
    fn is(&self, kind: &str) -> bool {
        self.kind.ends_with(kind)
    }
}

/// `ppt/slides/slide1.xml` → `ppt/slides/_rels/slide1.xml.rels`.
fn rels_name(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((folder, file)) => format!("{folder}/_rels/{file}.rels"),
        None => format!("_rels/{part}.rels"),
    }
}

/// Internal relationships by id, targets resolved against the folder of `source`.
fn relationships(bytes: &[u8], source: &str) -> Result<BTreeMap<String, Rel>, DeckError> {
    let folder = source.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut rels = BTreeMap::new();
    walk_xml(bytes, |xml| {
        let Xml::Open(start) = xml else { return };
        if start.local_name().as_ref() != "Relationship" {
            return;
        }
        let external = attr(start, "TargetMode").is_some_and(|mode| mode == "External");
        let (Some(id), Some(kind), Some(target)) = (
            attr(start, "Id"),
            attr(start, "Type"),
            attr(start, "Target"),
        ) else {
            return;
        };
        if let Some(target) = resolve(folder, &target).filter(|_| !external) {
            rels.entry(id).or_insert(Rel { kind, target });
        }
    })?;
    Ok(rels)
}

/// Joins a relative target to `folder` inside the archive; `None` for absolute targets, ones
/// with a scheme or drive, and ones that climb above the root. Segments are percent-decoded.
fn resolve(folder: &str, target: &str) -> Option<String> {
    if target.is_empty() || target.starts_with('/') || target.contains([':', '\\']) {
        return None;
    }
    let mut parts: Vec<String> = folder
        .split('/')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect();
    for segment in target.split('/') {
        match percent_decode(segment)?.as_str() {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name.to_owned()),
        }
    }
    Some(parts.join("/"))
}

/// `None` when a decoded segment is not UTF-8 or holds a separator, a colon or NUL; a `%` not
/// followed by two hex digits stays as written.
fn percent_decode(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let pair = bytes
            .get(i + 1..i + 3)
            .filter(|pair| bytes[i] == b'%' && pair.iter().all(u8::is_ascii_hexdigit));
        match pair.and_then(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    let decoded = String::from_utf8(out).ok()?;
    (!decoded.contains(['/', '\\', ':', '\0'])).then_some(decoded)
}

/// The `r:id` of each `p:sldId` in `p:sldIdLst`, in order.
fn slide_ids(bytes: &[u8]) -> Result<Vec<String>, DeckError> {
    let mut ids = Vec::new();
    let mut in_list = false;
    walk_xml(bytes, |xml| match xml {
        Xml::Open(start) => match start.local_name().as_ref() {
            "sldIdLst" => in_list = true,
            "sldId" if in_list => {
                let id = start
                    .attributes()
                    .flatten()
                    .find(|a| a.key.prefix().is_some() && a.key.local_name().as_ref() == "id");
                if let Some(id) = id {
                    ids.push(unescape(&id.value));
                }
            }
            _ => {}
        },
        Xml::Close("sldIdLst") => in_list = false,
        _ => {}
    })?;
    Ok(ids)
}

enum Xml<'a> {
    Open(&'a BytesStart<'a>),
    Close(&'a str),
    Text(&'a str),
}

/// Element events by local name; a DOCTYPE is refused and only the predefined entities and
/// character references are expanded.
fn walk_xml(bytes: &[u8], mut visit: impl FnMut(Xml<'_>)) -> Result<(), DeckError> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let text = std::str::from_utf8(bytes).map_err(|_| DeckError::Unreadable)?;
    let mut reader = Reader::from_str(text);
    loop {
        match reader.read_event()? {
            Event::Start(start) => visit(Xml::Open(&start)),
            Event::Empty(start) => {
                visit(Xml::Open(&start));
                visit(Xml::Close(start.local_name().as_ref()));
            }
            Event::End(end) => visit(Xml::Close(end.local_name().as_ref())),
            Event::Text(text) => visit(Xml::Text(&text.xml10_content())),
            Event::CData(text) => visit(Xml::Text(&text.xml10_content())),
            Event::GeneralRef(reference) => visit(Xml::Text(&entity(&reference))),
            Event::DocType(_) => return Err(DeckError::Unreadable),
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}

fn attr(start: &BytesStart<'_>, name: &str) -> Option<String> {
    start
        .attributes()
        .flatten()
        .find(|a| a.key.as_ref() == name)
        .map(|a| unescape(&a.value))
}

fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        match rest.find(';') {
            Some(end) => {
                out.push_str(&entity(&rest[..end]));
                rest = &rest[end + 1..];
            }
            None => out.push('&'),
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Cow<'static, str> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok(),
            None => number.parse().ok(),
        };
        return code
            .and_then(char::from_u32)
            .map_or(Cow::Borrowed(""), |c| Cow::Owned(c.to_string()));
    }
    quick_xml::escape::resolve_predefined_entity(name)
        .map_or_else(|| Cow::Owned(format!("&{name};")), Cow::Borrowed)
}

/// Removes control characters other than tab and line feed.
fn clean(text: &str) -> String {
    text.chars()
        .filter(|&c| c == '\t' || c == '\n' || !c.is_control())
        .collect()
}

struct Outline {
    hidden: bool,
    items: Vec<Item>,
}

enum Item {
    /// A shape's text body with its placeholder type (`obj` when the placeholder names none).
    Text {
        placeholder: Option<String>,
        paragraphs: Vec<Line>,
    },
    Table(Vec<Vec<String>>),
    Picture(Option<String>),
}

#[derive(Default)]
struct Line {
    level: u8,
    no_bullet: bool,
    text: String,
}

#[derive(Default)]
struct Shape {
    placeholder: Option<String>,
    paragraphs: Vec<Line>,
}

/// One pass over a slide or notes part; `mc:Fallback` copies are skipped.
#[derive(Default)]
struct Walk {
    hidden: bool,
    items: Vec<Item>,
    fallback: usize,
    shape: Option<Shape>,
    picture: Option<Option<String>>,
    table: Option<Vec<Vec<String>>>,
    row: Option<Vec<String>>,
    cell: Option<Vec<String>>,
    line: Option<Line>,
    in_text: bool,
}

fn outline(bytes: &[u8]) -> Result<Outline, DeckError> {
    let mut walk = Walk::default();
    walk_xml(bytes, |xml| match xml {
        Xml::Open(start) => walk.open(start),
        Xml::Close(name) => walk.close(name),
        Xml::Text(text) => {
            if let (true, Some(line)) = (walk.in_text, walk.line.as_mut()) {
                line.text.push_str(text);
            }
        }
    })?;
    Ok(Outline {
        hidden: walk.hidden,
        items: walk.items,
    })
}

impl Walk {
    fn open(&mut self, start: &BytesStart<'_>) {
        if self.fallback > 0 {
            self.fallback += 1;
            return;
        }
        match start.local_name().as_ref() {
            "Fallback" => self.fallback = 1,
            "sld" => self.hidden = attr(start, "show").is_some_and(|v| v == "0" || v == "false"),
            "sp" => self.shape = Some(Shape::default()),
            "ph" => {
                if let Some(shape) = self.shape.as_mut() {
                    shape.placeholder = Some(attr(start, "type").unwrap_or_else(|| "obj".into()));
                }
            }
            "pic" => self.picture = Some(None),
            "cNvPr" => {
                if let Some(name) = self.picture.as_mut() {
                    *name = picture_name(start);
                }
            }
            "tbl" => self.table = Some(Vec::new()),
            "tr" if self.table.is_some() => self.row = Some(Vec::new()),
            "tc" if self.row.is_some() => self.cell = Some(Vec::new()),
            "p" if self.cell.is_some() || self.shape.is_some() => self.line = Some(Line::default()),
            name => self.open_in_line(name, start),
        }
    }

    fn open_in_line(&mut self, name: &str, start: &BytesStart<'_>) {
        let Some(line) = self.line.as_mut() else {
            return;
        };
        match name {
            "pPr" => line.level = attr(start, "lvl").and_then(|l| l.parse().ok()).unwrap_or(0),
            "buNone" => line.no_bullet = true,
            "t" => self.in_text = true,
            "br" => line.text.push(' '),
            _ => {}
        }
    }

    fn close(&mut self, name: &str) {
        if self.fallback > 0 {
            self.fallback -= 1;
            return;
        }
        match name {
            "t" => self.in_text = false,
            "p" => self.close_line(),
            "tc" => {
                if let (Some(cell), Some(row)) = (self.cell.take(), self.row.as_mut()) {
                    row.push(cell.join("\n"));
                }
            }
            "tr" => {
                if let (Some(row), Some(table)) = (self.row.take(), self.table.as_mut()) {
                    table.push(row);
                }
            }
            "tbl" => {
                if let Some(rows) = self.table.take().filter(|rows| !rows.is_empty()) {
                    self.items.push(Item::Table(rows));
                }
            }
            "pic" => {
                if let Some(name) = self.picture.take() {
                    self.items.push(Item::Picture(name));
                }
            }
            "sp" => {
                if let Some(shape) = self.shape.take().filter(|s| !s.paragraphs.is_empty()) {
                    self.items.push(Item::Text {
                        placeholder: shape.placeholder,
                        paragraphs: shape.paragraphs,
                    });
                }
            }
            _ => {}
        }
    }
}

impl Walk {
    /// Empty paragraphs are dropped; a table cell keeps only the text.
    fn close_line(&mut self) {
        self.in_text = false;
        let Some(mut line) = self.line.take() else {
            return;
        };
        line.text = clean(&line.text);
        if line.text.trim().is_empty() {
            return;
        }
        if let Some(cell) = self.cell.as_mut() {
            cell.push(line.text);
        } else if let Some(shape) = self.shape.as_mut() {
            shape.paragraphs.push(line);
        }
    }
}

fn picture_name(start: &BytesStart<'_>) -> Option<String> {
    ["descr", "name"]
        .into_iter()
        .filter_map(|key| attr(start, key))
        .map(|value| clean(&value))
        .find(|value| !value.trim().is_empty())
}

fn is_title(placeholder: Option<&str>) -> bool {
    matches!(placeholder, Some("title" | "ctrTitle"))
}

/// The first title placeholder gives the title; every other item becomes a block in order.
fn slide_blocks(items: Vec<Item>) -> (Option<String>, Vec<Block>) {
    let mut title = None;
    let mut blocks = Vec::new();
    for item in items {
        match item {
            Item::Text {
                placeholder,
                paragraphs,
            } => {
                let placeholder = placeholder.as_deref();
                if is_title(placeholder) {
                    if title.is_none() {
                        let texts: Vec<String> = paragraphs.into_iter().map(|p| p.text).collect();
                        title = Some(texts.join(" "));
                    }
                    continue;
                }
                let body = matches!(placeholder, Some("body" | "obj"));
                let paragraphs = paragraphs
                    .into_iter()
                    .map(|line| Paragraph {
                        level: line.level,
                        bullet: body && !line.no_bullet,
                        text: line.text,
                    })
                    .collect();
                blocks.push(Block::Text(paragraphs));
            }
            Item::Table(rows) => blocks.push(Block::Table(rows)),
            Item::Picture(name) => blocks.push(Block::Picture(name)),
        }
    }
    (title, blocks)
}

/// The paragraphs of the notes slide's body placeholder, one per line.
fn notes_text(items: Vec<Item>) -> Option<String> {
    let mut lines = Vec::new();
    for item in items {
        if let Item::Text {
            placeholder: Some(kind),
            paragraphs,
        } = item
            && kind == "body"
        {
            lines.extend(paragraphs.into_iter().map(|line| line.text));
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(xml: &str) -> Vec<Block> {
        slide_blocks(outline(xml.as_bytes()).unwrap().items).1
    }

    #[test]
    fn a_plain_text_box_is_never_a_bullet() {
        let xml = r#"<p:sld xmlns:p="p" xmlns:a="a"><p:cSld><p:spTree>
            <p:sp><p:txBody><a:p><a:pPr><a:buChar char="x"/></a:pPr><a:r><a:t>box</a:t></a:r></a:p></p:txBody></p:sp>
            <p:sp><p:nvSpPr><p:nvPr><p:ph type="body"/></p:nvPr></p:nvSpPr>
                <p:txBody><a:p><a:pPr><a:buAutoNum type="arabicPeriod"/></a:pPr><a:r><a:t>body</a:t></a:r></a:p></p:txBody></p:sp>
            </p:spTree></p:cSld></p:sld>"#;
        let bullets: Vec<bool> = blocks(xml)
            .into_iter()
            .flat_map(|block| match block {
                Block::Text(paragraphs) => paragraphs.into_iter().map(|p| p.bullet).collect(),
                _ => Vec::new(),
            })
            .collect();
        assert_eq!(bullets, [false, true]);
    }

    #[test]
    fn targets_are_percent_decoded_inside_the_archive() {
        assert_eq!(
            resolve("ppt/slides", "slide%201.xml").as_deref(),
            Some("ppt/slides/slide 1.xml")
        );
        assert_eq!(
            resolve("ppt/slides", "%2e%2E/notesSlides/n%C3%A9.xml").as_deref(),
            Some("ppt/notesSlides/n\u{e9}.xml")
        );
        assert_eq!(
            resolve("ppt/slides", "100%.xml").as_deref(),
            Some("ppt/slides/100%.xml")
        );
        assert_eq!(
            resolve("ppt/slides", "%+1.xml").as_deref(),
            Some("ppt/slides/%+1.xml")
        );
        for hostile in ["a%2Fb.xml", "a%5Cb.xml", "a%00.xml", "C%3A.xml", "%FF.xml"] {
            assert_eq!(resolve("ppt/slides", hostile), None, "{hostile}");
        }
        assert_eq!(resolve("ppt", "%2e%2e/%2e%2e/x.xml"), None);
    }
}
