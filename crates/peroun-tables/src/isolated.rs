use std::path::Path;

use crate::grant::Grant;
use crate::parquet_table::ParquetTable;
use crate::{IsolatedFormat, Reader, Table, TableError};

pub(crate) fn open(path: &Path, root: &Path, format: IsolatedFormat) -> Result<Table, TableError> {
    let grant = Grant::new(path, Some(root));
    let reader = match format {
        IsolatedFormat::Parquet => Reader::Parquet(ParquetTable::open(&grant)?),
        IsolatedFormat::Xls | IsolatedFormat::Xlsb | IsolatedFormat::Ods => {
            return Err(TableError::Unsupported);
        }
    };
    Ok(Table {
        reader,
        order: None,
        isolated: false,
    })
}
