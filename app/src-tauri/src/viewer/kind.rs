use std::path::Path;

use zip as _;

use super::ViewKind;

/// The view a file opens in, from its name and its first bytes.
pub fn detect(name: &Path, head: &[u8]) -> ViewKind {
    let _ = (name, head);
    ViewKind::Other
}
