//! The reader's bounds, and the smaller ones a test may pass it.

use std::time::Duration;

use serde_json::{Map, Value};

const MIB: usize = 1024 * 1024;
const GIB: u64 = 1024 * 1024 * 1024;

pub const READER_HEAP_MAX: usize = 1024 * MIB;
pub const READER_AS_MAX: u64 = 4 * GIB;
pub const READER_JOB_MAX: u64 = 3 * GIB / 2;
pub const READERS_MAX: usize = 4;
pub const READER_IDLE: Duration = Duration::from_secs(300);
pub const READER_SWEEP: Duration = Duration::from_secs(60);
pub const READER_START: Duration = Duration::from_secs(10);
pub const READER_OPEN: Duration = Duration::from_secs(60);
pub const READER_PAGE: Duration = Duration::from_secs(30);
pub const READER_LONG: Duration = Duration::from_secs(120);
pub const READER_LINE_MAX: usize = 32 * MIB;
pub const READER_OOM_EXIT: i32 = 86;
pub const READER_STDERR_KEPT: usize = 64 * 1024;
pub const PREVIEW_SIDE: u32 = 1024;
pub const PREVIEW_MAX_BYTES: usize = 16 * MIB;
pub const PREVIEW_TIMEOUT: Duration = Duration::from_secs(20);

/// The variable that carries smaller limits to the reader, as a JSON object.
pub const READER_LIMITS_ENV: &str = "PEROUN_READER_LIMITS";

/// The variables the pool passes the reader on Windows; none elsewhere.
pub const READER_WINDOWS_ENV: &[&str] = if cfg!(windows) { &["SystemRoot"] } else { &[] };

pub const READER_ONE_FILE: &str = "This reader serves one file";
pub const TEST_ONLY: &str = "Not available";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    pub heap: usize,
    pub address_space: u64,
    pub start: Duration,
    pub open: Duration,
    pub page: Duration,
    pub long: Duration,
    pub line: usize,
    pub preview_bytes: usize,
    pub test: bool,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            heap: READER_HEAP_MAX,
            address_space: READER_AS_MAX,
            start: READER_START,
            open: READER_OPEN,
            page: READER_PAGE,
            long: READER_LONG,
            line: READER_LINE_MAX,
            preview_bytes: PREVIEW_MAX_BYTES,
            test: false,
        }
    }
}

fn smaller(set: &Map<String, Value>, key: &str, default: u64) -> u64 {
    set.get(key)
        .and_then(Value::as_u64)
        .filter(|&v| v <= default)
        .unwrap_or(default)
}

fn smaller_size(set: &Map<String, Value>, key: &str, default: usize) -> usize {
    usize::try_from(smaller(set, key, default as u64)).unwrap_or(default)
}

fn smaller_secs(set: &Map<String, Value>, key: &str, default: Duration) -> Duration {
    Duration::from_secs(smaller(set, key, default.as_secs()))
}

impl Limits {
    /// The defaults, each replaced by a smaller whole number from `var`'s JSON object.
    pub fn from_env(var: Option<&str>) -> Limits {
        let d = Limits::default();
        let Some(Value::Object(set)) = var.and_then(|v| serde_json::from_str(v).ok()) else {
            return d;
        };
        Limits {
            heap: smaller_size(&set, "heap", d.heap),
            address_space: smaller(&set, "addressSpace", d.address_space),
            start: smaller_secs(&set, "start", d.start),
            open: smaller_secs(&set, "open", d.open),
            page: smaller_secs(&set, "page", d.page),
            long: smaller_secs(&set, "long", d.long),
            line: smaller_size(&set, "line", d.line),
            preview_bytes: smaller_size(&set, "previewBytes", d.preview_bytes),
            test: set.get("test").and_then(Value::as_bool).unwrap_or(false),
        }
    }
}
