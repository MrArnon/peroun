//! Creating, renaming and moving files and folders, and sending them to the Trash.

use std::path::Path;

#[cfg(unix)]
use libc as _;
use trash as _;
#[cfg(windows)]
use windows_sys as _;

pub const MAX_NAME_BYTES: usize = 255;
pub const MAX_COUNTED: u32 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    Dots,
    Separator,
    Control,
    Git,
    TooLong,
    Reserved,
    BadChar,
    TrailingDot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileError {
    Exists,
    CrossDevice,
    NotFound,
    NoTrash,
    Unsupported,
    InUse,
    LinkResolved,
    Io,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counted {
    pub items: u32,
    pub capped: bool,
    pub nested_git: bool,
}

pub fn check_name(_name: &str, _windows_rules: bool) -> Result<(), NameError> {
    Err(NameError::Reserved)
}

pub fn rename_no_replace(_from: &Path, _to: &Path) -> Result<(), FileError> {
    Err(FileError::Unsupported)
}

pub fn create_folder(_path: &Path) -> Result<(), FileError> {
    Err(FileError::Unsupported)
}

pub fn count_items(_folder: &Path, _cap: u32) -> Counted {
    Counted::default()
}

pub trait Trash: Send + Sync {
    fn delete(&self, path: &Path) -> Result<(), FileError>;
}

/// The system's own Trash.
pub struct SystemTrash;

impl Trash for SystemTrash {
    fn delete(&self, _path: &Path) -> Result<(), FileError> {
        Err(FileError::NoTrash)
    }
}
