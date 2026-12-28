//! Bounds checked on a hostile file's own structure before a library parses it.

use std::fs::File;

use crate::{IsolatedFormat, PrescanLimits, TableError};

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
    match format {
        IsolatedFormat::Parquet => Ok(()),
        IsolatedFormat::Xls => {
            cfb::check(file, limits)?;
            xls::check(file, limits)
        }
        IsolatedFormat::Xlsb => xlsb::check(file, limits),
        IsolatedFormat::Ods => ods::check(file, limits),
    }
}
