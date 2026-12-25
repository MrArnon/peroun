//! Readers for tabular files: CSV and TSV, spreadsheets and Parquet.

use calamine as _;
use csv as _;
use encoding_rs as _;
use parquet as _;
use quick_xml as _;
use serde_json as _;
use zip as _;

#[cfg(test)]
use rust_xlsxwriter as _;
#[cfg(test)]
use tempfile as _;
