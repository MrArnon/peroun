use peroun_tables as _;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::NOT_AVAILABLE;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ColumnType {
    Text,
    Number,
    Date,
    Bool,
    Mixed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TableFormat {
    Csv,
    Tsv,
    Xlsx,
    Xlsm,
    Xlsb,
    Ods,
    Parquet,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableColumn {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: ColumnType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableSort {
    pub column: u32,
    pub descending: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableInfo {
    pub table_id: String,
    pub format: TableFormat,
    pub sheets: Vec<String>,
    pub sheet: u32,
    pub columns: Vec<TableColumn>,
    pub rows: u64,
    pub counting: bool,
    pub header: bool,
    pub delimiter: Option<String>,
    pub encoding: Option<String>,
    pub sort: Option<TableSort>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRows {
    pub offset: u64,
    pub rows: Vec<Vec<Option<String>>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellRef {
    pub row: u64,
    pub column: u32,
}

/// The open tables, by table id.
#[derive(Default)]
pub struct TableState {}

fn not_available<T>() -> Result<T, String> {
    Err(NOT_AVAILABLE.to_string())
}

#[tauri::command]
pub async fn table_open(app: AppHandle, id: String) -> Result<TableInfo, String> {
    let _ = (app, id);
    not_available()
}

#[tauri::command]
pub async fn table_status(app: AppHandle, table_id: String) -> Result<TableInfo, String> {
    let _ = (app, table_id);
    not_available()
}

#[tauri::command]
pub async fn table_select_sheet(
    app: AppHandle,
    table_id: String,
    sheet: u32,
) -> Result<TableInfo, String> {
    let _ = (app, table_id, sheet);
    not_available()
}

#[tauri::command]
pub async fn table_rows(
    app: AppHandle,
    table_id: String,
    offset: u64,
    limit: u32,
) -> Result<TableRows, String> {
    let _ = (app, table_id, offset, limit);
    not_available()
}

#[tauri::command]
pub async fn table_sort(
    app: AppHandle,
    table_id: String,
    column: Option<u32>,
    descending: bool,
) -> Result<TableInfo, String> {
    let _ = (app, table_id, column, descending);
    not_available()
}

#[tauri::command]
pub async fn table_set_header(
    app: AppHandle,
    table_id: String,
    header: bool,
) -> Result<TableInfo, String> {
    let _ = (app, table_id, header);
    not_available()
}

#[tauri::command]
pub async fn table_find(
    app: AppHandle,
    table_id: String,
    query: String,
    from: Option<CellRef>,
    backwards: bool,
) -> Result<Option<CellRef>, String> {
    let _ = (app, table_id, query, from, backwards);
    not_available()
}

#[tauri::command]
pub fn table_close(app: AppHandle, table_id: String) -> Result<(), String> {
    let _ = (app, table_id);
    not_available()
}
