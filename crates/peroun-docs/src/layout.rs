//! A deck's slides as positioned shapes, for drawing; lengths in EMUs (914,400 a inch).

use std::fs::File;

use serde::Serialize;

use crate::DeckError;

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

pub fn read_layout(_file: File) -> Result<LayoutDeck, DeckError> {
    Err(DeckError::Unreadable)
}

/// A picture part the deck's layout names.
pub fn read_media(_file: File, _part: &str, _deck: &LayoutDeck) -> Result<Vec<u8>, DeckError> {
    Err(DeckError::Unreadable)
}
