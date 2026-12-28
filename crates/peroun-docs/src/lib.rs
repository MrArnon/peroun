//! Readers for notebooks and slide decks.

pub mod ansi;
pub mod layout;
mod lenient;
pub mod limits;
pub mod notebook;
mod slides;
pub mod widgets;
mod zipread;

pub use ansi::strip_ansi;
pub use notebook::{
    Cell, Image, MAX_CELLS, MAX_IMAGE_BYTES, MAX_NOTEBOOK_IMAGES, MAX_OUTPUT_TEXT, Notebook,
    NotebookError, Output, Stream, read_notebook,
};
pub use slides::{
    Block, Deck, DeckError, MAX_DECK_BYTES, MAX_PART_BYTES, MAX_SLIDES, MAX_THUMBNAIL_BYTES,
    MAX_ZIP_ENTRIES, Paragraph, Slide, read_slides, read_slides_from,
};
pub use zipread::{
    MAX_DOCX_XML_PART, MAX_DOCX_XML_TOTAL, MAX_PACKAGE_RATIO, MAX_PACKAGE_UNPACKED,
    PACKAGE_RATIO_FLOOR, check_docx_package, check_package,
};

#[cfg(test)]
use tempfile as _;
