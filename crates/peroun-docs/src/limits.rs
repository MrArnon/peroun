//! Bounds of the slide layout model, notebook widgets and coloured output.

pub const MAX_SHAPES_SLIDE: usize = 2_000;
pub const MAX_SHAPES_DECK: usize = 50_000;
pub const MAX_GROUP_DEPTH: usize = 8;
pub const MAX_RUNS: usize = 200_000;
pub const MAX_LAYOUT_TEXT: usize = 16 * 1024 * 1024;
pub const MAX_MEDIA_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_WIDGETS: usize = 500;
pub const MAX_WIDGET_DEPTH: usize = 8;
pub const MAX_WIDGET_STATE: usize = 16 * 1024 * 1024;
pub const MAX_WIDGET_TEXT: usize = 1_000;
pub const MAX_SPANS: usize = 20_000;

/// The 16 standard colours as `xterm` defines them, one table for both themes, used only to map
/// 256-colour and true-colour codes to an index 0-15.
pub const ANSI_RGB: [[u8; 3]; 16] = [
    [0, 0, 0],
    [205, 0, 0],
    [0, 205, 0],
    [205, 205, 0],
    [0, 0, 238],
    [205, 0, 205],
    [0, 205, 205],
    [229, 229, 229],
    [127, 127, 127],
    [255, 0, 0],
    [0, 255, 0],
    [255, 255, 0],
    [92, 92, 255],
    [255, 0, 255],
    [0, 255, 255],
    [255, 255, 255],
];
