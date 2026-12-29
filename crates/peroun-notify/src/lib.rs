//! The line an agent's hook sends to Peroun when it waits or finishes, and its limits.

use std::path::{Path, PathBuf};

pub const NOTIFY_MSG_MAX: usize = 256;
pub const NOTIFY_READ_MS: u64 = 1_000;
pub const NOTIFY_CONNECT_MS: u64 = 200;
pub const NOTIFY_RATE_MAX: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Waiting,
    Finished,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Waiting => "waiting",
            Kind::Finished => "finished",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub kind: Kind,
    pub tab: Option<String>,
}

pub fn encode(call: &Call) -> String {
    let _ = call;
    String::new()
}

pub fn decode(line: &[u8]) -> Option<Call> {
    let _ = line;
    None
}

/// The channel's socket path or pipe name, from the app's data folder.
pub fn channel_path(data_dir: &Path) -> PathBuf {
    data_dir.join("n.sock")
}

pub fn channel_path_with(data_dir: &Path, temp: &Path, uid: u32, max: usize) -> PathBuf {
    let _ = (temp, uid, max);
    channel_path(data_dir)
}
