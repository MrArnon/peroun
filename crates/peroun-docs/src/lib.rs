//! Readers for notebooks and slide decks.

mod ansi;
mod notebook;

pub use ansi::strip_ansi;
pub use notebook::{
    Cell, Image, MAX_CELLS, MAX_IMAGE_BYTES, MAX_NOTEBOOK_IMAGES, MAX_OUTPUT_TEXT, Notebook,
    NotebookError, Output, Stream, read_notebook,
};

use quick_xml as _;
use serde as _;
use zip as _;

#[cfg(test)]
use tempfile as _;
