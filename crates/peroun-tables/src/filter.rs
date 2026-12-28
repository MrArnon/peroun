use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::find::fold;
use crate::sort::Keys;
use crate::{
    Column, ColumnCondition, ColumnType, FILTER_REFUSED, FILTER_TOO_MANY, FILTER_VALUE_MAX,
    FILTERS_MAX, FilterOp, PAGE_MAX, Reader, TableError, TableFilter, lock,
};

const REFUSED: TableError = TableError::TooLarge(FILTER_REFUSED);
/// How long a pass waits for a count still running to reach more rows.
const COUNT_WAIT: Duration = Duration::from_millis(5);

enum Test {
    Text(FilterOp, String),
    /// Bounds of a number or date condition; `None` where the value is not one, so nothing
    /// matches.
    Number(FilterOp, Option<(f64, f64)>),
    Date(FilterOp, Option<([u8; 10], [u8; 10])>),
}

struct Condition {
    column: usize,
    test: Test,
}

/// A checked filter, its texts folded once.
pub(crate) struct Matcher {
    any: Option<String>,
    conditions: Vec<Condition>,
    scratch: String,
}

fn number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|n| !n.is_nan())
}

/// The `YYYY-MM-DD` at the start of `text`.
fn date(text: &str) -> Option<[u8; 10]> {
    let b = text.as_bytes().get(..10)?;
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    let shaped = digits(0..4) && b[4] == b'-' && digits(5..7) && b[7] == b'-' && digits(8..10);
    shaped.then(|| b.try_into().ok()).flatten()
}

fn folded(text: &str) -> String {
    let mut out = String::new();
    fold(text, &mut out);
    out
}

fn bounds<T: Copy + PartialOrd>(
    op: FilterOp,
    value: Option<T>,
    value2: Option<T>,
) -> Option<(T, T)> {
    let a = value?;
    if op != FilterOp::Between {
        return Some((a, a));
    }
    let b = value2?;
    Some(if b < a { (b, a) } else { (a, b) })
}

fn condition(c: &ColumnCondition, columns: &[Column]) -> Result<Condition, TableError> {
    let kind = columns.get(c.column).ok_or(REFUSED)?.kind;
    let long = |v: &Option<String>| v.as_ref().is_some_and(|v| v.len() > FILTER_VALUE_MAX);
    if long(&c.value) || long(&c.value2) {
        return Err(REFUSED);
    }
    use FilterOp::*;
    let value = c.value.as_deref();
    let test = match c.op {
        Empty | NotEmpty if c.value.is_some() || c.value2.is_some() => return Err(REFUSED),
        Between if c.value2.is_none() => return Err(REFUSED),
        Contains | NotContains | Equals | NotEquals | StartsWith | Empty | NotEmpty => {
            Test::Text(c.op, folded(value.unwrap_or_default()))
        }
        Eq | Ne | Lt | Le | Gt | Ge | Between => {
            let value2 = c.value2.as_deref();
            match kind {
                ColumnType::Number => Test::Number(
                    c.op,
                    bounds(c.op, value.and_then(number), value2.and_then(number)),
                ),
                ColumnType::Date => Test::Date(
                    c.op,
                    bounds(c.op, value.and_then(day), value2.and_then(day)),
                ),
                ColumnType::Text | ColumnType::Bool | ColumnType::Mixed => return Err(REFUSED),
            }
        }
    };
    Ok(Condition {
        column: c.column,
        test,
    })
}

fn day(value: &str) -> Option<[u8; 10]> {
    let value = value.trim();
    (value.len() == 10).then(|| date(value)).flatten()
}

impl Matcher {
    /// The checked filter, or `None` for one that keeps every row.
    pub(crate) fn new(
        filter: &TableFilter,
        columns: &[Column],
    ) -> Result<Option<Self>, TableError> {
        if filter.columns.len() > FILTERS_MAX {
            return Err(REFUSED);
        }
        if filter
            .any
            .as_ref()
            .is_some_and(|a| a.len() > FILTER_VALUE_MAX)
        {
            return Err(REFUSED);
        }
        let conditions = filter
            .columns
            .iter()
            .map(|c| condition(c, columns))
            .collect::<Result<Vec<_>, _>>()?;
        let any = filter.any.as_deref().filter(|a| !a.is_empty()).map(folded);
        if any.is_none() && conditions.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self {
            any,
            conditions,
            scratch: String::new(),
        }))
    }

    pub(crate) fn matches(&mut self, row: &[Option<String>]) -> bool {
        let Self {
            any,
            conditions,
            scratch,
        } = self;
        let cell = |column: usize| row.get(column).and_then(Option::as_deref).unwrap_or("");
        for c in conditions.iter() {
            let text = cell(c.column);
            let hit = match &c.test {
                Test::Text(op, needle) => {
                    fold(text, scratch);
                    match op {
                        FilterOp::Contains => scratch.contains(needle.as_str()),
                        FilterOp::NotContains => !scratch.contains(needle.as_str()),
                        FilterOp::Equals => scratch == needle,
                        FilterOp::NotEquals => scratch != needle,
                        FilterOp::StartsWith => scratch.starts_with(needle.as_str()),
                        FilterOp::Empty => text.is_empty(),
                        _ => !text.is_empty(),
                    }
                }
                Test::Number(op, bounds) => compare(*op, number(text).zip(*bounds)),
                Test::Date(op, bounds) => compare(*op, date(text).zip(*bounds)),
            };
            if !hit {
                return false;
            }
        }
        let Some(needle) = any else { return true };
        row.iter().flatten().any(|text| {
            fold(text, scratch);
            scratch.contains(needle.as_str())
        })
    }
}

fn compare<T: PartialOrd>(op: FilterOp, cell: Option<(T, (T, T))>) -> bool {
    let Some((cell, (low, high))) = cell else {
        return false;
    };
    match op {
        FilterOp::Eq => cell == low,
        FilterOp::Ne => cell != low,
        FilterOp::Lt => cell < low,
        FilterOp::Le => cell <= low,
        FilterOp::Gt => cell > low,
        FilterOp::Ge => cell >= low,
        _ => low <= cell && cell <= high,
    }
}

/// The rows a filter keeps so far, in file order until a sort reorders them at the end.
#[derive(Default)]
pub(crate) struct Found {
    pub(crate) rows: Vec<u64>,
    pub(crate) done: bool,
    pub(crate) sorted: bool,
    pub(crate) failed: Option<TableError>,
    /// `shown`, kept once the pass has ended.
    pub(crate) shown: Option<Arc<[u32]>>,
}

impl Found {
    /// The shown row of each file row up to the last one kept; `u32::MAX` for rows left out.
    pub(crate) fn shown(&mut self) -> Arc<[u32]> {
        if let Some(shown) = &self.shown {
            return shown.clone();
        }
        let shown: Arc<[u32]> = self.build_shown().into();
        if self.done {
            self.shown = Some(shown.clone());
        }
        shown
    }

    fn build_shown(&self) -> Vec<u32> {
        let index = |row: u64| usize::try_from(row).unwrap_or(usize::MAX);
        let len = self
            .rows
            .iter()
            .max()
            .map_or(0, |&row| index(row).saturating_add(1));
        let mut shown = vec![u32::MAX; len];
        for (at, &row) in self.rows.iter().enumerate() {
            if let (Some(slot), Ok(at)) = (shown.get_mut(index(row)), u32::try_from(at)) {
                *slot = at;
            }
        }
        shown
    }
}

/// How a pass orders what it found: the column, its type and the direction.
pub(crate) type SortBy = (usize, ColumnType, bool);

/// A filter's pass over the table, on a worker thread unless `inline` or none can start.
pub(crate) struct Pass {
    pub(crate) filter: TableFilter,
    pub(crate) max_rows: u64,
    found: Arc<Mutex<Found>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Pass {
    pub(crate) fn start(
        reader: &Arc<Mutex<Reader>>,
        filter: TableFilter,
        matcher: Matcher,
        sort: Option<SortBy>,
        max_rows: u64,
        inline: bool,
    ) -> Self {
        let found = Arc::new(Mutex::new(Found::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let job = Job {
            reader: reader.clone(),
            matcher,
            found: found.clone(),
            stop: stop.clone(),
            sort,
            max_rows,
        };
        let worker = if inline {
            job.run();
            None
        } else {
            spawn(job)
        };
        Self {
            filter,
            max_rows,
            found,
            stop,
            worker,
        }
    }

    pub(crate) fn found(&self) -> MutexGuard<'_, Found> {
        lock(&self.found)
    }

    /// The file's row numbers of the shown rows from `offset`.
    pub(crate) fn slice(&self, offset: u64, limit: usize) -> Vec<u64> {
        let found = self.found();
        let len = found.rows.len();
        let start = usize::try_from(offset).unwrap_or(len).min(len);
        let end = start.saturating_add(limit).min(len);
        found.rows[start..end].to_vec()
    }

    /// Stops the pass and waits for it to end.
    pub(crate) fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Runs `job` on a worker thread, or here when the thread cannot start.
fn spawn(job: Job) -> Option<JoinHandle<()>> {
    let slot = Arc::new(Mutex::new(Some(job)));
    let theirs = slot.clone();
    let spawned = std::thread::Builder::new()
        .name("table-filter".into())
        .spawn(move || {
            let job = lock(&theirs).take();
            if let Some(job) = job {
                job.run();
            }
        });
    match spawned {
        Ok(worker) => Some(worker),
        Err(_) => {
            let job = lock(&slot).take();
            if let Some(job) = job {
                job.run();
            }
            None
        }
    }
}

struct Job {
    reader: Arc<Mutex<Reader>>,
    matcher: Matcher,
    found: Arc<Mutex<Found>>,
    stop: Arc<AtomicBool>,
    sort: Option<SortBy>,
    max_rows: u64,
}

impl Job {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn run(mut self) {
        let result = self.scan().and_then(|()| self.order());
        if self.stopped() {
            return;
        }
        let mut found = lock(&self.found);
        found.failed = result.err();
        found.done = true;
    }

    /// Reads the rows counted so far, page by page, and waits while a count goes on.
    fn scan(&mut self) -> Result<(), TableError> {
        let mut row = 0_u64;
        while !self.stopped() {
            let (count, counting) = lock(&self.reader).count();
            if count > self.max_rows {
                return Err(TableError::TooLarge(FILTER_TOO_MANY));
            }
            if row >= count {
                if !counting {
                    break;
                }
                std::thread::sleep(COUNT_WAIT);
                continue;
            }
            let want = usize::try_from(count - row).map_or(PAGE_MAX, |n| n.min(PAGE_MAX));
            let page = lock(&self.reader).rows(row, want)?;
            if page.is_empty() {
                break;
            }
            let mut hits = Vec::new();
            for (at, cells) in (row..).zip(&page) {
                if self.matcher.matches(cells) {
                    hits.push(at);
                }
            }
            row += page.len() as u64;
            lock(&self.found).rows.extend(hits);
        }
        Ok(())
    }

    fn order(&self) -> Result<(), TableError> {
        let Some(sort) = self.sort else {
            return Ok(());
        };
        let mut rows = lock(&self.found).rows.clone();
        if sort_rows(&self.reader, &mut rows, sort, &self.stop)? {
            let mut found = lock(&self.found);
            found.rows = rows;
            found.sorted = true;
        }
        Ok(())
    }
}

/// Orders `rows` by one column, reading that column only for them; false when stopped first.
pub(crate) fn sort_rows(
    reader: &Mutex<Reader>,
    rows: &mut Vec<u64>,
    (column, kind, descending): SortBy,
    stop: &AtomicBool,
) -> Result<bool, TableError> {
    rows.sort_unstable();
    let mut keys = Keys::new(kind, rows.len() as u64);
    let mut at = 0;
    while at < rows.len() {
        if stop.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let end = at.saturating_add(PAGE_MAX).min(rows.len());
        let page = lock(reader).rows_at(&rows[at..end])?;
        if page.is_empty() {
            break;
        }
        for cells in &page {
            keys.push(cells.get(column).and_then(Option::as_deref))?;
        }
        at += page.len();
    }
    while keys.len() < rows.len() {
        keys.push(None)?;
    }
    *rows = keys
        .order(descending)
        .into_iter()
        .map(|i| rows[i as usize])
        .collect();
    Ok(true)
}
