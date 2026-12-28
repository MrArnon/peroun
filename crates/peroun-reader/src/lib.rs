//! The reader process: opens one hostile table file under memory bounds and answers requests.

use base64 as _;
use serde_json as _;

#[cfg(unix)]
use nix as _;
#[cfg(windows)]
use peroun_winproc as _;

pub mod alloc;
pub mod memory;
pub mod open;
pub mod serve;
pub mod thumbnail;

/// The answer of every request a later task serves.
pub const NOT_AVAILABLE: &str = "Not available yet";
