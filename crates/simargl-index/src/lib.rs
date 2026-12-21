//! Incremental index of agent session history files.

mod parse;

pub use parse::{Entry, EntryKind, ParsedLine, parse_line};
