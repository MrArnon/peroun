//! The shell's still image of a file, as a PNG.

use std::io;
use std::path::Path;

use ::windows as _;
use png as _;

const FILE_ATTRIBUTE_OFFLINE: u32 = 0x1000;
const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x4_0000;
const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;

pub fn shell_image(_path: &Path, _side: u32) -> io::Result<Vec<u8>> {
    Err(io::Error::other("Not available yet"))
}

/// Whether a file's attributes say its bytes live elsewhere and reading them would fetch them.
pub fn is_cloud_placeholder(attributes: u32) -> bool {
    attributes
        & (FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
        != 0
}
