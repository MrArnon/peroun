use std::io::Read;

use crate::Reader;
use crate::csv_table::CsvTable;
use crate::grant::Grant;
use crate::model::{Format, TableError};
#[cfg(feature = "parquet")]
use crate::parquet_table::ParquetTable;
use crate::sheet::SheetTable;
use crate::zip_guard;

const PARQUET_MAGIC: [u8; 4] = *b"PAR1";
const ZIP_MAGIC: [u8; 4] = *b"PK\x03\x04";
/// The part the viewer's detection names a workbook by; the reader takes the same.
const WORKBOOK: &str = "xl/workbook.xml";
const BINARY_WORKBOOK: &str = "xl/workbook.bin";

fn magic(grant: &Grant) -> Option<[u8; 4]> {
    let mut magic = [0_u8; 4];
    let mut file = grant.open().ok()?;
    file.read_exact(&mut magic).ok().map(|()| magic)
}

/// The reader for a file: Parquet by its magic whatever the name, a ZIP by its parts, the rest
/// by extension. `.xls`, `.xlsb`, `.ods` and, without the `parquet` feature, Parquet are left to
/// the default app.
pub(crate) fn reader(grant: &Grant, sheet_max_cells: u64) -> Result<Reader, TableError> {
    let extension = grant
        .path()
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let named_xlsx = matches!(extension.as_str(), "xlsx" | "xlsm");
    match magic(grant) {
        Some(PARQUET_MAGIC) => return parquet(grant),
        Some(ZIP_MAGIC) => {
            let archive = zip_guard::check(grant)?;
            if archive.index_for_name(WORKBOOK).is_none() {
                let binary = archive.index_for_name(BINARY_WORKBOOK).is_some();
                return Err(if named_xlsx && !binary {
                    TableError::Unreadable
                } else {
                    TableError::Unsupported
                });
            }
            let format = if extension == "xlsm" {
                Format::Xlsm
            } else {
                Format::Xlsx
            };
            return SheetTable::open(archive, format, sheet_max_cells).map(Reader::Sheet);
        }
        _ => {}
    }
    Ok(match extension.as_str() {
        "csv" => Reader::Csv(CsvTable::open(grant, false)?),
        "tsv" | "tab" => Reader::Csv(CsvTable::open(grant, true)?),
        "xlsx" | "xlsm" => return Err(TableError::Unreadable),
        "parquet" => return parquet(grant),
        _ => return Err(TableError::Unsupported),
    })
}

#[cfg(feature = "parquet")]
fn parquet(grant: &Grant) -> Result<Reader, TableError> {
    ParquetTable::open(grant).map(Reader::Parquet)
}

#[cfg(not(feature = "parquet"))]
fn parquet(_: &Grant) -> Result<Reader, TableError> {
    Err(TableError::Unsupported)
}
