use std::path::{Path, PathBuf};

use sha2 as _;

const NOT_YET: &str = "not available yet";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deb {
    pub asset: String,
    pub control: String,
    pub size: u64,
    pub sha256: String,
}

pub fn read_deb(path: &Path) -> Result<Deb, String> {
    let _ = path;
    Err(NOT_YET.into())
}

pub fn control_from_deb(bytes: &[u8]) -> Result<String, String> {
    let _ = bytes;
    Err(NOT_YET.into())
}

pub fn field(control: &str, name: &str) -> Option<String> {
    let _ = (control, name);
    None
}

pub fn packages(version: &str, debs: &[Deb]) -> String {
    let _ = (version, debs);
    String::new()
}

pub fn gzip(bytes: &[u8]) -> Vec<u8> {
    let _ = bytes;
    vec![]
}

pub fn release(
    packages: &[u8],
    packages_gz: &[u8],
    architectures: &[String],
    date: &str,
) -> String {
    let _ = (packages, packages_gz, architectures, date);
    String::new()
}

pub fn write_repo(
    version: &str,
    folder: &Path,
    out: &Path,
    date: Option<&str>,
) -> Result<Vec<PathBuf>, String> {
    let _ = (version, folder, out, date);
    Err(NOT_YET.into())
}
