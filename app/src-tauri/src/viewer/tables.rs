use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::panic::{AssertUnwindSafe, UnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use peroun_tables::{Format, Info, Table, TableError};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::access::granted;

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
        }
    }
}

fn index(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn table_info(table_id: &str, info: Info) -> TableInfo {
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

struct Entry {
    table: Arc<Mutex<Table>>,
    used: u64,
}

#[derive(Default)]
struct Open {
    tables: HashMap<String, Entry>,
    clock: u64,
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

    fn touch(&self, table_id: &str) -> Result<Arc<Mutex<Table>>, String> {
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
        f: impl FnOnce(&mut Table) -> Result<T, TableError>,
    ) -> Result<T, String> {
        let table = self.touch(table_id)?;
        let answer = catch_unwind(AssertUnwindSafe(|| {
            let mut table = table.lock().unwrap_or_else(PoisonError::into_inner);
            f(&mut table).map_err(message)
        }));
        answer.unwrap_or_else(|_| {
            self.close_with(table_id);
            Err(UNREADABLE.to_string())
        })
    }

    pub fn open_with(&self, path: &Path) -> Result<TableInfo, String> {
        self.open_table(|| Table::open(path))
    }

    /// Opens a file granted under `root`; later reads refuse it once it leaves `root`.
    pub fn open_in(&self, path: &Path, root: &Path) -> Result<TableInfo, String> {
        self.open_table(|| Table::open_in(path, root))
    }

    fn open_table(
        &self,
        open: impl FnOnce() -> Result<Table, TableError> + UnwindSafe,
    ) -> Result<TableInfo, String> {
        let (table, info) = guarded(|| {
            let table = open().map_err(message)?;
            let info = table.info();
            Ok((table, info))
        })?;
        let mut open = self.lock();
        let id = loop {
            let id = new_id();
            if !open.tables.contains_key(&id) {
                break id;
            }
        };
        open.clock += 1;
        let used = open.clock;
        let table = Arc::new(Mutex::new(table));
        open.tables.insert(id.clone(), Entry { table, used });
        while open.tables.len() > MAX_OPEN_TABLES {
            let oldest = open
                .tables
                .iter()
                .min_by_key(|(_, entry)| entry.used)
                .map(|(id, _)| id.clone());
            match oldest {
                Some(oldest) => open.tables.remove(&oldest),
                None => break,
            };
        }
        Ok(table_info(&id, info))
    }

    pub fn status_with(&self, table_id: &str) -> Result<TableInfo, String> {
        self.with(table_id, |t| Ok(t.info()))
            .map(|info| table_info(table_id, info))
    }

    pub fn select_sheet_with(&self, table_id: &str, sheet: u32) -> Result<TableInfo, String> {
        let sheet = usize::try_from(sheet).unwrap_or(usize::MAX);
        self.with(table_id, |t| t.select_sheet(sheet).map(|()| t.info()))
            .map(|info| table_info(table_id, info))
    }

    pub fn rows_with(&self, table_id: &str, offset: u64, limit: u32) -> Result<TableRows, String> {
        let limit = limit.min(PAGE_LIMIT) as usize;
        let rows = self.with(table_id, |t| t.rows(offset, limit))?;
        Ok(TableRows { offset, rows })
    }

    pub fn sort_with(
        &self,
        table_id: &str,
        column: Option<u32>,
        descending: bool,
    ) -> Result<TableInfo, String> {
        let column = column.map(|c| usize::try_from(c).unwrap_or(usize::MAX));
        self.with(table_id, |t| t.sort(column, descending).map(|()| t.info()))
            .map(|info| table_info(table_id, info))
    }

    pub fn set_header_with(&self, table_id: &str, header: bool) -> Result<TableInfo, String> {
        self.with(table_id, |t| t.set_header(header).map(|()| t.info()))
            .map(|info| table_info(table_id, info))
    }

    pub fn find_with(
        &self,
        table_id: &str,
        query: &str,
        from: Option<CellRef>,
        backwards: bool,
    ) -> Result<Option<CellRef>, String> {
        let from = from.map(|c| (c.row, usize::try_from(c.column).unwrap_or(usize::MAX)));
        let found = self.with(table_id, |t| t.find(query, from, backwards))?;
        Ok(found.map(|(row, column)| CellRef {
            row,
            column: index(column),
        }))
    }

    pub fn close_with(&self, table_id: &str) {
        self.lock().tables.remove(table_id);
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

#[tauri::command]
pub async fn table_open(app: AppHandle, id: String) -> Result<TableInfo, String> {
    let handle = app.clone();
    blocking(app, move |s| {
        let granted = granted(&handle, &id)?;
        s.open_in(&granted.path, &granted.root)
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
        let id = state.open_in(&path, &root).unwrap().table_id;
        state
            .with(&id, |t| {
                t.wait_counted();
                Ok(())
            })
            .unwrap();
        assert_eq!(state.rows_with(&id, 1_000, 1).unwrap().rows.len(), 1);
        std::fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &path).unwrap();
        assert_eq!(
            state.rows_with(&id, 1_500, 1).err().as_deref(),
            Some(UNREADABLE)
        );
    }
}
