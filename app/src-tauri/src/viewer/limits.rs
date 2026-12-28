//! The viewers' bounds and fixed lines that the core holds.

use std::time::Duration;

pub const QUERY_MAX_BYTES: usize = 64 * 1024;
pub const QUERY_MAX_ROWS: usize = 10_000;
pub const QUERY_MAX_STDOUT: usize = 16 * 1024 * 1024;
pub const QUERY_MAX_STDERR: usize = 64 * 1024;
pub const QUERY_TIMEOUT: Duration = Duration::from_secs(60);
/// One of them a table.
pub const QUERIES_MAX: usize = 2;
pub const QUERY_ERROR_SHOWN: usize = 2_000;
pub const VIEWER_PREFS_MAX: u64 = 4 * 1024;
/// The oldest query tool release with its safe mode.
pub const QUERY_TOOL_FLOOR: (u32, u32, u32) = (1, 2, 0);
pub const QUERY_SENTINEL: &str = "peroun-locked";
/// Mirrors the UI's.
pub const DROP_OPEN_MAX: usize = 10;

pub const READER_FAILED: &str = "This file is too large or too damaged to read here";
pub const READER_EVICTED: &str = "Closed to make room; Reload";
pub const READER_MISSING: &str =
    "This file needs Peroun's reader, which is missing; reinstall Peroun";
pub const QUERY_NO_TOOL: &str = "No query tool found";
pub const QUERY_TOO_OLD: &str = "This query tool is too old for safe use here";
pub const QUERY_NO_READER: &str = "Your query tool has no reader for this format here";
pub const QUERY_BAD_PATH: &str = "This file's path cannot be passed to the query tool";
pub const QUERY_DOT_LINE: &str = "Lines starting with a dot are not run here";
pub const QUERY_TOO_MUCH: &str = "The query tool's answer is too long; add a LIMIT";
pub const QUERY_NOT_LOCKED: &str =
    "Your query tool did not confirm its locked settings; nothing was shown";
pub const QUERY_TIMED_OUT: &str = "The query took longer than 60 s and was stopped";
pub const QUERY_BUSY_TABLE: &str = "A query is already running for this table";
pub const QUERY_BUSY: &str = "Two queries are running; wait for one";
pub const REVERT_NEW_FILE: &str = "A new file cannot be rejected here";
pub const REVERT_OUTSIDE: &str = "This file is not in a repository Peroun knows";
pub const DROP_AGAIN: &str = "Drop the file again";
pub const PREVIEW_NONE: &str = "The system has no preview for this file";
pub const PREVIEW_FAILED: &str = "The previewer could not open this file";
pub const CMAP_UNKNOWN: &str = "Unknown character map";
pub const CMAP_UNREADABLE: &str = "The character map could not be read";
