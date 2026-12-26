//! Reading and writing the text files the editor opens.

use peroun_git as _;
use tempfile as _;

pub mod text {
    use sha2::{Digest, Sha256};

    /// SHA-256 of `bytes` as 64 lower-case hex digits.
    pub fn hash_hex(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}
