//! Notebook widgets drawn from their saved state, never run.

use std::fmt;
use std::rc::Rc;

use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

use crate::lenient::{skip_map, skip_seq};
use crate::limits::{MAX_WIDGET_DEPTH, MAX_WIDGET_STATE, MAX_WIDGET_TEXT, MAX_WIDGETS};
use crate::notebook::{Image, ImageBudget, MAX_OUTPUT_TEXT, Output};

pub(crate) const VIEW: &str = "application/vnd.jupyter.widget-view+json";
pub(crate) const STATE: &str = "application/vnd.jupyter.widget-state+json";
const REFERENCE: &str = "IPY_MODEL_";
const NO_STATE: &str = "no saved state";
const UNKNOWN_MODEL: &str = "unknown model";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetValue {
    Text(String),
    Number(serde_json::Number),
    Bool(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetNode {
    pub model: String,
    pub label: Option<String>,
    pub value: Option<WidgetValue>,
    pub min: Option<serde_json::Number>,
    pub max: Option<serde_json::Number>,
    pub options: Vec<String>,
    pub selected: Vec<u32>,
    pub orientation: Option<Orientation>,
    pub titles: Vec<String>,
    pub image: Option<Image>,
    pub html: Option<String>,
    pub outputs: Vec<Output>,
    pub children: Vec<WidgetNode>,
    /// `false`: shown as "Widget not shown: <model>".
    pub shown: bool,
}

/// The widget a view output names, from the notebook's saved widget state: its
/// `metadata.widgets` object or the widget-state object in it.
pub fn resolve(view: &Value, state: Option<&Value>, budget: &mut ImageBudget) -> Output {
    let Some(id) = view.get("model_id").and_then(Value::as_str) else {
        return reason(NO_STATE);
    };
    let saved = state.map_or(Saved::Missing, |state| {
        let schema = state.get(STATE).unwrap_or(state);
        let version = schema.get("version_major").and_then(Value::as_u64);
        let inner = schema.get("state");
        let large = inner.is_some_and(|inner| json_len(inner) > MAX_WIDGET_STATE);
        Saved::of(version, (!large).then(|| inner.cloned()))
    });
    crate::notebook::resolve_view(id, saved, budget)
}

fn reason(text: &str) -> Output {
    Output::Widget {
        widget: None,
        reason: Some(text.to_string()),
    }
}

/// The notebook's saved widget state, read once.
#[derive(Debug, Clone, Default)]
pub(crate) enum Saved {
    #[default]
    Missing,
    Unknown,
    TooLarge,
    State(Rc<Map<String, Value>>),
}

impl Saved {
    /// From the schema's major version and its `state`: `None` when that is too large.
    pub(crate) fn of(version: Option<u64>, state: Option<Option<Value>>) -> Saved {
        match (version, state) {
            (Some(2), Some(Some(Value::Object(map)))) => Saved::State(Rc::new(map)),
            (Some(2), Some(_)) => Saved::State(Rc::default()),
            (Some(2), None) => Saved::TooLarge,
            _ => Saved::Unknown,
        }
    }

    pub(crate) fn is_missing(&self) -> bool {
        matches!(self, Saved::Missing)
    }
}

/// What a notebook's widgets may still spend, and the models of the branch being drawn.
#[derive(Debug)]
pub(crate) struct Widgets {
    pub(crate) saved: Saved,
    left: usize,
    /// Bytes of text and outputs copied from the state into nodes, which a state's models
    /// repeated under many views could otherwise multiply.
    copied: usize,
    branch: Vec<String>,
}

impl Widgets {
    pub(crate) fn new(saved: Saved) -> Widgets {
        Widgets {
            saved,
            left: MAX_WIDGETS,
            copied: MAX_WIDGET_STATE,
            branch: Vec::new(),
        }
    }
}

/// The notebook reader's side of drawing widgets.
pub(crate) trait Host {
    fn widgets(&mut self) -> &mut Widgets;
    fn image(&mut self, media_type: &'static str, data: &str) -> Option<Image>;
    /// The values read as notebook outputs.
    fn outputs(&mut self, outputs: &[Value]) -> Vec<Output>;
    /// Marks the notebook as cut.
    fn cut(&mut self);
}

const DRAWN: [&str; 37] = [
    "IntSlider",
    "FloatSlider",
    "FloatLogSlider",
    "IntRangeSlider",
    "FloatRangeSlider",
    "IntProgress",
    "FloatProgress",
    "IntText",
    "FloatText",
    "BoundedIntText",
    "BoundedFloatText",
    "Text",
    "Textarea",
    "Password",
    "Checkbox",
    "ToggleButton",
    "Valid",
    "Dropdown",
    "RadioButtons",
    "Select",
    "SelectMultiple",
    "ToggleButtons",
    "SelectionSlider",
    "SelectionRangeSlider",
    "Label",
    "HTML",
    "HTMLMath",
    "Button",
    "Image",
    "Box",
    "HBox",
    "VBox",
    "GridBox",
    "Tab",
    "Accordion",
    "Stack",
    "Output",
];

/// The output a view of the model `id` becomes.
pub(crate) fn view(host: &mut impl Host, id: &str) -> Output {
    let map = match &host.widgets().saved {
        Saved::Missing => return reason(NO_STATE),
        Saved::Unknown => return reason("unknown saved state"),
        Saved::TooLarge => return reason("saved state too large"),
        Saved::State(map) => Rc::clone(map),
    };
    if !map.contains_key(id) {
        return reason(NO_STATE);
    }
    match node(host, &map, id) {
        Some(node) => Output::Widget {
            widget: Some(Box::new(node)),
            reason: None,
        },
        None if host.widgets().left == 0 => reason("too many widgets"),
        None => reason("nested too deeply"),
    }
}

impl WidgetNode {
    fn hidden(model: String) -> WidgetNode {
        WidgetNode {
            model,
            label: None,
            value: None,
            min: None,
            max: None,
            options: Vec::new(),
            selected: Vec::new(),
            orientation: None,
            titles: Vec::new(),
            image: None,
            html: None,
            outputs: Vec::new(),
            children: Vec::new(),
            shown: false,
        }
    }
}

/// The model `id` as a node, or `None` past the count or depth bound.
fn node(host: &mut impl Host, map: &Map<String, Value>, id: &str) -> Option<WidgetNode> {
    let widgets = host.widgets();
    if widgets.left == 0 || widgets.branch.len() >= MAX_WIDGET_DEPTH {
        host.cut();
        return None;
    }
    widgets.left -= 1;
    if widgets.branch.iter().any(|seen| seen == id) {
        return Some(WidgetNode::hidden("loop".to_string()));
    }
    let Some(entry) = map.get(id) else {
        return Some(WidgetNode::hidden(NO_STATE.to_string()));
    };
    let empty = Map::new();
    let state = entry
        .get("state")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let name = entry
        .get("model_name")
        .or_else(|| state.get("_model_name"))
        .and_then(Value::as_str)
        .map(|name| name.strip_suffix("Model").unwrap_or(name))
        .filter(|name| !name.is_empty())
        .unwrap_or(UNKNOWN_MODEL);
    let mut node = WidgetNode::hidden(text(host, name).unwrap_or_default());
    let Some(model) = DRAWN.iter().find(|drawn| **drawn == name) else {
        return Some(node);
    };
    node.shown = true;
    fill(host, &mut node, model, entry, state);
    host.widgets().branch.push(id.to_string());
    if let Some(outputs) = state.get("outputs").filter(|_| *model == "Output") {
        node.outputs = outputs_of(host, outputs);
    }
    let children = state.get("children").and_then(Value::as_array);
    let child = state.get("child").into_iter();
    for reference in children.into_iter().flatten().chain(child) {
        let Some(child) = reference.as_str().and_then(|r| r.strip_prefix(REFERENCE)) else {
            continue;
        };
        node.children.extend(self::node(host, map, child));
    }
    host.widgets().branch.pop();
    Some(node)
}

/// The fields a drawn model shows from its saved state.
fn fill(
    host: &mut impl Host,
    node: &mut WidgetNode,
    model: &str,
    entry: &Value,
    state: &Map<String, Value>,
) {
    let field = |key: &str| state.get(key).filter(|value| !value.is_null());
    node.label = field("description")
        .and_then(Value::as_str)
        .filter(|label| !label.is_empty())
        .and_then(|label| text(host, label));
    match model {
        "Password" => {}
        "HTML" | "HTMLMath" => {
            let html = field("value").and_then(Value::as_str).unwrap_or_default();
            let mut end = html.len().min(MAX_OUTPUT_TEXT);
            while !html.is_char_boundary(end) {
                end -= 1;
            }
            if end < html.len() {
                host.cut();
            }
            node.html = spend(host, &html[..end]).then(|| html[..end].to_string());
        }
        "Image" => node.image = image(host, entry, state),
        _ => {
            let joiner = if model.ends_with("RangeSlider") {
                " – "
            } else {
                ", "
            };
            node.value = field("value").and_then(|value| widget_value(host, value, joiner));
        }
    }
    node.min = field("min").and_then(Value::as_number).cloned();
    node.max = field("max").and_then(Value::as_number).cloned();
    if let Some(Value::Array(labels)) = field("_options_labels") {
        node.options = texts(host, labels);
    }
    let index = field("index").or_else(|| field("selected_index"));
    node.selected = match index {
        Some(Value::Array(items)) => items.iter().filter_map(index_of).collect(),
        Some(item) => index_of(item).into_iter().collect(),
        None => Vec::new(),
    };
    node.selected.truncate(MAX_WIDGETS.max(node.options.len()));
    node.orientation = match field("orientation").and_then(Value::as_str) {
        Some("horizontal") => Some(Orientation::Horizontal),
        Some("vertical") => Some(Orientation::Vertical),
        _ => None,
    };
    node.titles = match field("titles").or_else(|| field("_titles")) {
        Some(Value::Array(titles)) => texts(host, titles),
        Some(Value::Object(titles)) => {
            let mut numbered: Vec<(usize, &Value)> = titles
                .iter()
                .filter_map(|(key, title)| Some((key.parse().ok()?, title)))
                .filter(|(at, _)| *at < MAX_WIDGETS)
                .collect();
            numbered.sort_by_key(|(at, _)| *at);
            let mut ordered = vec![Value::Null; numbered.last().map_or(0, |(at, _)| at + 1)];
            for (at, title) in numbered {
                ordered[at] = title.clone();
            }
            texts(host, &ordered)
        }
        _ => Vec::new(),
    };
}

fn index_of(item: &Value) -> Option<u32> {
    u32::try_from(item.as_u64()?).ok()
}

/// The image of an `Image` model, from the state buffer at path `["value"]`.
fn image(host: &mut impl Host, entry: &Value, state: &Map<String, Value>) -> Option<Image> {
    let media_type = match state.get("format").and_then(Value::as_str)? {
        "png" => "image/png",
        "jpeg" | "jpg" => "image/jpeg",
        "gif" => "image/gif",
        _ => return None,
    };
    let buffer = entry
        .get("buffers")
        .and_then(Value::as_array)?
        .iter()
        .find(|buffer| buffer.get("path") == Some(&Value::from(vec!["value"])))?;
    if buffer
        .get("encoding")
        .and_then(Value::as_str)
        .is_some_and(|e| e != "base64")
    {
        return None;
    }
    host.image(media_type, buffer.get("data").and_then(Value::as_str)?)
}

/// Spends `text`'s bytes from what widgets may copy; marks the notebook cut when they run out.
fn spend(host: &mut impl Host, text: &str) -> bool {
    spend_bytes(host, text.len())
}

fn spend_bytes(host: &mut impl Host, bytes: usize) -> bool {
    let widgets = host.widgets();
    if bytes > widgets.copied {
        widgets.copied = 0;
        host.cut();
        return false;
    }
    widgets.copied -= bytes;
    true
}

/// The text cut to `MAX_WIDGET_TEXT` characters.
fn text(host: &mut impl Host, text: &str) -> Option<String> {
    let end = text
        .char_indices()
        .nth(MAX_WIDGET_TEXT)
        .map_or(text.len(), |(at, _)| at);
    spend(host, &text[..end]).then(|| text[..end].to_string())
}

fn texts(host: &mut impl Host, items: &[Value]) -> Vec<String> {
    let mut out = Vec::new();
    for item in items {
        let item = match item {
            Value::String(item) => text(host, item),
            Value::Null => Some(String::new()),
            other => scalar(other).and_then(|item| text(host, &item)),
        };
        let Some(item) = item else { break };
        out.push(item);
    }
    out
}

fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(on) => Some(on.to_string()),
        _ => None,
    }
}

fn widget_value(host: &mut impl Host, value: &Value, joiner: &str) -> Option<WidgetValue> {
    match value {
        Value::String(value) => text(host, value).map(WidgetValue::Text),
        Value::Number(number) => Some(WidgetValue::Number(number.clone())),
        Value::Bool(on) => Some(WidgetValue::Bool(*on)),
        Value::Array(items) => {
            let mut joined = String::new();
            for item in items.iter().filter_map(scalar) {
                if !joined.is_empty() {
                    joined.push_str(joiner);
                }
                joined.push_str(&item);
                if joined.chars().nth(MAX_WIDGET_TEXT).is_some() {
                    break;
                }
            }
            text(host, &joined).map(WidgetValue::Text)
        }
        _ => None,
    }
}

/// An `Output` model's saved outputs, read as notebook outputs.
fn outputs_of(host: &mut impl Host, outputs: &Value) -> Vec<Output> {
    let Some(outputs) = outputs.as_array() else {
        return Vec::new();
    };
    let mut count = 0;
    for output in outputs {
        if !spend_bytes(host, json_len(output)) {
            break;
        }
        count += 1;
    }
    host.outputs(&outputs[..count])
}

/// The length of the value written as compact JSON.
pub(crate) fn json_len(value: &Value) -> usize {
    match value {
        Value::Null => 4,
        Value::Bool(on) => {
            if *on {
                4
            } else {
                5
            }
        }
        Value::Number(number) => number.to_string().len(),
        Value::String(text) => string_len(text),
        Value::Array(items) => {
            2 + items.len().saturating_sub(1) + items.iter().map(json_len).sum::<usize>()
        }
        Value::Object(map) => {
            2 + map.len().saturating_sub(1)
                + map
                    .iter()
                    .map(|(key, value)| string_len(key) + 1 + json_len(value))
                    .sum::<usize>()
        }
    }
}

fn string_len(text: &str) -> usize {
    2 + text
        .bytes()
        .map(|byte| match byte {
            b'"' | b'\\' | 0x08 | b'\t' | b'\n' | 0x0c | b'\r' => 2,
            0..0x20 => 6,
            _ => 1,
        })
        .sum::<usize>()
}

/// Values the saved state may hold, so its parsed tree stays near its byte bound in memory.
const MAX_STATE_VALUES: usize = 250_000;

/// What the saved state may still spend: compact JSON bytes and parsed values.
pub(crate) struct StateLeft {
    bytes: usize,
    values: usize,
}

impl StateLeft {
    pub(crate) fn full() -> Self {
        Self {
            bytes: MAX_WIDGET_STATE,
            values: MAX_STATE_VALUES,
        }
    }
}

/// A JSON value kept while its compact length and value count fit in `left`; `None`, with the
/// rest skipped unstored, once they do not.
pub(crate) struct Capped<'a>(pub(crate) &'a mut StateLeft);

impl Capped<'_> {
    fn spend(&mut self, bytes: usize, values: usize) -> bool {
        let left = &mut *self.0;
        let fits = bytes <= left.bytes && values <= left.values;
        if fits {
            left.bytes -= bytes;
            left.values -= values;
        } else {
            (left.bytes, left.values) = (0, 0);
        }
        fits
    }

    fn keep(mut self, value: Value) -> Option<Value> {
        self.spend(json_len(&value), 1).then_some(value)
    }
}

impl<'de> DeserializeSeed<'de> for Capped<'_> {
    type Value = Option<Value>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Option<Value>, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Capped<'_> {
    type Value = Option<Value>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }

    fn visit_bool<E>(self, on: bool) -> Result<Option<Value>, E> {
        Ok(self.keep(Value::Bool(on)))
    }

    fn visit_i64<E>(self, number: i64) -> Result<Option<Value>, E> {
        Ok(self.keep(Value::from(number)))
    }

    fn visit_u64<E>(self, number: u64) -> Result<Option<Value>, E> {
        Ok(self.keep(Value::from(number)))
    }

    fn visit_f64<E>(self, number: f64) -> Result<Option<Value>, E> {
        Ok(self.keep(Value::from(number)))
    }

    fn visit_str<E>(mut self, text: &str) -> Result<Option<Value>, E> {
        Ok(self
            .spend(string_len(text), 1)
            .then(|| Value::String(text.to_string())))
    }

    fn visit_unit<E>(self) -> Result<Option<Value>, E> {
        Ok(self.keep(Value::Null))
    }

    fn visit_seq<A: SeqAccess<'de>>(mut self, mut seq: A) -> Result<Option<Value>, A::Error> {
        let mut items = Vec::new();
        if !self.spend(2, 1) {
            skip_seq(seq)?;
            return Ok(None);
        }
        while let Some(item) = seq.next_element_seed(Capped(&mut *self.0))? {
            let Some(item) = item.filter(|_| items.is_empty() || self.spend(1, 0)) else {
                skip_seq(seq)?;
                return Ok(None);
            };
            items.push(item);
        }
        Ok(Some(Value::Array(items)))
    }

    fn visit_map<A: MapAccess<'de>>(mut self, mut map: A) -> Result<Option<Value>, A::Error> {
        let mut entries = Map::new();
        if !self.spend(2, 1) {
            skip_map(map)?;
            return Ok(None);
        }
        while let Some(key) = map.next_key::<String>()? {
            let separators = if entries.is_empty() { 1 } else { 2 };
            if !self.spend(string_len(&key) + separators, 0) {
                map.next_value::<serde::de::IgnoredAny>()?;
                skip_map(map)?;
                return Ok(None);
            }
            let Some(value) = map.next_value_seed(Capped(&mut *self.0))? else {
                skip_map(map)?;
                return Ok(None);
            };
            entries.insert(key, value);
        }
        Ok(Some(Value::Object(entries)))
    }
}
