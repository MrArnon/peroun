use serde::{Deserialize, Serialize};

use crate::{Row, SHARED_STRINGS_MAX, SHEET_MAX_CELLS, SORT_MAX_ROWS};
#[cfg(feature = "reader")]
use crate::{Table, TableError};
#[cfg(feature = "reader")]
use std::path::Path;

pub const FILTERS_MAX: usize = 16;
pub const FILTER_VALUE_MAX: usize = 1024;
pub const FILTER_MAX_ROWS: u64 = SORT_MAX_ROWS;
pub const CFB_MAX_SECTORS: u64 = 1 << 20;
pub const CFB_MAX_STREAM: u64 = 256 * 1024 * 1024;
pub const BIFF_MAX_RECORDS: u64 = 50_000_000;
pub const ODS_MAX_ROW_REPEAT: u64 = 1_048_576;
pub const ODS_MAX_COL_REPEAT: u64 = 16_384;

pub const FILTER_REFUSED: &str = "This filter cannot be used";
pub const FILTER_TOO_MANY: &str = "Too many rows to filter";

/// The formats only the reader process opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IsolatedFormat {
    Parquet,
    Xls,
    Xlsb,
    Ods,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FilterOp {
    Contains,
    NotContains,
    Equals,
    NotEquals,
    StartsWith,
    Empty,
    NotEmpty,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Between,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnCondition {
    pub column: usize,
    pub op: FilterOp,
    pub value: Option<String>,
    pub value2: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableFilter {
    pub any: Option<String>,
    pub columns: Vec<ColumnCondition>,
}

/// Rows with the file's row number of each.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TablePage {
    pub rows: Vec<Row>,
    pub numbers: Vec<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrescanLimits {
    pub cfb_sectors: u64,
    pub cfb_stream: u64,
    pub biff_records: u64,
    pub sheet_cells: u64,
    pub shared_strings: u64,
    pub ods_row_repeat: u64,
    pub ods_col_repeat: u64,
}

impl PrescanLimits {
    pub const DEFAULT: PrescanLimits = PrescanLimits {
        cfb_sectors: CFB_MAX_SECTORS,
        cfb_stream: CFB_MAX_STREAM,
        biff_records: BIFF_MAX_RECORDS,
        sheet_cells: SHEET_MAX_CELLS,
        shared_strings: SHARED_STRINGS_MAX,
        ods_row_repeat: ODS_MAX_ROW_REPEAT,
        ods_col_repeat: ODS_MAX_COL_REPEAT,
    };
}

#[cfg(feature = "reader")]
impl Table {
    pub fn open_isolated(
        path: &Path,
        root: &Path,
        format: IsolatedFormat,
    ) -> Result<Table, TableError> {
        let mut table = crate::isolated::open(path, root, format)?;
        table.isolated = true;
        Ok(table)
    }
}
