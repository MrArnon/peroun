use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::Reader;
use crate::csv_table::CsvTable;
use crate::model::{Format, TableError};
use crate::parquet_table::ParquetTable;
use crate::sheet::SheetTable;

const PARQUET_MAGIC: [u8; 4] = *b"PAR1";

fn starts_with_parquet_magic(path: &Path) -> bool {
    let mut magic = [0_u8; 4];
    File::open(path)
        .and_then(|mut file| file.read_exact(&mut magic))
        .is_ok_and(|()| magic == PARQUET_MAGIC)
}

/// The reader for a file: Parquet by its magic whatever the name, the rest by extension.
pub(crate) fn reader(path: &Path, sheet_max_cells: u64) -> Result<Reader, TableError> {
    if starts_with_parquet_magic(path) {
        return ParquetTable::open(path).map(Reader::Parquet);
    }
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let sheet = |format| SheetTable::open(path, format, sheet_max_cells).map(Reader::Sheet);
    Ok(match extension.as_str() {
        "csv" => Reader::Csv(CsvTable::open(path, false)?),
        "tsv" | "tab" => Reader::Csv(CsvTable::open(path, true)?),
        "xlsx" => sheet(Format::Xlsx)?,
        "xlsm" => sheet(Format::Xlsm)?,
        "xlsb" => sheet(Format::Xlsb)?,
        "ods" => sheet(Format::Ods)?,
        "parquet" => Reader::Parquet(ParquetTable::open(path)?),
        _ => return Err(TableError::Unsupported),
    })
}
