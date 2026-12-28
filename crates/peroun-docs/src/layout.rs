//! A deck's slides as positioned shapes, for drawing; lengths in EMUs (914,400 a inch).

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::rc::Rc;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde::Serialize;

use crate::DeckError;
use crate::limits::{
    MAX_GROUP_DEPTH, MAX_LAYOUT_TEXT, MAX_MEDIA_BYTES, MAX_RUNS, MAX_SHAPES_DECK, MAX_SHAPES_SLIDE,
};
use crate::slides::MAX_SLIDES;
use crate::zipread::Package;

const PRESENTATION: &str = "ppt/presentation.xml";
/// Deeper elements are left out of a part's tree, which bounds every walk over it.
const MAX_XML_DEPTH: usize = 256;
const DEFAULT_INSETS: [Emu; 4] = [91_440, 45_720, 91_440, 45_720];
const DEFAULT_LINE: Emu = 9_525;
const CHART_NOT_SHOWN: &str = "Chart not shown";
const GRAPHIC_NOT_SHOWN: &str = "Graphic not shown";
const PICTURE_NOT_SHOWN: &str = "Picture not shown";
const LEVELS: [&str; 9] = [
    "lvl1pPr", "lvl2pPr", "lvl3pPr", "lvl4pPr", "lvl5pPr", "lvl6pPr", "lvl7pPr", "lvl8pPr",
    "lvl9pPr",
];

pub type Emu = i64;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutDeck {
    pub width: Emu,
    pub height: Emu,
    pub slides: Vec<LayoutSlide>,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutSlide {
    pub number: u32,
    pub hidden: bool,
    pub background: Option<Background>,
    pub shapes: Vec<Shape>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Background {
    Colour { colour: String },
    Part { part: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shape {
    pub x: Emu,
    pub y: Emu,
    pub w: Emu,
    pub h: Emu,
    /// Degrees.
    pub rotation: f64,
    pub flip_h: bool,
    pub flip_v: bool,
    #[serde(flatten)]
    pub kind: ShapeKind,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ShapeKind {
    Box {
        geometry: Geometry,
        fill: Option<String>,
        line: Option<LineStyle>,
        text: Option<LayoutText>,
    },
    Picture {
        part: String,
        /// Fractions left, top, right, bottom.
        crop: [f64; 4],
    },
    Table {
        columns: Vec<Emu>,
        rows: Vec<LayoutRow>,
    },
    Group {
        shapes: Vec<Shape>,
    },
    Missing {
        label: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Geometry {
    Rect,
    RoundRect,
    Ellipse,
    Line,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineStyle {
    pub colour: String,
    pub width: Emu,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutText {
    pub insets: [Emu; 4],
    pub anchor: Anchor,
    pub font_scale: f64,
    pub paragraphs: Vec<LayoutParagraph>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Anchor {
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutParagraph {
    pub align: Align,
    pub level: u32,
    pub indent: Emu,
    pub bullet: Option<String>,
    pub runs: Vec<LayoutRun>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutRun {
    pub text: String,
    /// Points.
    pub size: Option<f64>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub colour: Option<String>,
    pub font: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutRow {
    pub height: Emu,
    /// One cell a grid column; a covered cell has `span` and `row_span` 0.
    pub cells: Vec<LayoutCell>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutCell {
    pub text: Option<LayoutText>,
    pub fill: Option<String>,
    pub span: u32,
    pub row_span: u32,
}

pub fn read_layout(file: File) -> Result<LayoutDeck, DeckError> {
    DeckReader {
        package: Package::from_file(file)?,
        budget: Budget::default(),
        xml: XmlBudget::default(),
        parts: HashMap::new(),
    }
    .deck()
}

/// A picture part the deck's layout names, when its bytes are an image the view draws.
pub fn read_media(file: File, part: &str, deck: &LayoutDeck) -> Result<Vec<u8>, DeckError> {
    if !names_part(deck, part) {
        return Err(DeckError::Unreadable);
    }
    let mut package = Package::from_file(file).map_err(|_| DeckError::Unreadable)?;
    let bytes = package
        .read_optional(part, MAX_MEDIA_BYTES as u64)
        .ok()
        .flatten()
        .ok_or(DeckError::Unreadable)?;
    if is_image(&bytes) {
        Ok(bytes)
    } else {
        Err(DeckError::Unreadable)
    }
}

fn names_part(deck: &LayoutDeck, part: &str) -> bool {
    fn in_shapes(shapes: &[Shape], part: &str) -> bool {
        shapes.iter().any(|shape| match &shape.kind {
            ShapeKind::Picture { part: named, .. } => named == part,
            ShapeKind::Group { shapes } => in_shapes(shapes, part),
            _ => false,
        })
    }
    deck.slides.iter().any(|slide| {
        matches!(&slide.background, Some(Background::Part { part: named }) if named == part)
            || in_shapes(&slide.shapes, part)
    })
}

/// PNG, JPEG, GIF, BMP or WebP by their first bytes.
fn is_image(bytes: &[u8]) -> bool {
    let at = |offset: usize, magic: &[u8]| bytes.get(offset..offset + magic.len()) == Some(magic);
    at(0, b"\x89PNG\r\n\x1a\n")
        || at(0, &[0xFF, 0xD8, 0xFF])
        || at(0, b"GIF87a")
        || at(0, b"GIF89a")
        || (at(0, b"RIFF") && at(8, b"WEBP"))
        || (at(0, b"BM") && at(6, &[0, 0, 0, 0]))
}

/// Elements and attributes the parts in memory may hold at once, so the tree of a deck's 64 MB
/// stays near a hundred MB however its bytes are spent.
const MAX_XML_ITEMS: usize = 2_000_000;

/// A range of a doc's string buffer.
type Span = (u32, u32);

fn index(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

// A part's elements by local name, in one arena so no walk or drop recurses over the file.
// Names and attribute values share one buffer, so an element costs a few words.
struct Node {
    name: Span,
    attrs: Span,
    /// First child and next sibling; 0 is none, as the root is nobody's child.
    first: u32,
    next: u32,
    /// One past its place in `texts`; 0 is none.
    text: u32,
}

struct Doc {
    nodes: Vec<Node>,
    attrs: Vec<(Span, Span)>,
    strings: String,
    texts: Vec<String>,
}

#[derive(Clone, Copy)]
struct El<'a> {
    doc: &'a Doc,
    at: usize,
}

impl Doc {
    fn root(&self) -> El<'_> {
        El { doc: self, at: 0 }
    }

    fn str(&self, (from, to): Span) -> &str {
        &self.strings[from as usize..to as usize]
    }

    fn items(&self) -> usize {
        self.nodes.len() + self.attrs.len()
    }
}

/// What the parts in memory may still hold; past it the read stops.
struct XmlBudget {
    left: usize,
    out: bool,
}

impl Default for XmlBudget {
    fn default() -> Self {
        Self {
            left: MAX_XML_ITEMS,
            out: false,
        }
    }
}

impl XmlBudget {
    fn give_back(&mut self, doc: &Doc) {
        self.left += doc.items();
    }
}

impl<'a> El<'a> {
    fn node(self) -> &'a Node {
        &self.doc.nodes[self.at]
    }

    fn name(self) -> &'a str {
        self.doc.str(self.node().name)
    }

    fn is(self, name: &str) -> bool {
        self.name() == name
    }

    fn attr(self, key: &str) -> Option<&'a str> {
        self.attrs().find(|&(k, _)| k == key).map(|(_, v)| v)
    }

    /// An attribute in a namespace, such as `r:embed`, whatever its prefix.
    fn prefixed(self, local: &str) -> Option<&'a str> {
        self.attrs()
            .find(|(k, _)| k.split_once(':').is_some_and(|(_, name)| name == local))
            .map(|(_, v)| v)
    }

    fn attrs(self) -> impl Iterator<Item = (&'a str, &'a str)> {
        let doc = self.doc;
        let (from, to) = self.node().attrs;
        doc.attrs[from as usize..to as usize]
            .iter()
            .map(move |&(k, v)| (doc.str(k), doc.str(v)))
    }

    fn int(self, key: &str) -> Option<i64> {
        self.attr(key)?.trim().parse().ok()
    }

    fn flag(self, key: &str) -> Option<bool> {
        match self.attr(key)?.trim() {
            "1" | "true" | "on" => Some(true),
            "0" | "false" | "off" => Some(false),
            _ => None,
        }
    }

    fn kids(self) -> impl Iterator<Item = El<'a>> + 'a {
        let doc = self.doc;
        let some = |at: u32| (at != 0).then_some(at);
        std::iter::successors(some(self.node().first), move |&at| {
            some(doc.nodes[at as usize].next)
        })
        .map(move |at| El {
            doc,
            at: at as usize,
        })
    }

    fn child(self, name: &str) -> Option<El<'a>> {
        self.kids().find(|kid| kid.is(name))
    }

    fn path(self, names: &[&str]) -> Option<El<'a>> {
        names.iter().try_fold(self, |el, name| el.child(name))
    }

    fn text(self) -> &'a str {
        match self.node().text {
            0 => "",
            at => &self.doc.texts[at as usize - 1],
        }
    }
}

struct Builder {
    doc: Doc,
    /// Open elements, each with its last child so far.
    stack: Vec<(usize, u32)>,
    skipped: usize,
    left: usize,
}

impl Builder {
    fn new(left: usize) -> Self {
        Self {
            doc: Doc {
                nodes: Vec::new(),
                attrs: Vec::new(),
                strings: String::new(),
                texts: Vec::new(),
            },
            stack: Vec::new(),
            skipped: 0,
            left,
        }
    }

    fn push_str(&mut self, text: &str) -> Span {
        let from = index(self.doc.strings.len());
        self.doc.strings.push_str(text);
        (from, index(self.doc.strings.len()))
    }

    fn room(&self) -> Result<(), DeckError> {
        if self.doc.items() < self.left {
            Ok(())
        } else {
            Err(DeckError::TooLarge)
        }
    }

    fn open(&mut self, start: &BytesStart<'_>) -> Result<(), DeckError> {
        let second_root = self.stack.is_empty() && !self.doc.nodes.is_empty();
        if self.skipped > 0 || second_root || self.stack.len() >= MAX_XML_DEPTH {
            self.skipped += 1;
            return Ok(());
        }
        self.room()?;
        let from = index(self.doc.attrs.len());
        for a in start.attributes().flatten() {
            self.room()?;
            let key = self.push_str(a.key.as_ref());
            let value = self.push_str(&unescape(&a.value));
            self.doc.attrs.push((key, value));
        }
        let attrs = (from, index(self.doc.attrs.len()));
        let name = self.push_str(start.local_name().as_ref());
        let at = self.doc.nodes.len();
        self.doc.nodes.push(Node {
            name,
            attrs,
            first: 0,
            next: 0,
            text: 0,
        });
        if let Some((parent, last)) = self.stack.last_mut() {
            if *last == 0 {
                self.doc.nodes[*parent].first = index(at);
            } else {
                self.doc.nodes[*last as usize].next = index(at);
            }
            *last = index(at);
        }
        self.stack.push((at, 0));
        Ok(())
    }

    fn close(&mut self) {
        if self.skipped > 0 {
            self.skipped -= 1;
        } else {
            self.stack.pop();
        }
    }

    /// Only text runs keep their text.
    fn text(&mut self, text: &str) {
        if self.skipped > 0 {
            return;
        }
        let Some(&(at, _)) = self.stack.last() else {
            return;
        };
        if self.doc.str(self.doc.nodes[at].name) != "t" {
            return;
        }
        match self.doc.nodes[at].text {
            0 => {
                self.doc.texts.push(text.to_owned());
                self.doc.nodes[at].text = index(self.doc.texts.len());
            }
            slot => self.doc.texts[slot as usize - 1].push_str(text),
        }
    }
}

/// A part's tree; a DOCTYPE is refused and only the predefined entities and character
/// references are expanded, as the outline reader does. Its elements and attributes are
/// taken from `budget`.
fn parse(bytes: &[u8], budget: &mut XmlBudget) -> Result<Doc, DeckError> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let text = std::str::from_utf8(bytes).map_err(|_| DeckError::Unreadable)?;
    let built = build(text, budget.left);
    budget.out |= matches!(built, Err(DeckError::TooLarge));
    let doc = built?;
    budget.left -= doc.items();
    Ok(doc)
}

fn build(text: &str, left: usize) -> Result<Doc, DeckError> {
    let mut reader = Reader::from_str(text);
    let mut tree = Builder::new(left);
    loop {
        match reader.read_event()? {
            Event::Start(start) => tree.open(&start)?,
            Event::Empty(start) => {
                tree.open(&start)?;
                tree.close();
            }
            Event::End(_) => tree.close(),
            Event::Text(text) => tree.text(&text.xml10_content()),
            Event::CData(text) => tree.text(&text.xml10_content()),
            Event::GeneralRef(reference) => tree.text(&entity(&reference)),
            Event::DocType(_) => return Err(DeckError::Unreadable),
            Event::Eof => break,
            _ => {}
        }
    }
    let mut doc = tree.doc;
    if doc.nodes.is_empty() {
        return Err(DeckError::Unreadable);
    }
    doc.nodes.shrink_to_fit();
    doc.attrs.shrink_to_fit();
    doc.strings.shrink_to_fit();
    Ok(doc)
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

/// `ppt/slides/slide1.xml` → `ppt/slides/_rels/slide1.xml.rels`.
fn rels_name(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((folder, file)) => format!("{folder}/_rels/{file}.rels"),
        None => format!("_rels/{part}.rels"),
    }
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

/// A part's tree with its internal relationships: id → (type, target part).
struct Part {
    doc: Doc,
    rels: BTreeMap<String, (String, String)>,
    placeholders: Placeholders,
}

impl Part {
    fn root(&self) -> El<'_> {
        self.doc.root()
    }

    fn target(&self, id: &str) -> Option<&str> {
        self.rels.get(id).map(|(_, target)| target.as_str())
    }

    fn target_of(&self, kind: &str) -> Option<&str> {
        self.rels
            .values()
            .find(|(k, _)| k.ends_with(kind))
            .map(|(_, target)| target.as_str())
    }
}

fn load(package: &mut Package, xml: &mut XmlBudget, name: &str) -> Result<Part, DeckError> {
    let doc = parse(&package.read(name)?, xml)?;
    let mut rels = BTreeMap::new();
    let rels_part = rels_name(name);
    if package.has(&rels_part) {
        let list = parse(&package.read(&rels_part)?, xml)?;
        xml.give_back(&list);
        let folder = name.rsplit_once('/').map_or("", |(folder, _)| folder);
        for rel in list.root().kids().filter(|el| el.is("Relationship")) {
            let external = rel
                .attr("TargetMode")
                .is_some_and(|mode| mode == "External");
            let (Some(id), Some(kind), Some(target)) =
                (rel.attr("Id"), rel.attr("Type"), rel.attr("Target"))
            else {
                continue;
            };
            if let Some(target) = resolve(folder, target).filter(|_| !external) {
                rels.entry(id.to_owned())
                    .or_insert((kind.to_owned(), target));
            }
        }
    }
    let placeholders = Placeholders::of(&doc);
    Ok(Part {
        doc,
        rels,
        placeholders,
    })
}

/// A part's placeholder shapes by `idx`, by type and by class, the first of each.
#[derive(Default)]
struct Placeholders {
    by_idx: HashMap<String, usize>,
    by_type: HashMap<String, usize>,
    by_class: HashMap<String, usize>,
}

impl Placeholders {
    fn of(doc: &Doc) -> Self {
        let mut found = Self::default();
        let Some(tree) = doc.root().path(&["cSld", "spTree"]) else {
            return found;
        };
        for shape in tree.kids() {
            let Some(ph) = placeholder(shape) else {
                continue;
            };
            let kind = ph.attr("type");
            if let Some(idx) = ph.attr("idx") {
                found.by_idx.entry(idx.to_owned()).or_insert(shape.at);
            }
            let by_type = found.by_type.entry(kind.unwrap_or("obj").to_owned());
            by_type.or_insert(shape.at);
            found
                .by_class
                .entry(class(kind).to_owned())
                .or_insert(shape.at);
        }
        found
    }
}

/// What the model holds so far; past a bound the rest of the slide, or of the deck, is cut.
#[derive(Default)]
struct Budget {
    slide_shapes: usize,
    deck_shapes: usize,
    runs: usize,
    text: usize,
    slide_cut: bool,
    deck_cut: bool,
    truncated: bool,
}

impl Budget {
    fn stopped(&self) -> bool {
        self.slide_cut || self.deck_cut
    }

    fn cut_slide(&mut self) {
        self.slide_cut = true;
        self.truncated = true;
    }

    fn cut_deck(&mut self) {
        self.deck_cut = true;
        self.truncated = true;
    }

    fn shape(&mut self) -> bool {
        if self.stopped() {
            return false;
        }
        if self.deck_shapes >= MAX_SHAPES_DECK {
            self.cut_deck();
            return false;
        }
        if self.slide_shapes >= MAX_SHAPES_SLIDE {
            self.cut_slide();
            return false;
        }
        self.deck_shapes += 1;
        self.slide_shapes += 1;
        true
    }

    fn run(&mut self, text: &str) -> bool {
        if self.stopped() {
            return false;
        }
        if self.runs >= MAX_RUNS || self.text + text.len() > MAX_LAYOUT_TEXT {
            self.cut_deck();
            return false;
        }
        self.runs += 1;
        self.text += text.len();
        true
    }

    /// Notes count against the deck's text too; past it they are left out and the deck is cut.
    fn notes(&mut self, text: &str) -> bool {
        if self.text + text.len() > MAX_LAYOUT_TEXT {
            self.cut_deck();
            return false;
        }
        self.text += text.len();
        true
    }

    fn next_slide(&mut self) {
        self.slide_cut = false;
        self.slide_shapes = 0;
    }
}

struct DeckReader {
    package: Package,
    budget: Budget,
    xml: XmlBudget,
    /// Layouts, masters and themes, read once each.
    parts: HashMap<String, Rc<Part>>,
}

/// What a slide's shapes are read against: the theme, the colour map and the master's styles.
struct Ctx<'a> {
    scheme: HashMap<&'a str, [u8; 3]>,
    map: HashMap<&'a str, &'a str>,
    major: Option<&'a str>,
    minor: Option<&'a str>,
    theme: Option<&'a Part>,
    master: Option<&'a Part>,
    layout: Option<&'a Part>,
    defaults: Option<El<'a>>,
}

impl<'a> Ctx<'a> {
    fn new(
        slide: &'a Part,
        layout: Option<&'a Part>,
        master: Option<&'a Part>,
        theme: Option<&'a Part>,
        defaults: Option<El<'a>>,
    ) -> Self {
        let elements = theme.and_then(|t| t.root().child("themeElements"));
        let mut scheme = HashMap::new();
        if let Some(colours) = elements.and_then(|e| e.child("clrScheme")) {
            for entry in colours.kids() {
                if let Some(rgb) = entry.kids().find_map(plain_colour) {
                    scheme.insert(entry.name(), rgb);
                }
            }
        }
        let font = |which: &str| {
            elements?
                .path(&["fontScheme", which, "latin"])?
                .attr("typeface")
                .filter(|face| !face.is_empty())
        };
        let mut map: HashMap<&str, &str> = master
            .and_then(|m| m.root().child("clrMap"))
            .map(|el| el.attrs().collect())
            .unwrap_or_default();
        for part in [layout, Some(slide)].into_iter().flatten() {
            if let Some(over) = part.root().path(&["clrMapOvr", "overrideClrMapping"]) {
                map.extend(over.attrs());
            }
        }
        Self {
            scheme,
            map,
            major: font("majorFont"),
            minor: font("minorFont"),
            theme,
            master,
            layout,
            defaults,
        }
    }

    fn scheme_colour(&self, name: &str, ph: Option<[u8; 3]>) -> Option<[u8; 3]> {
        if name == "phClr" {
            return ph;
        }
        let mapped = self.map.get(name).copied().unwrap_or(match name {
            "bg1" => "lt1",
            "tx1" => "dk1",
            "bg2" => "lt2",
            "tx2" => "dk2",
            other => other,
        });
        self.scheme.get(mapped).copied()
    }

    fn master_style(&self, style: &str) -> Option<El<'a>> {
        self.master?.root().path(&["txStyles", style])
    }

    /// `+mj-lt` and `+mn-lt` (and the other scripts' forms) are the theme's Latin fonts.
    fn font(&self, face: &str) -> Option<String> {
        let face = if face.starts_with("+mj") {
            self.major?
        } else if face.starts_with("+mn") {
            self.minor?
        } else {
            face
        };
        let face = clean(face);
        (!face.trim().is_empty()).then_some(face)
    }
}

/// Alternate content is read from its first choice here, as the outline reads it.
fn note_lines(parent: El<'_>, lines: &mut Vec<String>) {
    for kid in parent.kids() {
        if kid.is("Fallback") {
            continue;
        }
        if !kid.is("sp") {
            note_lines(kid, lines);
            continue;
        }
        if placeholder(kid).and_then(|ph| ph.attr("type")) != Some("body") {
            continue;
        }
        for p in kid.child("txBody").into_iter().flat_map(El::kids) {
            if !p.is("p") {
                continue;
            }
            let mut text = String::new();
            for part in p.kids() {
                match part.name() {
                    "br" => text.push(' '),
                    _ => text.push_str(part.child("t").map_or("", El::text)),
                }
            }
            let text = clean(&text);
            if !text.trim().is_empty() {
                lines.push(text);
            }
        }
    }
}

fn sp_tree(part: &Part) -> Option<El<'_>> {
    part.root().path(&["cSld", "spTree"])
}

impl DeckReader {
    fn shared(&mut self, name: &str) -> Result<Rc<Part>, DeckError> {
        if let Some(part) = self.parts.get(name) {
            return Ok(Rc::clone(part));
        }
        let part = Rc::new(load(&mut self.package, &mut self.xml, name)?);
        self.parts.insert(name.to_owned(), Rc::clone(&part));
        Ok(part)
    }

    /// The part `from` names by a relationship of `kind`, when the archive holds it.
    fn linked(&mut self, from: Option<&Part>, kind: &str) -> Result<Option<Rc<Part>>, DeckError> {
        match from.and_then(|part| part.target_of(kind)) {
            Some(name) if self.package.has(name) => self.shared(name).map(Some),
            _ => Ok(None),
        }
    }

    fn deck(&mut self) -> Result<LayoutDeck, DeckError> {
        let presentation = load(&mut self.package, &mut self.xml, PRESENTATION)?;
        let root = presentation.root();
        let size = root.child("sldSz");
        let width = size.and_then(|s| s.int("cx")).unwrap_or(9_144_000);
        let height = size.and_then(|s| s.int("cy")).unwrap_or(6_858_000);
        let mut targets = Vec::new();
        for id in root
            .child("sldIdLst")
            .into_iter()
            .flat_map(El::kids)
            .filter(|el| el.is("sldId"))
        {
            if let Some((kind, target)) = id.prefixed("id").and_then(|r| presentation.rels.get(r))
                && kind.ends_with("/slide")
            {
                targets.push(target.clone());
            }
        }
        let cut = targets.len() > MAX_SLIDES;
        targets.truncate(MAX_SLIDES);
        let defaults = root.child("defaultTextStyle");
        let mut slides = Vec::with_capacity(targets.len());
        for (number, target) in (1..).zip(&targets) {
            if self.budget.deck_cut {
                break;
            }
            self.budget.next_slide();
            match self.slide(target, number, defaults) {
                Ok(slide) => slides.push(slide),
                Err(_) if self.xml.out => {
                    self.budget.cut_deck();
                    break;
                }
                Err(error) => return Err(error),
            }
        }
        Ok(LayoutDeck {
            width,
            height,
            slides,
            truncated: cut || self.budget.truncated,
        })
    }

    fn slide(
        &mut self,
        name: &str,
        number: u32,
        defaults: Option<El<'_>>,
    ) -> Result<LayoutSlide, DeckError> {
        let slide = load(&mut self.package, &mut self.xml, name)?;
        let read = self.read_slide(&slide, number, defaults);
        self.xml.give_back(&slide.doc);
        read
    }

    fn read_slide(
        &mut self,
        slide: &Part,
        number: u32,
        defaults: Option<El<'_>>,
    ) -> Result<LayoutSlide, DeckError> {
        let layout = self.linked(Some(slide), "/slideLayout")?;
        let master = self.linked(layout.as_deref(), "/slideMaster")?;
        let theme = self.linked(master.as_deref(), "/theme")?;
        let (layout, master) = (layout.as_deref(), master.as_deref());
        let cx = Ctx::new(slide, layout, master, theme.as_deref(), defaults);
        let root = slide.root();
        let shown =
            |part: Option<&Part>| part.is_none_or(|p| p.root().flag("showMasterSp") != Some(false));
        let mut shapes = Vec::new();
        if shown(Some(slide)) {
            if shown(layout) {
                self.shapes_of(&cx, master, &mut shapes);
            }
            self.shapes_of(&cx, layout, &mut shapes);
        }
        if let Some(tree) = sp_tree(slide) {
            self.tree(&cx, slide, tree, Map::ID, 0, true, &mut shapes);
        }
        Ok(LayoutSlide {
            number,
            hidden: root.flag("show") == Some(false),
            background: self.background(&cx, [Some(slide), layout, master]),
            shapes,
            notes: self.notes(slide)?,
        })
    }

    /// The notes slide's body placeholder text, one line a paragraph, as the outline reads it.
    fn notes(&mut self, slide: &Part) -> Result<Option<String>, DeckError> {
        let Some(name) = slide.target_of("/notesSlide") else {
            return Ok(None);
        };
        if !self.package.has(name) {
            return Ok(None);
        }
        let notes = parse(&self.package.read(name)?, &mut self.xml)?;
        let mut lines = Vec::new();
        note_lines(notes.root(), &mut lines);
        self.xml.give_back(&notes);
        let text = lines.join("\n");
        Ok((!lines.is_empty() && self.budget.notes(&text)).then_some(text))
    }

    /// A layout's or master's own shapes; its placeholders are drawn only through the slide's.
    fn shapes_of<'a>(&mut self, cx: &Ctx<'a>, part: Option<&'a Part>, out: &mut Vec<Shape>) {
        if let Some(part) = part
            && let Some(tree) = sp_tree(part)
        {
            self.tree(cx, part, tree, Map::ID, 0, false, out);
        }
    }
}

/// Slide EMUs from a group's child coordinates: `slide = scale * child + offset`.
#[derive(Clone, Copy)]
struct Map {
    sx: f64,
    sy: f64,
    tx: f64,
    ty: f64,
}

struct Frame {
    x: Emu,
    y: Emu,
    w: Emu,
    h: Emu,
    rotation: f64,
    flip_h: bool,
    flip_v: bool,
}

fn emu(value: f64) -> Emu {
    value.round() as Emu
}

fn pair(el: Option<El<'_>>, a: &str, b: &str) -> (f64, f64) {
    let get = |key| el.and_then(|e| e.int(key)).unwrap_or(0) as f64;
    (get(a), get(b))
}

impl Map {
    const ID: Self = Self {
        sx: 1.0,
        sy: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    fn place(self, xfrm: Option<El<'_>>) -> Frame {
        let (x, y) = pair(xfrm.and_then(|x| x.child("off")), "x", "y");
        let (w, h) = pair(xfrm.and_then(|x| x.child("ext")), "cx", "cy");
        let flag = |key| xfrm.and_then(|x| x.flag(key)).unwrap_or(false);
        Frame {
            x: emu(self.sx * x + self.tx),
            y: emu(self.sy * y + self.ty),
            w: emu(self.sx * w),
            h: emu(self.sy * h),
            rotation: xfrm.and_then(|x| x.int("rot")).unwrap_or(0) as f64 / 60_000.0,
            flip_h: flag("flipH"),
            flip_v: flag("flipV"),
        }
    }

    /// The map for a group's children, through its `chOff` and `chExt`.
    fn into_group(self, xfrm: Option<El<'_>>) -> Self {
        let child = |name| xfrm.and_then(|x| x.child(name));
        let (ox, oy) = pair(child("off"), "x", "y");
        let (ew, eh) = pair(child("ext"), "cx", "cy");
        let (cx, cy) = pair(child("chOff"), "x", "y");
        let (cw, ch) = pair(child("chExt"), "cx", "cy");
        let kx = if cw == 0.0 { 1.0 } else { ew / cw };
        let ky = if ch == 0.0 { 1.0 } else { eh / ch };
        Self {
            sx: self.sx * kx,
            sy: self.sy * ky,
            tx: self.sx * (ox - cx * kx) + self.tx,
            ty: self.sy * (oy - cy * ky) + self.ty,
        }
    }
}

fn placed(frame: Frame, kind: ShapeKind) -> Shape {
    Shape {
        x: frame.x,
        y: frame.y,
        w: frame.w,
        h: frame.h,
        rotation: frame.rotation,
        flip_h: frame.flip_h,
        flip_v: frame.flip_v,
        kind,
    }
}

fn missing(label: &str) -> ShapeKind {
    ShapeKind::Missing {
        label: label.to_owned(),
    }
}

fn placeholder(shape: El<'_>) -> Option<El<'_>> {
    shape
        .kids()
        .find(|kid| kid.name().starts_with("nv"))?
        .path(&["nvPr", "ph"])
}

/// `body`, `obj` and no type are body; `title` and `ctrTitle` are title; others by type.
fn class(kind: Option<&str>) -> &str {
    match kind.unwrap_or("obj") {
        "body" | "obj" => "body",
        "title" | "ctrTitle" => "title",
        other => other,
    }
}

/// The master's text style for a placeholder type.
fn style_of(kind: Option<&str>) -> &'static str {
    match class(kind) {
        "title" => "titleStyle",
        "dt" | "ftr" | "sldNum" | "hdr" | "sldImg" => "otherStyle",
        _ => "bodyStyle",
    }
}

/// The placeholder in `part`'s tree matching `idx` (when asked), else the type, else its class.
fn find_ph<'a>(part: Option<&'a Part>, idx: Option<&str>, kind: Option<&str>) -> Option<El<'a>> {
    let part = part?;
    let found = &part.placeholders;
    let at = idx
        .and_then(|idx| found.by_idx.get(idx))
        .or_else(|| found.by_type.get(kind.unwrap_or("obj")))
        .or_else(|| found.by_class.get(class(kind)))
        .or_else(|| {
            (style_of(kind) == "bodyStyle")
                .then(|| found.by_class.get("body"))
                .flatten()
        })?;
    Some(El {
        doc: &part.doc,
        at: *at,
    })
}

/// A shape and the placeholders it inherits from, nearest first, with the master's text style.
struct Chain<'a> {
    shapes: Vec<El<'a>>,
    style: &'static str,
}

fn chain<'a>(cx: &Ctx<'a>, shape: El<'a>, slide: bool) -> Chain<'a> {
    let Some(ph) = placeholder(shape).filter(|_| slide) else {
        return Chain {
            shapes: vec![shape],
            style: "otherStyle",
        };
    };
    let kind = ph.attr("type");
    let in_layout = find_ph(cx.layout, ph.attr("idx"), kind);
    let layout_kind = in_layout.and_then(placeholder).and_then(|p| p.attr("type"));
    let master_kind = if in_layout.is_some() {
        layout_kind
    } else {
        kind
    };
    let in_master = find_ph(cx.master, None, master_kind);
    Chain {
        shapes: [Some(shape), in_layout, in_master]
            .into_iter()
            .flatten()
            .collect(),
        style: style_of(kind.or(layout_kind)),
    }
}

impl<'a> Chain<'a> {
    fn first<T>(&self, find: impl FnMut(&El<'a>) -> Option<T>) -> Option<T> {
        self.shapes.iter().find_map(find)
    }

    fn all(&self, path: &[&str]) -> Vec<El<'a>> {
        self.shapes.iter().filter_map(|s| s.path(path)).collect()
    }
}

fn geometry(sp_pr: El<'_>) -> Option<Geometry> {
    sp_pr.kids().find_map(|kid| match kid.name() {
        "prstGeom" => Some(match kid.attr("prst") {
            Some("rect") => Geometry::Rect,
            Some("roundRect") => Geometry::RoundRect,
            Some("ellipse") => Geometry::Ellipse,
            Some("line" | "straightConnector1") => Geometry::Line,
            _ => Geometry::Other,
        }),
        "custGeom" => Some(Geometry::Other),
        _ => None,
    })
}

fn crop(rect: Option<El<'_>>) -> [f64; 4] {
    ["l", "t", "r", "b"].map(|key| {
        rect.and_then(|r| r.int(key))
            .map_or(0.0, |v| (v as f64 / 100_000.0).clamp(0.0, 1.0))
    })
}

impl DeckReader {
    /// Shapes in z-order; alternate content gives its fallback.
    #[allow(clippy::too_many_arguments)]
    fn tree<'a>(
        &mut self,
        cx: &Ctx<'a>,
        src: &'a Part,
        parent: El<'a>,
        map: Map,
        depth: usize,
        slide: bool,
        out: &mut Vec<Shape>,
    ) {
        for kid in parent.kids() {
            if self.budget.stopped() {
                return;
            }
            if !slide && placeholder(kid).is_some() {
                continue;
            }
            let shape = match kid.name() {
                "sp" | "cxnSp" => self.boxed(cx, kid, map, slide),
                "pic" => self.picture(cx, src, kid, map, slide),
                "graphicFrame" => self.graphic(cx, kid, map),
                "grpSp" => {
                    if depth >= MAX_GROUP_DEPTH {
                        self.budget.cut_slide();
                        return;
                    }
                    if !self.budget.shape() {
                        return;
                    }
                    let xfrm = kid.path(&["grpSpPr", "xfrm"]);
                    let mut shapes = Vec::new();
                    let inner = map.into_group(xfrm);
                    self.tree(cx, src, kid, inner, depth + 1, slide, &mut shapes);
                    Some(placed(map.place(xfrm), ShapeKind::Group { shapes }))
                }
                "AlternateContent" => {
                    if let Some(fallback) = kid.child("Fallback") {
                        self.tree(cx, src, fallback, map, depth, slide, out);
                    }
                    None
                }
                _ => None,
            };
            out.extend(shape);
        }
    }

    fn boxed<'a>(&mut self, cx: &Ctx<'a>, sp: El<'a>, map: Map, slide: bool) -> Option<Shape> {
        if !self.budget.shape() {
            return None;
        }
        let chain = chain(cx, sp, slide);
        let sp_pr = chain.all(&["spPr"]);
        let xfrm = sp_pr.iter().find_map(|pr| pr.child("xfrm"));
        let text = match sp.child("txBody") {
            Some(body) => {
                let (insets, anchor, scale) = body_props(&chain.all(&["txBody", "bodyPr"]));
                let mut styles = chain.all(&["txBody", "lstStyle"]);
                styles.extend(cx.master_style(chain.style));
                styles.extend(cx.defaults);
                self.text(cx, body, insets, anchor, scale, &styles)
            }
            None => None,
        };
        let kind = ShapeKind::Box {
            geometry: if sp.is("cxnSp") {
                Geometry::Line
            } else {
                sp_pr
                    .iter()
                    .find_map(|pr| geometry(*pr))
                    .unwrap_or(Geometry::Rect)
            },
            fill: sp_pr.iter().find_map(|pr| fill_in(cx, *pr, None)).flatten(),
            line: sp_pr
                .iter()
                .find_map(|pr| pr.child("ln"))
                .and_then(|ln| line_style(cx, ln)),
            text,
        };
        Some(placed(map.place(xfrm), kind))
    }

    fn picture<'a>(
        &mut self,
        cx: &Ctx<'a>,
        src: &'a Part,
        pic: El<'a>,
        map: Map,
        slide: bool,
    ) -> Option<Shape> {
        if !self.budget.shape() {
            return None;
        }
        let xfrm = chain(cx, pic, slide).first(|s| s.path(&["spPr", "xfrm"]));
        let fill = pic.child("blipFill");
        let kind = match self.blip_part(src, fill) {
            Some(part) => ShapeKind::Picture {
                part,
                crop: crop(fill.and_then(|f| f.child("srcRect"))),
            },
            None => missing(PICTURE_NOT_SHOWN),
        };
        Some(placed(map.place(xfrm), kind))
    }

    /// The part a `blipFill` embeds, through `src`'s relationships, when the archive holds it.
    fn blip_part(&self, src: &Part, fill: Option<El<'_>>) -> Option<String> {
        let id = fill?.child("blip")?.prefixed("embed")?;
        src.target(id)
            .filter(|part| self.package.has(part))
            .map(str::to_owned)
    }

    fn graphic<'a>(&mut self, cx: &Ctx<'a>, frame: El<'a>, map: Map) -> Option<Shape> {
        if !self.budget.shape() {
            return None;
        }
        let data = frame.path(&["graphic", "graphicData"]);
        let uri = data.and_then(|d| d.attr("uri")).unwrap_or_default();
        let kind = match data.and_then(|d| d.child("tbl")) {
            Some(table) if uri.ends_with("/table") => self.table(cx, table, map),
            _ if uri.ends_with("/chart") => missing(CHART_NOT_SHOWN),
            _ => missing(GRAPHIC_NOT_SHOWN),
        };
        Some(placed(map.place(frame.child("xfrm")), kind))
    }

    /// One cell a grid column: a row with fewer is filled with empty cells, extra ones dropped.
    fn table<'a>(&mut self, cx: &Ctx<'a>, table: El<'a>, map: Map) -> ShapeKind {
        let columns: Vec<Emu> = table
            .child("tblGrid")
            .into_iter()
            .flat_map(El::kids)
            .filter(|el| el.is("gridCol"))
            .map(|col| emu(col.int("w").unwrap_or(0) as f64 * map.sx))
            .collect();
        let mut styles: Vec<El<'a>> = cx.master_style("otherStyle").into_iter().collect();
        styles.extend(cx.defaults);
        let mut rows = Vec::new();
        for row in table.kids().filter(|el| el.is("tr")) {
            let mut cells = Vec::with_capacity(columns.len());
            for tc in row.kids().filter(|el| el.is("tc")).take(columns.len()) {
                cells.push(self.cell(cx, tc, &styles));
            }
            cells.resize_with(columns.len(), || LayoutCell {
                text: None,
                fill: None,
                span: 1,
                row_span: 1,
            });
            rows.push(LayoutRow {
                height: emu(row.int("h").unwrap_or(0) as f64 * map.sy),
                cells,
            });
        }
        ShapeKind::Table { columns, rows }
    }

    fn cell<'a>(&mut self, cx: &Ctx<'a>, tc: El<'a>, styles: &[El<'a>]) -> LayoutCell {
        if tc.flag("hMerge") == Some(true) || tc.flag("vMerge") == Some(true) {
            return LayoutCell {
                text: None,
                fill: None,
                span: 0,
                row_span: 0,
            };
        }
        let pr = tc.child("tcPr");
        let inset = |key, n: usize| pr.and_then(|p| p.int(key)).unwrap_or(DEFAULT_INSETS[n]);
        let insets = [
            inset("marL", 0),
            inset("marT", 1),
            inset("marR", 2),
            inset("marB", 3),
        ];
        let anchor = anchor(pr.and_then(|p| p.attr("anchor")));
        let text = tc.child("txBody").and_then(|body| {
            let mut chain: Vec<El<'a>> = body.child("lstStyle").into_iter().collect();
            chain.extend_from_slice(styles);
            self.text(cx, body, insets, anchor, 1.0, &chain)
        });
        let span = |key| {
            tc.int(key)
                .and_then(|n| u32::try_from(n).ok())
                .filter(|n| *n >= 1)
                .unwrap_or(1)
        };
        LayoutCell {
            text,
            fill: pr.and_then(|p| fill_in(cx, p, None)).flatten(),
            span: span("gridSpan"),
            row_span: span("rowSpan"),
        }
    }

    /// `None` when no paragraph holds a run. `styles` are the list styles, nearest first.
    fn text<'a>(
        &mut self,
        cx: &Ctx<'a>,
        body: El<'a>,
        insets: [Emu; 4],
        anchor: Anchor,
        font_scale: f64,
        styles: &[El<'a>],
    ) -> Option<LayoutText> {
        let is_run = |el: El<'_>| el.is("r") || el.is("fld");
        let paragraphs = || body.kids().filter(|el| el.is("p"));
        if !paragraphs().any(|p| p.kids().any(is_run)) {
            return None;
        }
        let mut numbers = Numbers::default();
        let mut out = Vec::new();
        for p in paragraphs() {
            if self.budget.stopped() {
                break;
            }
            let ppr = p.child("pPr");
            let level = ppr.and_then(|pr| pr.int("lvl")).unwrap_or(0).clamp(0, 8) as usize;
            let mut chain: Vec<El<'a>> = ppr.into_iter().collect();
            chain.extend(styles.iter().filter_map(|s| s.child(LEVELS[level])));
            let runs = self.runs(cx, p, &chain);
            let bullet = if runs.is_empty() {
                None
            } else {
                numbers.bullet(&chain, level)
            };
            out.push(LayoutParagraph {
                align: match chain.iter().find_map(|el| el.attr("algn")) {
                    Some("ctr") => Align::Center,
                    Some("r") => Align::Right,
                    Some("just" | "justLow" | "dist" | "thaiDist") => Align::Justify,
                    _ => Align::Left,
                },
                level: level as u32,
                indent: chain.iter().find_map(|el| el.int("marL")).unwrap_or(0),
                bullet,
                runs,
            });
        }
        out.iter()
            .any(|p| !p.runs.is_empty())
            .then_some(LayoutText {
                insets,
                anchor,
                font_scale,
                paragraphs: out,
            })
    }

    /// Runs and fields as their text, a line break as `\n`; missing styles from `chain`.
    fn runs<'a>(&mut self, cx: &Ctx<'a>, p: El<'a>, chain: &[El<'a>]) -> Vec<LayoutRun> {
        let defaults: Vec<El<'a>> = chain.iter().filter_map(|el| el.child("defRPr")).collect();
        let mut runs = Vec::new();
        for kid in p.kids() {
            let text = match kid.name() {
                "r" | "fld" => clean(kid.child("t").map_or("", El::text)),
                "br" => "\n".to_owned(),
                _ => continue,
            };
            if !self.budget.run(&text) {
                break;
            }
            let mut props: Vec<El<'a>> = kid.child("rPr").into_iter().collect();
            props.extend_from_slice(&defaults);
            runs.push(run_style(cx, text, &props));
        }
        runs
    }

    /// The first of the parts' backgrounds; a `bgRef` takes the theme's fill style.
    fn background<'a>(&self, cx: &Ctx<'a>, parts: [Option<&'a Part>; 3]) -> Option<Background> {
        for part in parts.into_iter().flatten() {
            let Some(bg) = part.root().path(&["cSld", "bg"]) else {
                continue;
            };
            let found = if let Some(pr) = bg.child("bgPr") {
                pr.kids().find_map(|el| self.paint(cx, part, el, None))
            } else {
                bg.child("bgRef")
                    .and_then(|reference| self.referenced(cx, reference))
            };
            if let Some(background) = found {
                return background;
            }
        }
        None
    }

    /// A `bgRef`'s entry in the theme's fill styles, its `phClr` the reference's colour.
    fn referenced<'a>(&self, cx: &Ctx<'a>, reference: El<'a>) -> Option<Option<Background>> {
        let ph = colour_in(cx, reference, None);
        let idx = reference.int("idx").unwrap_or(0);
        let (list, n) = if idx >= 1001 {
            ("bgFillStyleLst", idx - 1001)
        } else {
            ("fillStyleLst", idx - 1)
        };
        let theme = cx.theme?;
        let styles = theme.root().path(&["themeElements", "fmtScheme", list])?;
        let entry = styles.kids().nth(usize::try_from(n).ok()?)?;
        self.paint(cx, theme, entry, ph)
    }

    fn paint<'a>(
        &self,
        cx: &Ctx<'a>,
        src: &'a Part,
        el: El<'a>,
        ph: Option<[u8; 3]>,
    ) -> Option<Option<Background>> {
        if el.is("blipFill") {
            let part = self.blip_part(src, Some(el));
            return Some(part.map(|part| Background::Part { part }));
        }
        fill(cx, el, ph).map(|colour| colour.map(|colour| Background::Colour { colour }))
    }
}

fn body_props(body_prs: &[El<'_>]) -> ([Emu; 4], Anchor, f64) {
    let int = |key| body_prs.iter().find_map(|pr| pr.int(key));
    let keys = ["lIns", "tIns", "rIns", "bIns"];
    let insets = [0, 1, 2, 3].map(|n| int(keys[n]).unwrap_or(DEFAULT_INSETS[n]));
    let fit = body_prs.iter().find_map(|pr| {
        pr.kids()
            .find(|el| matches!(el.name(), "normAutofit" | "noAutofit" | "spAutoFit"))
    });
    let scale = fit
        .filter(|el| el.is("normAutofit"))
        .and_then(|el| el.int("fontScale"))
        .filter(|v| (1..=100_000).contains(v))
        .map_or(1.0, |v| v as f64 / 100_000.0);
    let anchor = anchor(body_prs.iter().find_map(|pr| pr.attr("anchor")));
    (insets, anchor, scale)
}

fn anchor(value: Option<&str>) -> Anchor {
    match value {
        Some("ctr") => Anchor::Middle,
        Some("b") => Anchor::Bottom,
        _ => Anchor::Top,
    }
}

fn run_style(cx: &Ctx<'_>, text: String, props: &[El<'_>]) -> LayoutRun {
    let on = |key| props.iter().find_map(|el| el.flag(key)).unwrap_or(false);
    LayoutRun {
        text,
        size: props
            .iter()
            .find_map(|el| el.int("sz"))
            .filter(|sz| *sz > 0)
            .map(|sz| sz.min(400_000) as f64 / 100.0),
        bold: on("b"),
        italic: on("i"),
        underline: props
            .iter()
            .find_map(|el| el.attr("u"))
            .is_some_and(|u| u != "none"),
        colour: props.iter().find_map(|el| fill_in(cx, *el, None)).flatten(),
        font: props
            .iter()
            .find_map(|el| el.child("latin")?.attr("typeface"))
            .and_then(|face| cx.font(face)),
    }
}

/// Each level's running number: the next paragraph at that level with the same scheme counts
/// on; a shallower paragraph, or another bullet at that level, starts it again.
#[derive(Default)]
struct Numbers<'a> {
    levels: [Option<(&'a str, i64, i64)>; 9],
}

impl<'a> Numbers<'a> {
    fn bullet(&mut self, chain: &[El<'a>], level: usize) -> Option<String> {
        for deeper in self.levels.iter_mut().skip(level + 1) {
            *deeper = None;
        }
        let mark = chain.iter().find_map(|el| {
            el.kids()
                .find(|kid| matches!(kid.name(), "buNone" | "buChar" | "buAutoNum"))
        });
        let Some(mark) = mark.filter(|m| m.is("buAutoNum")) else {
            self.levels[level] = None;
            let symbol = mark.filter(|m| m.is("buChar"))?.attr("char")?;
            let symbol: String = clean(symbol).chars().take(4).collect();
            return (!symbol.is_empty()).then_some(symbol);
        };
        let scheme = mark.attr("type").unwrap_or("arabicPeriod");
        let start = mark.int("startAt").unwrap_or(1).clamp(1, 32_767);
        let n = match self.levels[level] {
            Some((s, from, n)) if s == scheme && from == start => n + 1,
            _ => start,
        };
        self.levels[level] = Some((scheme, start, n));
        Some(auto_number(scheme, n))
    }
}

/// `1.`, `a)`, `(iv)` and so on; a scheme not drawn here counts as `1.`.
fn auto_number(scheme: &str, n: i64) -> String {
    let styles = ["arabic", "alphaLc", "alphaUc", "romanLc", "romanUc"];
    let (style, form) = styles
        .iter()
        .find_map(|s| scheme.strip_prefix(s).map(|rest| (*s, rest)))
        .unwrap_or(("arabic", "Period"));
    let core = match style {
        "alphaLc" => alpha(n),
        "alphaUc" => alpha(n).to_ascii_uppercase(),
        "romanLc" => roman(n).to_ascii_lowercase(),
        "romanUc" => roman(n),
        _ => n.to_string(),
    };
    match form {
        "ParenR" => format!("{core})"),
        "ParenBoth" => format!("({core})"),
        "Plain" => core,
        _ => format!("{core}."),
    }
}

/// a … z, then aa … zz, as the format counts.
fn alpha(n: i64) -> String {
    let n = n.clamp(1, 26 * 40) - 1;
    let letter = char::from(b'a' + (n % 26) as u8);
    std::iter::repeat_n(letter, (n / 26 + 1) as usize).collect()
}

fn roman(n: i64) -> String {
    if !(1..4000).contains(&n) {
        return n.to_string();
    }
    let marks = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut left = n;
    let mut out = String::new();
    for (value, mark) in marks {
        while left >= value {
            out.push_str(mark);
            left -= value;
        }
    }
    out
}

/// The first fill among `holder`'s children: `None` when it has none, `Some(None)` for no fill.
fn fill_in(cx: &Ctx<'_>, holder: El<'_>, ph: Option<[u8; 3]>) -> Option<Option<String>> {
    holder.kids().find_map(|el| fill(cx, el, ph))
}

/// A gradient by its first stop, a pattern by its foreground; a picture fill is not drawn.
fn fill(cx: &Ctx<'_>, el: El<'_>, ph: Option<[u8; 3]>) -> Option<Option<String>> {
    let colour = match el.name() {
        "noFill" | "blipFill" | "grpFill" => None,
        "solidFill" => colour_in(cx, el, ph),
        "gradFill" => el
            .path(&["gsLst", "gs"])
            .and_then(|stop| colour_in(cx, stop, ph)),
        "pattFill" => el.child("fgClr").and_then(|fg| colour_in(cx, fg, ph)),
        _ => return None,
    };
    Some(colour.and_then(hex))
}

fn line_style(cx: &Ctx<'_>, ln: El<'_>) -> Option<LineStyle> {
    Some(LineStyle {
        colour: fill_in(cx, ln, None)??,
        width: ln.int("w").unwrap_or(DEFAULT_LINE).max(0),
    })
}

/// `#rrggbb`, checked before it leaves the core.
fn hex([r, g, b]: [u8; 3]) -> Option<String> {
    let text = format!("#{r:02x}{g:02x}{b:02x}");
    let bytes = text.as_bytes();
    let checked = bytes.len() == 7
        && bytes[0] == b'#'
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b));
    checked.then_some(text)
}

fn colour_in(cx: &Ctx<'_>, holder: El<'_>, ph: Option<[u8; 3]>) -> Option<[u8; 3]> {
    holder.kids().find_map(|el| colour(cx, el, ph))
}

fn colour(cx: &Ctx<'_>, el: El<'_>, ph: Option<[u8; 3]>) -> Option<[u8; 3]> {
    let base = match el.name() {
        "schemeClr" => cx.scheme_colour(el.attr("val")?, ph),
        _ => plain_colour(el),
    }?;
    Some(modified(base, el))
}

/// A colour that needs no theme: `srgbClr`, `sysClr` (its `lastClr`) and `prstClr`.
fn plain_colour(el: El<'_>) -> Option<[u8; 3]> {
    match el.name() {
        "srgbClr" => rgb(el.attr("val")?),
        "sysClr" => el.attr("lastClr").and_then(rgb).or(match el.attr("val")? {
            "windowText" => Some([0, 0, 0]),
            "window" => Some([255, 255, 255]),
            _ => None,
        }),
        "prstClr" => preset(el.attr("val")?),
        _ => None,
    }
}

fn rgb(text: &str) -> Option<[u8; 3]> {
    let text = text.trim();
    if text.len() != 6 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(text, 16).ok()?;
    Some(split(value))
}

fn split(value: u32) -> [u8; 3] {
    let [_, r, g, b] = value.to_be_bytes();
    [r, g, b]
}

/// `lumMod`, `lumOff`, `tint` and `shade` on the HSL luminance, in the order they appear.
fn modified(base: [u8; 3], el: El<'_>) -> [u8; 3] {
    let mut hsl: Option<[f64; 3]> = None;
    for kid in el.kids() {
        let Some(v) = kid.int("val").map(|v| v as f64 / 100_000.0) else {
            continue;
        };
        let [h, s, l] = hsl.unwrap_or_else(|| to_hsl(base));
        let l = match kid.name() {
            "lumMod" => l * v,
            "lumOff" => l + v,
            "tint" => l * v + (1.0 - v),
            "shade" => l * v,
            _ => continue,
        };
        hsl = Some([h, s, l.clamp(0.0, 1.0)]);
    }
    hsl.map_or(base, from_hsl)
}

fn to_hsl([r, g, b]: [u8; 3]) -> [f64; 3] {
    let [r, g, b] = [r, g, b].map(|c| f64::from(c) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return [0.0, 0.0, l];
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h * 60.0, s, l]
}

fn from_hsl([h, s, l]: [f64; 3]) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r, g, b].map(|v| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8)
}

/// `prstClr` names: `dk`, `lt` and `med` stand for dark, light and medium.
fn preset(name: &str) -> Option<[u8; 3]> {
    let long = [("dk", "dark"), ("lt", "light"), ("med", "medium")]
        .iter()
        .find_map(|(short, full)| {
            let rest = name.strip_prefix(short)?;
            rest.starts_with(|c: char| c.is_ascii_uppercase())
                .then(|| format!("{full}{rest}"))
        })
        .unwrap_or_else(|| name.to_owned())
        .to_ascii_lowercase();
    NAMED_COLOURS
        .iter()
        .find(|(n, _)| *n == long)
        .map(|(_, value)| split(*value))
}

const NAMED_COLOURS: [(&str, u32); 147] = [
    ("aliceblue", 0xf0f8ff),
    ("antiquewhite", 0xfaebd7),
    ("aqua", 0x00ffff),
    ("aquamarine", 0x7fffd4),
    ("azure", 0xf0ffff),
    ("beige", 0xf5f5dc),
    ("bisque", 0xffe4c4),
    ("black", 0x000000),
    ("blanchedalmond", 0xffebcd),
    ("blue", 0x0000ff),
    ("blueviolet", 0x8a2be2),
    ("brown", 0xa52a2a),
    ("burlywood", 0xdeb887),
    ("cadetblue", 0x5f9ea0),
    ("chartreuse", 0x7fff00),
    ("chocolate", 0xd2691e),
    ("coral", 0xff7f50),
    ("cornflowerblue", 0x6495ed),
    ("cornsilk", 0xfff8dc),
    ("crimson", 0xdc143c),
    ("cyan", 0x00ffff),
    ("darkblue", 0x00008b),
    ("darkcyan", 0x008b8b),
    ("darkgoldenrod", 0xb8860b),
    ("darkgray", 0xa9a9a9),
    ("darkgreen", 0x006400),
    ("darkgrey", 0xa9a9a9),
    ("darkkhaki", 0xbdb76b),
    ("darkmagenta", 0x8b008b),
    ("darkolivegreen", 0x556b2f),
    ("darkorange", 0xff8c00),
    ("darkorchid", 0x9932cc),
    ("darkred", 0x8b0000),
    ("darksalmon", 0xe9967a),
    ("darkseagreen", 0x8fbc8f),
    ("darkslateblue", 0x483d8b),
    ("darkslategray", 0x2f4f4f),
    ("darkslategrey", 0x2f4f4f),
    ("darkturquoise", 0x00ced1),
    ("darkviolet", 0x9400d3),
    ("deeppink", 0xff1493),
    ("deepskyblue", 0x00bfff),
    ("dimgray", 0x696969),
    ("dimgrey", 0x696969),
    ("dodgerblue", 0x1e90ff),
    ("firebrick", 0xb22222),
    ("floralwhite", 0xfffaf0),
    ("forestgreen", 0x228b22),
    ("fuchsia", 0xff00ff),
    ("gainsboro", 0xdcdcdc),
    ("ghostwhite", 0xf8f8ff),
    ("gold", 0xffd700),
    ("goldenrod", 0xdaa520),
    ("gray", 0x808080),
    ("green", 0x008000),
    ("greenyellow", 0xadff2f),
    ("grey", 0x808080),
    ("honeydew", 0xf0fff0),
    ("hotpink", 0xff69b4),
    ("indianred", 0xcd5c5c),
    ("indigo", 0x4b0082),
    ("ivory", 0xfffff0),
    ("khaki", 0xf0e68c),
    ("lavender", 0xe6e6fa),
    ("lavenderblush", 0xfff0f5),
    ("lawngreen", 0x7cfc00),
    ("lemonchiffon", 0xfffacd),
    ("lightblue", 0xadd8e6),
    ("lightcoral", 0xf08080),
    ("lightcyan", 0xe0ffff),
    ("lightgoldenrodyellow", 0xfafad2),
    ("lightgray", 0xd3d3d3),
    ("lightgreen", 0x90ee90),
    ("lightgrey", 0xd3d3d3),
    ("lightpink", 0xffb6c1),
    ("lightsalmon", 0xffa07a),
    ("lightseagreen", 0x20b2aa),
    ("lightskyblue", 0x87cefa),
    ("lightslategray", 0x778899),
    ("lightslategrey", 0x778899),
    ("lightsteelblue", 0xb0c4de),
    ("lightyellow", 0xffffe0),
    ("lime", 0x00ff00),
    ("limegreen", 0x32cd32),
    ("linen", 0xfaf0e6),
    ("magenta", 0xff00ff),
    ("maroon", 0x800000),
    ("mediumaquamarine", 0x66cdaa),
    ("mediumblue", 0x0000cd),
    ("mediumorchid", 0xba55d3),
    ("mediumpurple", 0x9370db),
    ("mediumseagreen", 0x3cb371),
    ("mediumslateblue", 0x7b68ee),
    ("mediumspringgreen", 0x00fa9a),
    ("mediumturquoise", 0x48d1cc),
    ("mediumvioletred", 0xc71585),
    ("midnightblue", 0x191970),
    ("mintcream", 0xf5fffa),
    ("mistyrose", 0xffe4e1),
    ("moccasin", 0xffe4b5),
    ("navajowhite", 0xffdead),
    ("navy", 0x000080),
    ("oldlace", 0xfdf5e6),
    ("olive", 0x808000),
    ("olivedrab", 0x6b8e23),
    ("orange", 0xffa500),
    ("orangered", 0xff4500),
    ("orchid", 0xda70d6),
    ("palegoldenrod", 0xeee8aa),
    ("palegreen", 0x98fb98),
    ("paleturquoise", 0xafeeee),
    ("palevioletred", 0xdb7093),
    ("papayawhip", 0xffefd5),
    ("peachpuff", 0xffdab9),
    ("peru", 0xcd853f),
    ("pink", 0xffc0cb),
    ("plum", 0xdda0dd),
    ("powderblue", 0xb0e0e6),
    ("purple", 0x800080),
    ("red", 0xff0000),
    ("rosybrown", 0xbc8f8f),
    ("royalblue", 0x4169e1),
    ("saddlebrown", 0x8b4513),
    ("salmon", 0xfa8072),
    ("sandybrown", 0xf4a460),
    ("seagreen", 0x2e8b57),
    ("seashell", 0xfff5ee),
    ("sienna", 0xa0522d),
    ("silver", 0xc0c0c0),
    ("skyblue", 0x87ceeb),
    ("slateblue", 0x6a5acd),
    ("slategray", 0x708090),
    ("slategrey", 0x708090),
    ("snow", 0xfffafa),
    ("springgreen", 0x00ff7f),
    ("steelblue", 0x4682b4),
    ("tan", 0xd2b48c),
    ("teal", 0x008080),
    ("thistle", 0xd8bfd8),
    ("tomato", 0xff6347),
    ("turquoise", 0x40e0d0),
    ("violet", 0xee82ee),
    ("wheat", 0xf5deb3),
    ("white", 0xffffff),
    ("whitesmoke", 0xf5f5f5),
    ("yellow", 0xffff00),
    ("yellowgreen", 0x9acd32),
];

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use zip::write::{SimpleFileOptions, ZipWriter};

    use super::*;
    use crate::MAX_PART_BYTES;

    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

    struct Fake {
        slide: String,
        layout: String,
        notes: Option<String>,
    }

    fn fake(slide: &str, layout: &str) -> Fake {
        Fake {
            slide: slide.to_owned(),
            layout: layout.to_owned(),
            notes: None,
        }
    }

    fn rels(list: &[(&str, &str)]) -> String {
        let items: String = list
            .iter()
            .enumerate()
            .map(|(n, (kind, target))| {
                format!(r#"<Relationship Id="rId{n}" Type="{REL}/{kind}" Target="{target}"/>"#)
            })
            .collect();
        format!(r#"<Relationships xmlns="p">{items}</Relationships>"#)
    }

    fn read(slides: &[Fake]) -> Result<LayoutDeck, DeckError> {
        let file = tempfile::tempfile().unwrap();
        let mut zip = ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        let mut put = |name: &str, body: &str| {
            zip.start_file(name, options).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        };
        let ids: String = (0..slides.len())
            .map(|n| format!(r#"<p:sldId id="{}" r:id="rId{n}"/>"#, 256 + n))
            .collect();
        put(
            PRESENTATION,
            &format!(
                r#"<p:presentation xmlns:p="p" xmlns:r="r"><p:sldIdLst>{ids}</p:sldIdLst></p:presentation>"#
            ),
        );
        let targets: Vec<String> = (1..=slides.len())
            .map(|n| format!("slides/slide{n}.xml"))
            .collect();
        let list: Vec<(&str, &str)> = targets.iter().map(|t| ("slide", t.as_str())).collect();
        put("ppt/_rels/presentation.xml.rels", &rels(&list));
        for (n, slide) in (1..).zip(slides) {
            let layout = format!("../slideLayouts/slideLayout{n}.xml");
            let notes = format!("../notesSlides/notesSlide{n}.xml");
            let mut links = vec![("slideLayout", layout.as_str())];
            if let Some(body) = &slide.notes {
                links.push(("notesSlide", notes.as_str()));
                put(&format!("ppt/notesSlides/notesSlide{n}.xml"), body);
            }
            put(&format!("ppt/slides/slide{n}.xml"), &slide.slide);
            put(
                &format!("ppt/slides/_rels/slide{n}.xml.rels"),
                &rels(&links),
            );
            put(
                &format!("ppt/slideLayouts/slideLayout{n}.xml"),
                &slide.layout,
            );
        }
        let mut file = zip.finish().unwrap();
        std::io::Seek::rewind(&mut file).unwrap();
        read_layout(file)
    }

    fn part(root: &str, inner: &str) -> String {
        format!(
            r#"<p:{root} xmlns:p="p" xmlns:a="a"><p:cSld>{inner}<p:spTree/></p:cSld></p:{root}>"#
        )
    }

    /// A part padded with `count` empty elements, the cheapest bytes an element costs.
    fn padded(root: &str, count: usize) -> String {
        part(root, &"<a/>".repeat(count))
    }

    #[test]
    fn elements_and_attributes_are_taken_from_the_budget_and_given_back() {
        let mut budget = XmlBudget::default();
        let doc = parse(br#"<r a="1" b="2"><t>x</t><t/></r>"#, &mut budget).unwrap();
        assert_eq!(doc.items(), 5);
        assert_eq!(budget.left, MAX_XML_ITEMS - 5);
        let kids: Vec<_> = doc.root().kids().map(|kid| kid.text()).collect();
        assert_eq!(kids, ["x", ""]);
        assert_eq!(doc.root().attr("b"), Some("2"));
        budget.give_back(&doc);
        assert_eq!(budget.left, MAX_XML_ITEMS);

        let mut small = XmlBudget {
            left: 4,
            out: false,
        };
        let refused = parse(br#"<r a="1" b="2"><t>x</t><t/></r>"#, &mut small);
        assert_eq!(refused.err(), Some(DeckError::TooLarge));
        assert!(small.out);
        assert_eq!(small.left, 4);
    }

    #[test]
    fn a_layout_of_empty_elements_cuts_the_deck() {
        let filler = padded("sldLayout", 2_050_000);
        assert!(filler.len() < MAX_PART_BYTES as usize);
        let deck = read(&[fake(&part("sld", ""), &filler)]).unwrap();
        assert_eq!((deck.slides.len(), deck.truncated), (0, true));
    }

    #[test]
    fn layouts_kept_for_the_deck_share_one_budget() {
        let layout = padded("sldLayout", 800_000);
        let slide = part("sld", "");
        let deck = read(&[
            fake(&slide, &layout),
            fake(&slide, &layout),
            fake(&slide, &layout),
        ])
        .unwrap();
        assert_eq!((deck.slides.len(), deck.truncated), (2, true));
    }

    #[test]
    fn slides_give_their_elements_back() {
        let slide = padded("sld", 800_000);
        let layout = part("sldLayout", "");
        let deck = read(&[
            fake(&slide, &layout),
            fake(&slide, &layout),
            fake(&slide, &layout),
        ])
        .unwrap();
        assert_eq!((deck.slides.len(), deck.truncated), (3, false));
    }

    #[test]
    fn an_unread_background_falls_back_to_the_layout() {
        let solid =
            r#"<p:bg><p:bgPr><a:solidFill><a:srgbClr val="ABCDEF"/></a:solidFill></p:bgPr></p:bg>"#;
        let effects = r#"<p:bg><p:bgPr><a:effectLst/></p:bgPr></p:bg>"#;
        let unknown_ref = r#"<p:bg><p:bgRef idx="1001"><a:srgbClr val="000000"/></p:bgRef></p:bg>"#;
        let layout = part("sldLayout", solid);
        let deck = read(&[
            fake(&part("sld", effects), &layout),
            fake(&part("sld", unknown_ref), &layout),
        ])
        .unwrap();
        let expected = Some(Background::Colour {
            colour: "#abcdef".into(),
        });
        assert_eq!(deck.slides[0].background, expected);
        assert_eq!(deck.slides[1].background, expected);
    }

    #[test]
    fn notes_count_against_the_deck_text() {
        let note = |text: &str| {
            format!(
                r#"<p:notes xmlns:p="p" xmlns:a="a"><p:cSld><p:spTree><p:sp><p:nvSpPr><p:nvPr><p:ph type="body"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:notes>"#
            )
        };
        let (slide, layout) = (part("sld", ""), part("sldLayout", ""));
        let quarter = "n".repeat(MAX_LAYOUT_TEXT / 4);
        let with = |text: &str| Fake {
            notes: Some(note(text)),
            ..fake(&slide, &layout)
        };
        let mut slides: Vec<Fake> = (0..4).map(|_| with(&quarter)).collect();
        slides.extend([with("over"), with("later")]);
        let deck = read(&slides).unwrap();
        let notes: Vec<_> = deck.slides.iter().map(|s| s.notes.as_deref()).collect();
        let q = Some(quarter.as_str());
        assert_eq!(notes, [q, q, q, q, None]);
        assert!(deck.truncated);
    }

    fn colour(modifiers: &str, base: [u8; 3]) -> [u8; 3] {
        let xml = format!("<c>{modifiers}</c>");
        let doc = parse(xml.as_bytes(), &mut XmlBudget::default()).unwrap();
        modified(base, doc.root())
    }

    #[test]
    fn tint_and_shade_move_luminance_in_their_order() {
        assert_eq!(colour(r#"<tint val="50000"/>"#, [0, 0, 0]), [128, 128, 128]);
        assert_eq!(
            colour(r#"<shade val="50000"/>"#, [255, 255, 255]),
            [128, 128, 128]
        );
        let both = r#"<lumMod val="50000"/><tint val="50000"/>"#;
        assert_eq!(colour(both, [255, 255, 255]), [191, 191, 191]);
        let reversed = r#"<tint val="50000"/><lumMod val="50000"/>"#;
        assert_eq!(colour(reversed, [255, 255, 255]), [128, 128, 128]);
    }
}
