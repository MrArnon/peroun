//! Readers for notebooks and slide decks.

use base64 as _;
use quick_xml as _;
use serde as _;
use serde_json as _;
use zip as _;

#[cfg(test)]
use tempfile as _;
