//! The fields Peroun reads from a server's messages, capped while they are decoded.

use std::fmt;
use std::marker::PhantomData;

use serde::de::value::MapAccessDeserializer;
use serde::de::{Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

pub const MAX_COMPLETION_ITEMS: usize = 1_000;
pub const MAX_LABEL_CHARS: usize = 200;
pub const MAX_DETAIL_CHARS: usize = 500;
pub const MAX_DOC_CHARS: usize = 8_000;
pub const MAX_HOVER_CHARS: usize = 32_000;
pub const MAX_DIAGNOSTICS: usize = 1_000;
pub const MAX_MESSAGE_CHARS: usize = 4_000;
pub const MAX_TARGETS: usize = 100;
pub const MAX_LOG_CHARS: usize = 500;
pub const MAX_COMPLETION_BYTES: usize = 524_288;
pub const COMPLETION_ITEM_OVERHEAD: usize = 64;

pub(crate) const MAX_URI_CHARS: usize = 8_192;
pub(crate) const MAX_NAME_CHARS: usize = 200;
const MAX_INSERT_CHARS: usize = 8_000;
const MAX_HOVER_PARTS: usize = 32;
const MAX_ID_BYTES: usize = 256;
/// Kept raw items, for resolve: each at most this long, all together at most the list budget.
const MAX_KEPT_ITEM_BYTES: usize = 16_384;

/// Positions are UTF-16 code units, 0-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub line: u32,
    pub character: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextChange {
    pub range: Option<Range>,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Information,
    Hint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub range: Range,
    pub severity: Severity,
    pub message: String,
    pub source: Option<String>,
    pub code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hover {
    pub markdown: String,
    pub range: Option<Range>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub uri: String,
    pub range: Range,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub label: String,
    /// The protocol's name of the kind, such as "function".
    pub kind: Option<String>,
    pub detail: Option<String>,
    pub documentation: Option<String>,
    pub insert: String,
    pub snippet: bool,
    pub range: Option<Range>,
    pub sort_text: Option<String>,
    pub filter_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completions {
    pub items: Vec<Completion>,
    pub incomplete: bool,
}

/// Whole characters up to `max_chars`, without control characters other than tab and newline.
pub fn clean_text(text: &str, max_chars: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control() || *c == '\t' || *c == '\n')
        .take(max_chars)
        .collect()
}

/// A server's string, cleaned and cut to `N` characters as it is read.
pub(crate) struct Capped<const N: usize>(pub String);

impl<'de, const N: usize> Deserialize<'de> for Capped<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V<const N: usize>;
        impl<const N: usize> Visitor<'_> for V<N> {
            type Value = Capped<N>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Capped<N>, E> {
                Ok(Capped(clean_text(v, N)))
            }
        }
        deserializer.deserialize_str(V::<N>)
    }
}

/// The first `N` elements of a server's list; the rest are skipped unbuilt.
pub(crate) struct CappedVec<T, const N: usize> {
    pub items: Vec<T>,
    pub more: bool,
}

impl<T, const N: usize> Default for CappedVec<T, N> {
    fn default() -> Self {
        CappedVec {
            items: Vec::new(),
            more: false,
        }
    }
}

struct CappedVecVisitor<T, const N: usize>(PhantomData<T>);

impl<'de, T: Deserialize<'de>, const N: usize> Visitor<'de> for CappedVecVisitor<T, N> {
    type Value = CappedVec<T, N>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a list")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut list = CappedVec::default();
        while list.items.len() < N {
            match seq.next_element::<T>()? {
                Some(item) => list.items.push(item),
                None => return Ok(list),
            }
        }
        while seq.next_element::<IgnoredAny>()?.is_some() {
            list.more = true;
        }
        Ok(list)
    }
}

impl<'de, T: Deserialize<'de>, const N: usize> Deserialize<'de> for CappedVec<T, N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_seq(CappedVecVisitor::<T, N>(PhantomData))
    }
}

/// A diagnostic's `code`: a string or a number.
struct CodeText(String);

impl<'de> Deserialize<'de> for CodeText {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = CodeText;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string or a number")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<CodeText, E> {
                Ok(CodeText(clean_text(v, MAX_NAME_CHARS)))
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<CodeText, E> {
                Ok(CodeText(v.to_string()))
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<CodeText, E> {
                Ok(CodeText(v.to_string()))
            }
        }
        deserializer.deserialize_any(V)
    }
}

#[derive(Deserialize)]
struct RawDiagnostic {
    range: Range,
    #[serde(default)]
    severity: Option<u8>,
    message: Capped<MAX_MESSAGE_CHARS>,
    #[serde(default)]
    source: Option<Capped<MAX_NAME_CHARS>>,
    #[serde(default)]
    code: Option<CodeText>,
}

impl RawDiagnostic {
    fn into_diagnostic(self) -> Diagnostic {
        Diagnostic {
            range: self.range,
            severity: match self.severity {
                Some(2) => Severity::Warning,
                Some(3) => Severity::Information,
                Some(4) => Severity::Hint,
                _ => Severity::Error,
            },
            message: self.message.0,
            source: self.source.map(|s| s.0),
            code: self.code.map(|c| c.0),
        }
    }
}

type DiagnosticList = CappedVec<RawDiagnostic, MAX_DIAGNOSTICS>;

fn diagnostic_items(list: DiagnosticList) -> Vec<Diagnostic> {
    list.items
        .into_iter()
        .map(RawDiagnostic::into_diagnostic)
        .collect()
}

#[derive(Deserialize)]
struct Published {
    uri: Capped<MAX_URI_CHARS>,
    #[serde(default)]
    version: Option<i32>,
    diagnostics: DiagnosticList,
}

/// The URI, version and items of a `publishDiagnostics` notification's params.
pub fn diagnostics_from(raw: &[u8]) -> Option<(String, Option<i32>, Vec<Diagnostic>)> {
    let published: Published = serde_json::from_slice(raw).ok()?;
    Some((
        published.uri.0,
        published.version,
        diagnostic_items(published.diagnostics),
    ))
}

#[derive(Deserialize)]
struct Report {
    kind: Capped<MAX_NAME_CHARS>,
    #[serde(default)]
    items: Option<DiagnosticList>,
}

/// The items of a `full` pulled report; `None` for an `unchanged` one or one that does not decode.
pub(crate) fn pulled_from(raw: &[u8]) -> Option<Vec<Diagnostic>> {
    let report: Report = serde_json::from_slice(raw).ok()?;
    match (report.kind.0.as_str(), report.items) {
        ("full", Some(items)) => Some(diagnostic_items(items)),
        _ => None,
    }
}

/// `MarkupContent` or a `MarkedString` object.
#[derive(Deserialize)]
struct MarkedMap<const N: usize> {
    #[serde(default)]
    kind: Option<Capped<MAX_NAME_CHARS>>,
    #[serde(default)]
    language: Option<Capped<MAX_NAME_CHARS>>,
    value: Capped<N>,
}

/// One piece of markup as Markdown.
struct Marked<const N: usize>(String);

fn fenced(language: &str, value: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for c in value.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}{language}\n{value}\n{fence}")
}

impl<const N: usize> From<MarkedMap<N>> for Marked<N> {
    fn from(map: MarkedMap<N>) -> Self {
        let value = map.value.0;
        Marked(match (map.language, map.kind) {
            (Some(language), _) => fenced(&language.0, &value),
            (None, Some(kind)) if kind.0 == "plaintext" => fenced("", &value),
            _ => value,
        })
    }
}

struct MarkedVisitor<const N: usize>;

impl<'de, const N: usize> Visitor<'de> for MarkedVisitor<N> {
    type Value = Marked<N>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("markup")
    }
    fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Marked<N>, E> {
        Ok(Marked(clean_text(v, N)))
    }
    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Marked<N>, A::Error> {
        MarkedMap::<N>::deserialize(MapAccessDeserializer::new(map)).map(Marked::from)
    }
}

impl<'de, const N: usize> Deserialize<'de> for Marked<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(MarkedVisitor::<N>)
    }
}

/// A hover's `contents`: one piece of markup or a list of them.
struct Contents(Vec<String>);

impl<'de> Deserialize<'de> for Contents {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Contents;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("hover contents")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Contents, E> {
                MarkedVisitor::<MAX_HOVER_CHARS>
                    .visit_str(v)
                    .map(|m| Contents(vec![m.0]))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Contents, A::Error> {
                MarkedVisitor::<MAX_HOVER_CHARS>
                    .visit_map(map)
                    .map(|m| Contents(vec![m.0]))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Contents, A::Error> {
                CappedVecVisitor::<Marked<MAX_HOVER_CHARS>, MAX_HOVER_PARTS>(PhantomData)
                    .visit_seq(seq)
                    .map(|list| Contents(list.items.into_iter().map(|m| m.0).collect()))
            }
        }
        deserializer.deserialize_any(V)
    }
}

#[derive(Deserialize)]
struct RawHover {
    contents: Contents,
    #[serde(default)]
    range: Option<Range>,
}

/// A hover answer as one Markdown string; `None` for none or an empty one.
pub fn hover_from(raw: &[u8]) -> Option<Hover> {
    let hover: RawHover = serde_json::from_slice(raw).ok()?;
    let parts: Vec<String> = hover
        .contents
        .0
        .into_iter()
        .filter(|part| !part.trim().is_empty())
        .collect();
    let markdown = clean_text(&parts.join("\n\n"), MAX_HOVER_CHARS);
    (!markdown.is_empty()).then_some(Hover {
        markdown,
        range: hover.range,
    })
}

/// A `Location` or a `LocationLink`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnyLocation {
    #[serde(default)]
    uri: Option<Capped<MAX_URI_CHARS>>,
    #[serde(default)]
    range: Option<Range>,
    #[serde(default)]
    target_uri: Option<Capped<MAX_URI_CHARS>>,
    #[serde(default)]
    target_range: Option<Range>,
}

impl AnyLocation {
    fn location(self) -> Option<Location> {
        match (self.target_uri, self.target_range, self.uri, self.range) {
            (Some(uri), Some(range), _, _) | (_, _, Some(uri), Some(range)) => {
                Some(Location { uri: uri.0, range })
            }
            _ => None,
        }
    }
}

struct Targets(Vec<Location>);

impl<'de> Deserialize<'de> for Targets {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Targets;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("locations")
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Targets, E> {
                Ok(Targets(Vec::new()))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Targets, A::Error> {
                let one = AnyLocation::deserialize(MapAccessDeserializer::new(map))?;
                Ok(Targets(one.location().into_iter().collect()))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Targets, A::Error> {
                let list =
                    CappedVecVisitor::<AnyLocation, MAX_TARGETS>(PhantomData).visit_seq(seq)?;
                Ok(Targets(
                    list.items
                        .into_iter()
                        .filter_map(AnyLocation::location)
                        .collect(),
                ))
            }
        }
        deserializer.deserialize_any(V)
    }
}

/// A definition answer: a `Location`, a list of them, or `LocationLink`s (their target range).
pub fn locations_from(raw: &[u8]) -> Vec<Location> {
    serde_json::from_slice::<Targets>(raw).map_or_else(|_| Vec::new(), |t| t.0)
}

const KINDS: [&str; 25] = [
    "text",
    "method",
    "function",
    "constructor",
    "field",
    "variable",
    "class",
    "interface",
    "module",
    "property",
    "unit",
    "value",
    "enum",
    "keyword",
    "snippet",
    "color",
    "file",
    "reference",
    "folder",
    "enumMember",
    "constant",
    "struct",
    "event",
    "operator",
    "typeParameter",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawEdit {
    #[serde(default)]
    range: Option<Range>,
    #[serde(default)]
    insert: Option<Range>,
    new_text: Capped<MAX_INSERT_CHARS>,
}

/// An item; `D` is `IgnoredAny` in a list, where documentation is skipped unbuilt.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawItem<D> {
    label: Capped<MAX_LABEL_CHARS>,
    #[serde(default)]
    kind: Option<usize>,
    #[serde(default)]
    detail: Option<Capped<MAX_DETAIL_CHARS>>,
    #[serde(default = "none")]
    documentation: Option<D>,
    #[serde(default)]
    insert_text: Option<Capped<MAX_INSERT_CHARS>>,
    #[serde(default)]
    insert_text_format: Option<u8>,
    #[serde(default)]
    text_edit: Option<RawEdit>,
    #[serde(default)]
    sort_text: Option<Capped<MAX_NAME_CHARS>>,
    #[serde(default)]
    filter_text: Option<Capped<MAX_NAME_CHARS>>,
}

fn none<D>() -> Option<D> {
    None
}

impl<D> RawItem<D> {
    fn completion(self, documentation: Option<String>) -> Completion {
        let edit = self.text_edit.and_then(|edit| {
            let range = edit.range.or(edit.insert)?;
            (range.start.line == range.end.line).then_some((edit.new_text.0, range))
        });
        let (insert, range) = match edit {
            Some((text, range)) => (text, Some(range)),
            None => (
                self.insert_text
                    .map_or_else(|| self.label.0.clone(), |t| t.0),
                None,
            ),
        };
        Completion {
            kind: self
                .kind
                .and_then(|k| KINDS.get(k.checked_sub(1)?))
                .map(|k| (*k).to_string()),
            label: self.label.0,
            detail: self.detail.map(|d| d.0),
            documentation,
            insert,
            snippet: self.insert_text_format == Some(2),
            range,
            sort_text: self.sort_text.map(|s| s.0),
            filter_text: self.filter_text.map(|s| s.0),
        }
    }
}

/// Keeps an item's edit range only on the request's line, starting at or before its
/// character; otherwise the item inserts at the cursor.
pub(crate) fn tie_to(item: &mut Completion, at: Position) {
    if item.range.is_some_and(|r| {
        r.start.line != at.line || r.end.line != at.line || r.start.character > at.character
    }) {
        item.range = None;
    }
}

fn weight(item: &Completion) -> usize {
    let text = |s: &Option<String>| s.as_ref().map_or(0, String::len);
    item.label.len()
        + text(&item.detail)
        + item.insert.len()
        + text(&item.sort_text)
        + text(&item.filter_text)
        + COMPLETION_ITEM_OVERHEAD
}

type RawItems = CappedVec<Box<RawValue>, MAX_COMPLETION_ITEMS>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListMap {
    #[serde(default)]
    is_incomplete: bool,
    #[serde(default)]
    items: RawItems,
}

/// A completion answer's items as they came, at most 1,000, and whether the list is incomplete.
struct RawList(RawItems, bool);

impl<'de> Deserialize<'de> for RawList {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = RawList;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("completion items")
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<RawList, E> {
                Ok(RawList(CappedVec::default(), false))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<RawList, A::Error> {
                let items = CappedVecVisitor(PhantomData).visit_seq(seq)?;
                Ok(RawList(items, false))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<RawList, A::Error> {
                let list = ListMap::deserialize(MapAccessDeserializer::new(map))?;
                Ok(RawList(list.items, list.is_incomplete))
            }
        }
        deserializer.deserialize_any(V)
    }
}

/// The capped list and each item's raw JSON for `completionItem/resolve`, kept only while it
/// fits the per-item and total caps.
pub(crate) fn completion_list(raw: &[u8]) -> Option<(Completions, Vec<Option<Box<RawValue>>>)> {
    let RawList(list, incomplete) = serde_json::from_slice(raw).ok()?;
    let mut completions = Completions {
        items: Vec::with_capacity(list.items.len()),
        incomplete: incomplete || list.more,
    };
    let mut kept = Vec::with_capacity(list.items.len());
    let (mut total, mut kept_bytes) = (0, 0);
    for raw_item in list.items {
        let item: RawItem<IgnoredAny> = serde_json::from_str(raw_item.get()).ok()?;
        let item = item.completion(None);
        total += weight(&item);
        if total > MAX_COMPLETION_BYTES {
            completions.incomplete = true;
            break;
        }
        completions.items.push(item);
        let size = raw_item.get().len();
        if size <= MAX_KEPT_ITEM_BYTES && kept_bytes + size <= MAX_COMPLETION_BYTES {
            kept_bytes += size;
            kept.push(Some(raw_item));
        } else {
            kept.push(None);
        }
    }
    Some((completions, kept))
}

/// `CompletionItem[]` or `CompletionList`, capped; items carry no documentation.
pub fn completions_from(raw: &[u8]) -> Completions {
    completion_list(raw).map_or_else(
        || Completions {
            items: Vec::new(),
            incomplete: false,
        },
        |(list, _)| list,
    )
}

/// One resolved item, with its documentation.
pub(crate) fn resolved_from(raw: &[u8]) -> Option<Completion> {
    let item: RawItem<Marked<MAX_DOC_CHARS>> = serde_json::from_slice(raw).ok()?;
    let documentation = item.documentation.as_ref().map(|d| d.0.clone());
    Some(item.completion(documentation))
}

/// A message id as its JSON text: an integer, or a string of at most 256 bytes. Any other id
/// fails the message before anything is built from it.
struct MessageId(Box<RawValue>);

impl<'de> Deserialize<'de> for MessageId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = MessageId;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an integer or a short string")
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<MessageId, E> {
                RawValue::from_string(v.to_string())
                    .map(MessageId)
                    .map_err(E::custom)
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<MessageId, E> {
                RawValue::from_string(v.to_string())
                    .map(MessageId)
                    .map_err(E::custom)
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<MessageId, E> {
                if v.len() > MAX_ID_BYTES {
                    return Err(E::invalid_length(v.len(), &self));
                }
                let text = serde_json::to_string(v).map_err(E::custom)?;
                RawValue::from_string(text)
                    .map(MessageId)
                    .map_err(E::custom)
            }
        }
        deserializer.deserialize_any(V)
    }
}

#[derive(Deserialize)]
struct RawIncoming {
    #[serde(default)]
    id: Option<MessageId>,
    #[serde(default)]
    method: Option<Capped<MAX_NAME_CHARS>>,
    #[serde(default, deserialize_with = "raw_or_null")]
    result: Option<Box<RawValue>>,
    #[serde(default)]
    error: Option<IgnoredAny>,
    #[serde(default)]
    params: Option<Box<RawValue>>,
}

fn raw_or_null<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Box<RawValue>>, D::Error> {
    Box::<RawValue>::deserialize(d).map(Some)
}

/// One message from a server; `result` and `params` stay raw until their waiter decodes them.
pub(crate) enum Incoming {
    /// `result` is `None` for an error answer.
    Response {
        id: Option<u64>,
        result: Option<Box<RawValue>>,
    },
    Request {
        id: Box<RawValue>,
        method: String,
        params: Option<Box<RawValue>>,
    },
    Notification {
        method: String,
        params: Option<Box<RawValue>>,
    },
}

pub(crate) fn incoming_from(body: &[u8]) -> Option<Incoming> {
    let raw: RawIncoming = serde_json::from_slice(body).ok()?;
    Some(match (raw.method, raw.id) {
        (Some(method), Some(id)) => Incoming::Request {
            id: id.0,
            method: method.0,
            params: raw.params,
        },
        (Some(method), None) => Incoming::Notification {
            method: method.0,
            params: raw.params,
        },
        (None, id) => Incoming::Response {
            id: id.and_then(|id| id.0.get().parse().ok()),
            result: match raw.error {
                Some(_) => None,
                None => Some(raw.result.unwrap_or_else(null)),
            },
        },
    })
}

pub(crate) fn null() -> Box<RawValue> {
    RawValue::from_string("null".to_string()).expect("null is JSON")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request_id(body: &str) -> Option<String> {
        match incoming_from(body.as_bytes())? {
            Incoming::Request { id, .. } => Some(id.get().to_string()),
            _ => None,
        }
    }

    #[test]
    fn only_integer_and_short_string_ids_pass() {
        let id = |id: &str| request_id(&format!(r#"{{"jsonrpc":"2.0","method":"x/y","id":{id}}}"#));
        assert_eq!(id("7").as_deref(), Some("7"));
        assert_eq!(id("-3").as_deref(), Some("-3"));
        assert_eq!(id(r#""fake-1""#).as_deref(), Some(r#""fake-1""#));
        assert_eq!(id(r#""a\"b""#).as_deref(), Some(r#""a\"b""#));
        let long = format!(r#""{}""#, "x".repeat(MAX_ID_BYTES + 1));
        for bad in ["[0,0]", r#"{"a":1}"#, "1.5", "true", long.as_str()] {
            assert!(
                incoming_from(format!(r#"{{"method":"x/y","id":{bad}}}"#).as_bytes()).is_none(),
                "{bad}"
            );
        }
        let answer = incoming_from(br#"{"id":12,"result":null}"#);
        assert!(matches!(
            answer,
            Some(Incoming::Response { id: Some(12), .. })
        ));
    }

    fn span(start: (u32, u32), end: (u32, u32)) -> Range {
        let at = |(line, character)| Position { line, character };
        Range {
            start: at(start),
            end: at(end),
        }
    }

    #[test]
    fn an_edit_range_is_kept_only_on_the_request_line_up_to_the_cursor() {
        let at = Position {
            line: 3,
            character: 8,
        };
        let cases = [
            (span((3, 4), (3, 8)), true),
            (span((3, 8), (3, 12)), true),
            (span((3, 0), (3, 2)), true),
            (span((0, 0), (0, 4)), false),
            (span((3, 9), (3, 12)), false),
            (span((2, 4), (3, 8)), false),
            (span((4, 0), (4, 1)), false),
        ];
        for (range, kept) in cases {
            let raw = format!(
                r#"[{{"label":"fake","textEdit":{{"range":{},"newText":"fakeEdit"}}}}]"#,
                serde_json::to_string(&range).unwrap()
            );
            let (mut list, _) = completion_list(raw.as_bytes()).unwrap();
            let item = &mut list.items[0];
            tie_to(item, at);
            assert_eq!(item.range.is_some(), kept, "{range:?}");
            let one_line = range.start.line == range.end.line;
            assert_eq!(item.insert, if one_line { "fakeEdit" } else { "fake" });
        }
    }

    #[test]
    fn kept_raw_items_fit_their_caps() {
        let data = "d".repeat(100_000);
        let mut raw = String::from("[");
        raw.push_str(&format!(r#"{{"label":"big","data":"{data}"}}"#));
        let item = format!(r#"{{"label":"fake","data":"{}"}}"#, "d".repeat(10_000));
        for _ in 0..100 {
            raw.push(',');
            raw.push_str(&item);
        }
        raw.push(']');
        let (list, kept) = completion_list(raw.as_bytes()).unwrap();
        assert_eq!(list.items.len(), 101);
        assert_eq!(kept.len(), 101);
        assert!(kept[0].is_none());
        let sizes: Vec<usize> = kept.iter().flatten().map(|r| r.get().len()).collect();
        assert!(sizes.len() >= 40, "{}", sizes.len());
        assert!(sizes.iter().sum::<usize>() <= MAX_COMPLETION_BYTES);
        assert!(kept.last().unwrap().is_none());
    }

    #[cfg(unix)]
    fn peak() -> u64 {
        use nix::sys::resource::{UsageWho, getrusage};
        let rss = getrusage(UsageWho::RUSAGE_SELF).unwrap().max_rss() as u64;
        if cfg!(target_os = "macos") {
            rss
        } else {
            rss * 1024
        }
    }

    /// The peak counts for one test only when each test runs in its own process.
    #[cfg(unix)]
    #[test]
    fn a_huge_array_id_is_refused_within_a_bounded_peak() {
        let mut body = String::with_capacity(16 << 20);
        body.push_str(r#"{"jsonrpc":"2.0","method":"x/y","id":[0"#);
        while body.len() < 16 << 20 {
            body.push_str(",0");
        }
        body.push_str("]}");
        let before = peak();
        assert!(incoming_from(body.as_bytes()).is_none());
        let rise = peak().saturating_sub(before);
        if std::env::var_os("NEXTEST").is_some() {
            assert!(rise < 8 << 20, "peak rose {rise} bytes");
        }
    }
}
