//! Incremental index of agent session history files.

mod indexer;
mod parse;
mod read;
mod scan;
mod session;
mod store;
mod transcript;
mod watch;

pub use indexer::{Indexer, PARSER_VERSION, SyncReport};
pub use parse::{Entry, EntryKind, ParsedLine, parse_line};
pub use read::{ReadResult, read_new_lines, read_new_lines_limited};
pub use scan::{FileRole, SessionFile, discover};
pub use session::{Accumulator, SessionMeta};
pub use store::{FileState, ListQuery, MatchField, SearchHit, SessionRow, Store};
pub use transcript::{TranscriptItem, read_transcript};
pub use watch::{WatcherHandle, spawn_watcher};
