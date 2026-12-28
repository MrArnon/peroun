use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::panic::{AssertUnwindSafe, UnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

pub use peroun_reader_protocol::CellRef;
use peroun_tables::{Format, Info, IsolatedFormat, Table, TableError, TableFilter, TablePage};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::ViewKind;
use super::access::ViewerState;
use super::isolated::{ReaderPool, open_isolated};

pub const MAX_OPEN_TABLES: usize = 16;
const PAGE_LIMIT: u32 = 500;
const CLOSED: &str = "This table is closed";
const UNREADABLE: &str = "The file could not be read";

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
    Xls,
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
    pub isolated: bool,
    pub filtered: Option<u64>,
    pub filtering: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRows {
    pub offset: u64,
    pub rows: Vec<Vec<Option<String>>>,
    /// The file's row number of each row sent.
    pub numbers: Vec<u64>,
}

/// A table's calls, served in this process or by a reader process.
pub trait TableOps: Send {
    fn info(&self) -> Result<Info, String>;
    fn select_sheet(&mut self, sheet: usize) -> Result<(), String>;
    fn set_header(&mut self, header: bool) -> Result<(), String>;
    fn rows(&mut self, offset: u64, limit: usize) -> Result<TablePage, String>;
    fn sort(&mut self, column: Option<usize>, descending: bool) -> Result<(), String>;
    fn find(
        &mut self,
        query: &str,
        from: Option<CellRef>,
        backwards: bool,
    ) -> Result<Option<CellRef>, String>;
    fn filter(&mut self, filter: Option<TableFilter>) -> Result<(), String>;
    fn close(&mut self);
}

impl TableOps for Table {
    fn info(&self) -> Result<Info, String> {
        Ok(Table::info(self))
    }

    fn select_sheet(&mut self, sheet: usize) -> Result<(), String> {
        Table::select_sheet(self, sheet).map_err(message)
    }

    fn set_header(&mut self, header: bool) -> Result<(), String> {
        Table::set_header(self, header).map_err(message)
    }

    fn rows(&mut self, offset: u64, limit: usize) -> Result<TablePage, String> {
        let rows = Table::rows(self, offset, limit).map_err(message)?;
        let numbers = self.row_numbers(offset, rows.len()).map_err(message)?;
        Ok(TablePage { rows, numbers })
    }

    fn sort(&mut self, column: Option<usize>, descending: bool) -> Result<(), String> {
        Table::sort(self, column, descending).map_err(message)
    }

    fn find(
        &mut self,
        query: &str,
        from: Option<CellRef>,
        backwards: bool,
    ) -> Result<Option<CellRef>, String> {
        let from = from.map(|c| (c.row, usize::try_from(c.column).unwrap_or(usize::MAX)));
        let found = Table::find(self, query, from, backwards).map_err(message)?;
        Ok(found.map(|(row, column)| CellRef {
            row,
            column: index(column),
        }))
    }

    fn filter(&mut self, filter: Option<TableFilter>) -> Result<(), String> {
        Table::filter(self, filter).map_err(message)
    }

    fn close(&mut self) {}
}

/// Where a table's rows come from, for the query tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableSource {
    pub path: PathBuf,
    pub root: PathBuf,
    pub format: TableFormat,
    pub delimiter: Option<char>,
    pub header: bool,
}

impl From<peroun_tables::ColumnType> for ColumnType {
    fn from(kind: peroun_tables::ColumnType) -> Self {
        use peroun_tables::ColumnType as Kind;
        match kind {
            Kind::Text => Self::Text,
            Kind::Number => Self::Number,
            Kind::Date => Self::Date,
            Kind::Bool => Self::Bool,
            Kind::Mixed => Self::Mixed,
        }
    }
}

impl From<Format> for TableFormat {
    fn from(format: Format) -> Self {
        match format {
            Format::Csv => Self::Csv,
            Format::Tsv => Self::Tsv,
            Format::Xlsx => Self::Xlsx,
            Format::Xlsm => Self::Xlsm,
            Format::Parquet => Self::Parquet,
            Format::Xls => Self::Xls,
            Format::Xlsb => Self::Xlsb,
            Format::Ods => Self::Ods,
        }
    }
}

fn index(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

pub(crate) fn table_info(table_id: &str, info: Info) -> TableInfo {
    TableInfo {
        table_id: table_id.to_string(),
        format: info.format.into(),
        sheets: info.sheets,
        sheet: index(info.sheet),
        columns: info
            .columns
            .into_iter()
            .map(|c| TableColumn {
                name: c.name,
                kind: c.kind.into(),
            })
            .collect(),
        rows: info.rows,
        counting: info.counting,
        header: info.header,
        delimiter: info.delimiter.map(String::from),
        encoding: info.encoding.map(str::to_string),
        sort: info.sort.map(|(column, descending)| TableSort {
            column: index(column),
            descending,
        }),
        note: info.note,
        isolated: info.isolated,
        filtered: info.filtered,
        filtering: info.filtering,
    }
}

fn message(error: TableError) -> String {
    error.message().to_string()
}

/// Runs `f`, turning a panic into the fixed error.
pub fn guarded<T>(f: impl FnOnce() -> Result<T, String> + UnwindSafe) -> Result<T, String> {
    catch_unwind(f).unwrap_or_else(|_| Err(UNREADABLE.to_string()))
}

// Two hashes under OS-seeded keys stand in for random bytes, without a new dependency.
fn new_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let keys = RandomState::new();
    (0..2_u8)
        .map(|part| {
            let mut hasher = keys.build_hasher();
            hasher.write_u8(part);
            hasher.write_u128(nanos);
            format!("{:016x}", hasher.finish())
        })
        .collect()
}

type Shared = Arc<Mutex<Box<dyn TableOps>>>;

struct Entry {
    table: Shared,
    used: u64,
    source: Option<TableSource>,
    /// The live query result of this table, by id.
    result: Option<String>,
    /// The table this one is a query result of.
    result_of: Option<String>,
}

#[derive(Default)]
struct Open {
    tables: HashMap<String, Entry>,
    clock: u64,
}

impl Open {
    fn new_id(&self) -> String {
        loop {
            let id = new_id();
            if !self.tables.contains_key(&id) {
                break id;
            }
        }
    }

    /// Removes the table and a result of it, unlinking it from its source.
    fn remove(&mut self, table_id: &str, closed: &mut Vec<Shared>) {
        let Some(entry) = self.tables.remove(table_id) else {
            return;
        };
        if let Some(source) = entry
            .result_of
            .as_deref()
            .and_then(|s| self.tables.get_mut(s))
        {
            source.result = None;
        }
        if let Some(result) = entry.result {
            self.remove(&result, closed);
        }
        closed.push(entry.table);
    }

    /// Closes the least recently used tables past `MAX_OPEN_TABLES`, never one with a result.
    fn evict(&mut self, closed: &mut Vec<Shared>) {
        while self.tables.len() > MAX_OPEN_TABLES {
            let oldest = self
                .tables
                .iter()
                .filter(|(_, entry)| entry.result.is_none())
                .min_by_key(|(_, entry)| entry.used)
                .map(|(id, _)| id.clone());
            match oldest {
                Some(oldest) => self.remove(&oldest, closed),
                None => break,
            }
        }
    }

    fn insert(&mut self, ops: Box<dyn TableOps>, source: Option<TableSource>) -> String {
        let id = self.new_id();
        self.clock += 1;
        let entry = Entry {
            table: Arc::new(Mutex::new(ops)),
            used: self.clock,
            source,
            result: None,
            result_of: None,
        };
        self.tables.insert(id.clone(), entry);
        id
    }
}

fn close_all(closed: Vec<Shared>) {
    for table in closed {
        table.lock().unwrap_or_else(PoisonError::into_inner).close();
    }
}

/// The open tables, by table id; the least recently used closes past `MAX_OPEN_TABLES`.
#[derive(Default)]
pub struct TableState {
    open: Mutex<Open>,
}

impl TableState {
    fn lock(&self) -> MutexGuard<'_, Open> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn touch(&self, table_id: &str) -> Result<Shared, String> {
        let mut open = self.lock();
        open.clock += 1;
        let clock = open.clock;
        let entry = open.tables.get_mut(table_id).ok_or(CLOSED)?;
        entry.used = clock;
        Ok(entry.table.clone())
    }

    /// Runs `f` on the table; a panic closes it and answers the fixed error.
    fn with<T>(
        &self,
        table_id: &str,
        f: impl FnOnce(&mut dyn TableOps) -> Result<T, String>,
    ) -> Result<T, String> {
        let table = self.touch(table_id)?;
        let answer = catch_unwind(AssertUnwindSafe(|| {
            let mut table = table.lock().unwrap_or_else(PoisonError::into_inner);
            f(table.as_mut())
        }));
        answer.unwrap_or_else(|_| {
            self.close_with(table_id);
            Err(UNREADABLE.to_string())
        })
    }

    fn info_of(
        &self,
        table_id: &str,
        f: impl FnOnce(&mut dyn TableOps) -> Result<(), String>,
    ) -> Result<TableInfo, String> {
        self.with(table_id, |t| {
            f(t)?;
            t.info()
        })
        .map(|info| table_info(table_id, info))
    }

    pub fn insert(&self, ops: Box<dyn TableOps>, source: Option<TableSource>) -> String {
        let mut closed = Vec::new();
        let id = {
            let mut open = self.lock();
            let id = open.insert(ops, source);
            open.evict(&mut closed);
            id
        };
        close_all(closed);
        id
    }

    pub fn open_with(&self, path: &Path) -> Result<TableInfo, String> {
        self.open_table(|| Table::open(path), None)
    }

    /// Opens a file granted under `root`; later reads refuse it once it leaves `root`.
    pub fn open_in(&self, path: &Path, root: &Path) -> Result<TableInfo, String> {
        let source = |info: &Info| TableSource {
            path: path.to_path_buf(),
            root: root.to_path_buf(),
            format: info.format.into(),
            delimiter: info.delimiter,
            header: info.header,
        };
        self.open_table(|| Table::open_in(path, root), Some(&source))
    }

    fn open_table(
        &self,
        open: impl FnOnce() -> Result<Table, TableError> + UnwindSafe,
        source: Option<&dyn Fn(&Info) -> TableSource>,
    ) -> Result<TableInfo, String> {
        let (table, info) = guarded(|| {
            let table = open().map_err(message)?;
            let info = table.info();
            Ok((table, info))
        })?;
        let id = self.insert(Box::new(table), source.map(|s| s(&info)));
        Ok(table_info(&id, info))
    }

    pub fn status_with(&self, table_id: &str) -> Result<TableInfo, String> {
        self.info_of(table_id, |_| Ok(()))
    }

    pub fn select_sheet_with(&self, table_id: &str, sheet: u32) -> Result<TableInfo, String> {
        let sheet = usize::try_from(sheet).unwrap_or(usize::MAX);
        self.info_of(table_id, |t| t.select_sheet(sheet))
    }

    pub fn rows_with(&self, table_id: &str, offset: u64, limit: u32) -> Result<TableRows, String> {
        let limit = limit.min(PAGE_LIMIT) as usize;
        let page = self.with(table_id, |t| t.rows(offset, limit))?;
        Ok(TableRows {
            offset,
            rows: page.rows,
            numbers: page.numbers,
        })
    }

    pub fn sort_with(
        &self,
        table_id: &str,
        column: Option<u32>,
        descending: bool,
    ) -> Result<TableInfo, String> {
        let column = column.map(|c| usize::try_from(c).unwrap_or(usize::MAX));
        self.info_of(table_id, |t| t.sort(column, descending))
    }

    pub fn set_header_with(&self, table_id: &str, header: bool) -> Result<TableInfo, String> {
        self.info_of(table_id, |t| t.set_header(header))
    }

    pub fn find_with(
        &self,
        table_id: &str,
        query: &str,
        from: Option<CellRef>,
        backwards: bool,
    ) -> Result<Option<CellRef>, String> {
        self.with(table_id, |t| t.find(query, from, backwards))
    }

    pub fn filter(&self, table_id: &str, filter: Option<TableFilter>) -> Result<TableInfo, String> {
        self.info_of(table_id, |t| t.filter(filter))
    }

    /// The table's file, with the delimiter and header its rows are read with now.
    pub fn source_of(&self, table_id: &str) -> Option<TableSource> {
        let (table, source) = {
            let open = self.lock();
            let entry = open.tables.get(table_id)?;
            (entry.table.clone(), entry.source.clone()?)
        };
        let info = table
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .info()
            .ok()?;
        Some(TableSource {
            delimiter: info.delimiter,
            header: info.header,
            ..source
        })
    }

    /// Adds a query result of `source_id`, closing the one before it.
    pub fn insert_result(&self, source_id: &str, ops: Box<dyn TableOps>) -> Result<String, String> {
        let mut closed = Vec::new();
        let answer = {
            let mut open = self.lock();
            match open.tables.get(source_id).map(|e| e.result.clone()) {
                None => Err(CLOSED.to_string()),
                Some(previous) => {
                    if let Some(previous) = previous {
                        open.remove(&previous, &mut closed);
                    }
                    let id = open.insert(ops, None);
                    if let Some(entry) = open.tables.get_mut(&id) {
                        entry.result_of = Some(source_id.to_string());
                    }
                    if let Some(source) = open.tables.get_mut(source_id) {
                        source.result = Some(id.clone());
                    }
                    open.evict(&mut closed);
                    Ok(id)
                }
            }
        };
        close_all(closed);
        answer
    }

    pub fn close_result(&self, source_id: &str) {
        let mut closed = Vec::new();
        {
            let mut open = self.lock();
            let result = open.tables.get(source_id).and_then(|e| e.result.clone());
            if let Some(result) = result {
                open.remove(&result, &mut closed);
            }
        }
        close_all(closed);
    }

    pub fn close_with(&self, table_id: &str) {
        let mut closed = Vec::new();
        self.lock().remove(table_id, &mut closed);
        close_all(closed);
    }
}

/// Runs a table call on the blocking pool.
async fn blocking<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&TableState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || f(&app.state::<TableState>()))
        .await
        .unwrap_or_else(|_| Err(UNREADABLE.to_string()))
}

/// The format only the reader process opens, by the file's extension.
pub fn isolated_format(path: &Path) -> Option<IsolatedFormat> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "parquet" => Some(IsolatedFormat::Parquet),
        "xls" => Some(IsolatedFormat::Xls),
        "xlsb" => Some(IsolatedFormat::Xlsb),
        "ods" => Some(IsolatedFormat::Ods),
        _ => None,
    }
}

#[tauri::command]
pub async fn table_open(app: AppHandle, id: String) -> Result<TableInfo, String> {
    let handle = app.clone();
    blocking(app, move |s| {
        let viewer = handle.try_state::<ViewerState>().ok_or(UNREADABLE)?;
        let (granted, kind) = viewer.granted_as(&id)?;
        match isolated_format(&granted.path) {
            Some(format) if kind == Some(ViewKind::Table) => {
                let pool = handle.try_state::<ReaderPool>().ok_or(UNREADABLE)?;
                open_isolated(s, &pool, &granted, format)
            }
            _ => s.open_in(&granted.path, &granted.root),
        }
    })
    .await
}

#[tauri::command]
pub async fn table_status(app: AppHandle, table_id: String) -> Result<TableInfo, String> {
    blocking(app, move |s| s.status_with(&table_id)).await
}

#[tauri::command]
pub async fn table_select_sheet(
    app: AppHandle,
    table_id: String,
    sheet: u32,
) -> Result<TableInfo, String> {
    blocking(app, move |s| s.select_sheet_with(&table_id, sheet)).await
}

#[tauri::command]
pub async fn table_rows(
    app: AppHandle,
    table_id: String,
    offset: u64,
    limit: u32,
) -> Result<TableRows, String> {
    blocking(app, move |s| s.rows_with(&table_id, offset, limit)).await
}

#[tauri::command]
pub async fn table_sort(
    app: AppHandle,
    table_id: String,
    column: Option<u32>,
    descending: bool,
) -> Result<TableInfo, String> {
    blocking(app, move |s| s.sort_with(&table_id, column, descending)).await
}

#[tauri::command]
pub async fn table_set_header(
    app: AppHandle,
    table_id: String,
    header: bool,
) -> Result<TableInfo, String> {
    blocking(app, move |s| s.set_header_with(&table_id, header)).await
}

#[tauri::command]
pub async fn table_find(
    app: AppHandle,
    table_id: String,
    query: String,
    from: Option<CellRef>,
    backwards: bool,
) -> Result<Option<CellRef>, String> {
    blocking(app, move |s| {
        s.find_with(&table_id, &query, from, backwards)
    })
    .await
}

#[tauri::command]
pub async fn table_filter(
    app: AppHandle,
    table_id: String,
    filter: Option<TableFilter>,
) -> Result<TableInfo, String> {
    blocking(app, move |s| s.filter(&table_id, filter)).await
}

#[tauri::command]
pub async fn table_close(app: AppHandle, table_id: String) -> Result<(), String> {
    blocking(app, move |s| {
        s.close_with(&table_id);
        Ok(())
    })
    .await
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_table_opened_in_its_root_is_not_read_once_it_leaves() {
        let (dir, outside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let root = dir.path().canonicalize().unwrap();
        let path = root.join("rows.csv");
        let rows: String = (0..2_000).map(|n| format!("fake,{n}\n")).collect();
        std::fs::write(&path, &rows).unwrap();
        let elsewhere = outside.path().canonicalize().unwrap().join("rows.csv");
        std::fs::write(&elsewhere, &rows).unwrap();

        let state = TableState::default();
        let table = Table::open_in(&path, &root).unwrap();
        table.wait_counted();
        let id = state.insert(Box::new(table), None);
        assert_eq!(state.rows_with(&id, 1_000, 1).unwrap().rows.len(), 1);
        std::fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &path).unwrap();
        assert_eq!(
            state.rows_with(&id, 1_500, 1).err().as_deref(),
            Some(UNREADABLE)
        );
    }
}
