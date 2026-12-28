use std::fs::File;
use std::path::Path;

use crate::grant::Grant;
use crate::model::Format;
use crate::parquet_table::ParquetTable;
use crate::sheet::SheetTable;
use crate::{IsolatedFormat, Reader, SHEET_MAX_CELLS, Table, TableError, prescan};

/// The pre-scan on the opened handle, then the library on the same handle.
pub(crate) fn open(path: &Path, root: &Path, format: IsolatedFormat) -> Result<Table, TableError> {
    let grant = Grant::new(path, Some(root));
    let mut file = grant.open()?;
    prescan::check(&mut file, format)?;
    let reader = match format {
        IsolatedFormat::Parquet => Reader::Parquet(ParquetTable::open(&grant)?),
        IsolatedFormat::Xls => sheet(file, Format::Xls)?,
        IsolatedFormat::Xlsb => sheet(file, Format::Xlsb)?,
        IsolatedFormat::Ods => sheet(file, Format::Ods)?,
    };
    Ok(Table::from_reader(reader))
}

fn sheet(file: File, format: Format) -> Result<Reader, TableError> {
    SheetTable::open_isolated(file, format, SHEET_MAX_CELLS).map(Reader::Sheet)
}
