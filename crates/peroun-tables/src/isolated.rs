use std::path::Path;

use crate::grant::Grant;
use crate::model::Format;
use crate::parquet_table::ParquetTable;
use crate::sheet::SheetTable;
use crate::{IsolatedFormat, Reader, SHEET_MAX_CELLS, Table, TableError, prescan};

/// The pre-scan on the opened handle, then the library on the same handle; Parquet opens once.
pub(crate) fn open(path: &Path, root: &Path, format: IsolatedFormat) -> Result<Table, TableError> {
    let grant = Grant::new(path, Some(root));
    let workbook = match format {
        IsolatedFormat::Parquet => {
            return Ok(Table::from_reader(Reader::Parquet(ParquetTable::open(
                &grant,
            )?)));
        }
        IsolatedFormat::Xls => Format::Xls,
        IsolatedFormat::Xlsb => Format::Xlsb,
        IsolatedFormat::Ods => Format::Ods,
    };
    let mut file = grant.open()?;
    prescan::check(&mut file, format)?;
    let reader = SheetTable::open_isolated(file, workbook, SHEET_MAX_CELLS).map(Reader::Sheet)?;
    Ok(Table::from_reader(reader))
}
