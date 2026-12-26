use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use super::{Budget, Encoding, Records, Source, open_source, pad, sniff_delimiter};
use crate::grant::Grant;
use crate::model::{Column, Row, TableError, columns, looks_like_header};
use crate::{INDEX_EVERY, PAGE_MAX, TYPE_SAMPLE};

const FLUSH_EVERY: u64 = 4096;

#[derive(Default)]
struct IndexState {
    points: Vec<u64>,
    records: u64,
    widest: usize,
    counting: bool,
    failed: Option<TableError>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<IndexState>,
    done: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, IndexState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

pub(crate) struct CsvTable {
    source: Source,
    start: u64,
    delimiter: u8,
    encoding: Encoding,
    header: bool,
    sample: Vec<Row>,
    sample_width: usize,
    shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
}

impl CsvTable {
    pub(crate) fn open(grant: &Grant, tsv_name: bool) -> Result<Self, TableError> {
        let opened = open_source(grant)?;
        let delimiter = sniff_delimiter(&opened.head, tsv_name) as u8;
        let mut records = Records::open(&opened.source, opened.start, delimiter, opened.encoding)?;
        let mut sample = Vec::new();
        let mut budget = Budget::sample();
        while sample.len() <= TYPE_SAMPLE {
            if records.next()?.is_none() || !budget.admits(&records) {
                break;
            }
            sample.push(records.row());
        }
        drop(records);
        let sample_width = sample.iter().map(Vec::len).max().unwrap_or(0);
        pad(&mut sample, sample_width);
        let header = sample.first().is_some_and(|first| looks_like_header(first));
        let table = Self {
            source: opened.source,
            start: opened.start,
            delimiter,
            encoding: opened.encoding,
            header,
            sample,
            sample_width,
            shared: Arc::default(),
            stop: Arc::default(),
        };
        table.start_index();
        Ok(table)
    }

    fn start_index(&self) {
        self.shared.lock().counting = true;
        let job = self.job();
        let spawned = std::thread::Builder::new()
            .name("table-index".into())
            .spawn(move || job.run());
        if spawned.is_err() {
            self.job().run();
        }
    }

    fn job(&self) -> IndexJob {
        IndexJob {
            source: self.source.clone(),
            start: self.start,
            delimiter: self.delimiter,
            encoding: self.encoding,
            shared: self.shared.clone(),
            stop: self.stop.clone(),
        }
    }

    pub(crate) fn delimiter(&self) -> char {
        char::from(self.delimiter)
    }

    pub(crate) fn encoding(&self) -> &'static str {
        self.encoding.name()
    }

    pub(crate) fn header(&self) -> bool {
        self.header
    }

    pub(crate) fn set_header(&mut self, header: bool) {
        self.header = header;
    }

    fn width(&self) -> usize {
        self.sample_width.max(self.shared.lock().widest)
    }

    pub(crate) fn widened(&self) -> bool {
        self.width() > self.sample_width
    }

    /// Whether the count stopped on a record it could not read, so the row total is partial.
    pub(crate) fn stopped(&self) -> bool {
        self.shared.lock().failed.is_some()
    }

    pub(crate) fn columns(&self) -> Vec<Column> {
        let width = self.width();
        if self.header {
            columns(
                width,
                self.sample.first(),
                self.sample.get(1..).unwrap_or_default(),
            )
        } else {
            columns(width, None, &self.sample)
        }
    }

    /// Data rows counted so far, and whether the count is still running.
    pub(crate) fn count(&self) -> (u64, bool) {
        let state = self.shared.lock();
        let skip = u64::from(self.header && state.records > 0);
        (state.records - skip, state.counting)
    }

    pub(crate) fn wait_counted(&self) {
        let mut state = self.shared.lock();
        while state.counting {
            state = self
                .shared
                .done
                .wait(state)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }

    /// Records positioned so the next one read is `record` (the header counts), or `None` past
    /// the end.
    fn records_at(&self, record: u64) -> Result<Option<Records>, TableError> {
        let (position, first) = {
            let state = self.shared.lock();
            if !state.counting && record >= state.records {
                return match &state.failed {
                    Some(error) => Err(error.clone()),
                    None => Ok(None),
                };
            }
            let point = usize::try_from(record / INDEX_EVERY).unwrap_or(usize::MAX);
            match state.points.get(point).or(state.points.last()) {
                Some(&at) => {
                    let found = state
                        .points
                        .get(point)
                        .map_or(state.points.len() - 1, |_| point);
                    (at, found as u64 * INDEX_EVERY)
                }
                None => (self.start, 0),
            }
        };
        let mut records = Records::open(&self.source, position, self.delimiter, self.encoding)?;
        for _ in first..record {
            if records.next()?.is_none() {
                return Ok(None);
            }
        }
        Ok(Some(records))
    }

    fn finish(&self, mut page: Vec<Row>) -> Vec<Row> {
        let widest = page.iter().map(Vec::len).max().unwrap_or(0);
        let width = {
            let mut state = self.shared.lock();
            state.widest = state.widest.max(widest);
            state.widest.max(self.sample_width)
        };
        pad(&mut page, width);
        page
    }

    pub(crate) fn rows(&mut self, offset: u64, limit: usize) -> Result<Vec<Row>, TableError> {
        let limit = limit.min(PAGE_MAX);
        let Some(record) = offset.checked_add(u64::from(self.header)) else {
            return Ok(Vec::new());
        };
        let Some(mut records) = self.records_at(record)? else {
            return Ok(Vec::new());
        };
        let mut page = Vec::with_capacity(limit);
        let mut budget = Budget::page(self.width());
        while page.len() < limit {
            if records.next()?.is_none() || !budget.admits(&records) {
                break;
            }
            page.push(records.row());
        }
        Ok(self.finish(page))
    }

    /// Data rows by index in the order given; a reader moves on when the next index is near.
    pub(crate) fn rows_at(&mut self, indices: &[u64]) -> Result<Vec<Row>, TableError> {
        let header = u64::from(self.header);
        let mut page = Vec::with_capacity(indices.len().min(PAGE_MAX));
        let mut budget = Budget::page(self.width());
        let mut cursor: Option<(u64, Records)> = None;
        for &index in indices.iter().take(PAGE_MAX) {
            let Some(record) = index.checked_add(header) else {
                break;
            };
            let near = cursor
                .as_ref()
                .is_some_and(|(next, _)| *next <= record && record - *next < INDEX_EVERY);
            let mut records = match cursor.take() {
                Some((next, mut records)) if near => {
                    for _ in next..record {
                        if records.next()?.is_none() {
                            return Ok(self.finish(page));
                        }
                    }
                    records
                }
                _ => match self.records_at(record)? {
                    Some(records) => records,
                    None => break,
                },
            };
            if records.next()?.is_none() || !budget.admits(&records) {
                break;
            }
            page.push(records.row());
            cursor = Some((record + 1, records));
        }
        Ok(self.finish(page))
    }

    /// The text of one column for the first `limit` data rows, in file order.
    pub(crate) fn column_values(
        &self,
        column: usize,
        limit: u64,
        each: &mut dyn FnMut(Option<&str>),
    ) -> Result<(), TableError> {
        let mut records = Records::open(&self.source, self.start, self.delimiter, self.encoding)?;
        if self.header && records.next()?.is_none() {
            return Ok(());
        }
        for _ in 0..limit {
            if records.next()?.is_none() {
                break;
            }
            each(records.field(column).as_deref());
        }
        Ok(())
    }
}

impl Drop for CsvTable {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

struct IndexJob {
    source: Source,
    start: u64,
    delimiter: u8,
    encoding: Encoding,
    shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
}

impl IndexJob {
    fn run(self) {
        let result = self.count();
        let mut state = self.shared.lock();
        state.counting = false;
        if let Err(error) = result {
            state.failed = Some(error);
        }
        drop(state);
        self.shared.done.notify_all();
    }

    fn count(&self) -> Result<(), TableError> {
        let mut records = Records::open(&self.source, self.start, self.delimiter, self.encoding)?;
        let mut points = Vec::new();
        let mut widest = 0;
        let mut n: u64 = 0;
        loop {
            let next = records.next();
            let done = !matches!(next, Ok(Some(_)));
            if let Ok(Some(position)) = next {
                if n.is_multiple_of(INDEX_EVERY) {
                    points.push(position);
                }
                widest = widest.max(records.width());
                n += 1;
            }
            if done || n.is_multiple_of(FLUSH_EVERY) {
                let mut state = self.shared.lock();
                state.points.append(&mut points);
                state.records = n;
                state.widest = state.widest.max(widest);
            }
            if done {
                return next.map(|_| ());
            }
            if self.stop.load(Ordering::Relaxed) {
                return Ok(());
            }
        }
    }
}
