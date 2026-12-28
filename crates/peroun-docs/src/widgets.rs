//! Notebook widgets drawn from their saved state, never run.

use crate::notebook::{Image, ImageBudget, Output};

const NOT_AVAILABLE: &str = "Not available yet";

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

/// The widget a view output names, from the notebook's saved widget state.
pub fn resolve(
    _view: &serde_json::Value,
    _state: Option<&serde_json::Value>,
    _budget: &mut ImageBudget,
) -> Output {
    Output::Widget {
        widget: None,
        reason: Some(NOT_AVAILABLE.to_string()),
    }
}
