//! The agent programs Peroun can start, and the settings that choose them.

use dunce as _;
use peroun_cli as _;
use peroun_paths as _;
use serde_json as _;
use tempfile as _;

pub mod custom;
pub mod own;
pub mod resolve;
pub mod rows;
pub mod settings;
pub mod table;

pub use resolve::Launch;

pub const NOT_AVAILABLE: &str = "Not available yet";
