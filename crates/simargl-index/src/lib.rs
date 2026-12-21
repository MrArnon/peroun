//! Incremental index of agent session history files.

mod parse;
mod scan;
mod session;

pub use parse::{Entry, EntryKind, ParsedLine, parse_line};
pub use scan::{FileRole, SessionFile, discover};
pub use session::{Accumulator, SessionMeta};
