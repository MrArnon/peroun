//! Incremental index of agent session history files.

mod parse;
mod session;

pub use parse::{Entry, EntryKind, ParsedLine, parse_line};
pub use session::{Accumulator, SessionMeta};
