//! Bounds checked on a hostile file's own structure before a library parses it.

use std::fs::File;
use std::io::{BufReader, Seek, SeekFrom};

use zip::ZipArchive;

use crate::{IsolatedFormat, PrescanLimits, TableError, zip_guard};

mod cfb;
mod ods;
mod xls;
mod xlsb;

pub fn check(file: &mut File, format: IsolatedFormat) -> Result<(), TableError> {
    check_with_limits(file, format, &PrescanLimits::DEFAULT)
}

/// `check` with the limits replaced, for tests.
#[doc(hidden)]
pub fn check_with_limits(
    file: &mut File,
    format: IsolatedFormat,
    limits: &PrescanLimits,
) -> Result<(), TableError> {
    let checked = match format {
        IsolatedFormat::Parquet => Ok(()),
        IsolatedFormat::Xls => {
            cfb::workbook(file, limits).and_then(|stream| xls::check(&stream, file, limits))
        }
        IsolatedFormat::Xlsb => xlsb::check(file, limits),
        IsolatedFormat::Ods => ods::check(file, limits),
    };
    file.seek(SeekFrom::Start(0))
        .map_err(|_| TableError::Unreadable)?;
    checked
}

/// The archive in `file` past Plan 4's ZIP guards, on a second handle to the same file.
fn archive(file: &File) -> Result<ZipArchive<BufReader<File>>, TableError> {
    let handle = file.try_clone().map_err(|_| TableError::Unreadable)?;
    zip_guard::check_file(handle)
}
