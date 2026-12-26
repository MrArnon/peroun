//! A bounded client for language servers.

#[cfg(all(test, unix))]
use nix as _;
use process_wrap as _;
use serde as _;
#[cfg(test)]
use tempfile as _;
use url as _;

pub mod documents;
pub mod framing;
pub mod languages;
pub mod sample;
pub mod server;
pub mod table;
pub mod types;
