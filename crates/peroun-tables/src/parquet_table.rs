use std::fs::File;
use std::sync::Arc;
use std::time::SystemTime;

use parquet::basic::{
    Compression, ConvertedType, LogicalType, Repetition, TimeUnit, Type as Physical,
};
use parquet::file::metadata::page_index::RowGroupPageIndex;
use parquet::file::metadata::{ColumnChunkMetaData, ParquetMetaData, ParquetMetaDataReader};
use parquet::file::properties::{ReaderProperties, ReaderPropertiesPtr};
use parquet::file::reader::{FileReader, RowGroupReader};
use parquet::file::serialized_reader::SerializedRowGroupReader;
use parquet::record::reader::RowIter;
use parquet::schema::types::{ColumnDescriptor, Type};

use crate::grant::Grant;
use crate::model::{Column, ColumnType, FILE_TOO_LARGE, Row, TableError};

mod delta;
mod guard;
mod inflate;
mod positional;
mod value;

use positional::Positional;

use value::Hint;

/// The values the repeated columns of one row group may hold in all: the record reader builds
/// a whole row at once over every column, and one row may hold every value of the group.
const REPEATED_VALUES_MAX: u64 = 1 << 22;
/// The decoded pages one row group may hold at once, one data page and one dictionary a column.
const GROUP_MAX_BYTES: u64 = 256 * 1024 * 1024;

/// A row iterator over one row group, and the absolute row it yields next.
struct Cursor {
    group: usize,
    next: u64,
    iter: RowIter<'static>,
}

pub(crate) struct ParquetTable {
    /// The file opened once; every row group is read through it.
    file: Arc<File>,
    columns: Vec<Column>,
    hints: Vec<Hint>,
    starts: Vec<u64>,
    rows: u64,
    cursor: Option<Cursor>,
    /// The metadata decoded at open from the footer that was checked; never decoded again.
    metadata: Arc<ParquetMetaData>,
    /// Each row group's column chunks as byte ranges, and whether their pages were checked.
    chunks: Vec<Vec<(u64, u64)>>,
    checked: Vec<bool>,
    /// The file as it was opened; a read after it changed in place is refused.
    stamp: Stamp,
}

#[derive(PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
}

impl Stamp {
    fn of(file: &File) -> Result<Self, TableError> {
        let metadata = file.metadata().map_err(unreadable)?;
        Ok(Self {
            len: metadata.len(),
            modified: metadata.modified().ok(),
        })
    }
}

/// One row group of the file, read with the metadata decoded at open.
struct GroupReader {
    file: Arc<Positional>,
    metadata: ParquetMetaData,
    props: ReaderPropertiesPtr,
}

impl FileReader for GroupReader {
    fn metadata(&self) -> &ParquetMetaData {
        &self.metadata
    }

    fn num_row_groups(&self) -> usize {
        self.metadata.num_row_groups()
    }

    fn get_row_group(&self, i: usize) -> parquet::errors::Result<Box<dyn RowGroupReader + '_>> {
        let group = self.metadata.row_groups().get(i).ok_or_else(|| {
            parquet::errors::ParquetError::General("no such row group".to_string())
        })?;
        let file = Arc::clone(&self.file);
        let props = Arc::clone(&self.props);
        Ok(Box::new(SerializedRowGroupReader::new(
            file,
            group,
            RowGroupPageIndex::new(i, None),
            props,
        )?))
    }

    fn get_row_iter(&self, projection: Option<Type>) -> parquet::errors::Result<RowIter<'_>> {
        RowIter::from_file(projection, self)
    }
}

fn unreadable<E>(_: E) -> TableError {
    TableError::Unreadable
}

fn built_in(codec: Compression) -> bool {
    matches!(
        codec,
        Compression::UNCOMPRESSED
            | Compression::SNAPPY
            | Compression::GZIP(_)
            | Compression::LZ4
            | Compression::LZ4_RAW
            | Compression::ZSTD(_)
    )
}

fn kind_of(field: &Type) -> (ColumnType, Hint) {
    let info = field.get_basic_info();
    if field.is_group() || (info.has_repetition() && info.repetition() == Repetition::REPEATED) {
        return (ColumnType::Mixed, Hint::Plain);
    }
    let plain = |kind| (kind, Hint::Plain);
    match info.logical_type_ref() {
        Some(LogicalType::Decimal { .. } | LogicalType::Integer { .. } | LogicalType::Float16) => {
            return plain(ColumnType::Number);
        }
        Some(LogicalType::Date) => return plain(ColumnType::Date),
        Some(LogicalType::Timestamp(t)) => {
            let hint = match t.unit {
                TimeUnit::NANOS => Hint::TimestampNanos,
                _ => Hint::Plain,
            };
            return (ColumnType::Date, hint);
        }
        Some(LogicalType::Time(t)) => {
            let hint = match t.unit {
                TimeUnit::NANOS => Hint::TimeNanos,
                _ => Hint::Plain,
            };
            return (ColumnType::Text, hint);
        }
        Some(_) => return plain(ColumnType::Text),
        None => {}
    }
    plain(match info.converted_type() {
        ConvertedType::DATE | ConvertedType::TIMESTAMP_MILLIS | ConvertedType::TIMESTAMP_MICROS => {
            ColumnType::Date
        }
        ConvertedType::TIME_MILLIS | ConvertedType::TIME_MICROS | ConvertedType::INTERVAL => {
            ColumnType::Text
        }
        ConvertedType::NONE
        | ConvertedType::UTF8
        | ConvertedType::ENUM
        | ConvertedType::JSON
        | ConvertedType::BSON => match field.get_physical_type() {
            Physical::BOOLEAN => ColumnType::Bool,
            Physical::INT32 | Physical::INT64 | Physical::FLOAT | Physical::DOUBLE => {
                ColumnType::Number
            }
            Physical::INT96 => ColumnType::Date,
            Physical::BYTE_ARRAY | Physical::FIXED_LEN_BYTE_ARRAY => ColumnType::Text,
        },
        _ => ColumnType::Number,
    })
}

/// How the column's values lie in its dictionary page.
fn entry_of(column: &ColumnDescriptor) -> guard::Entry {
    let width = match column.physical_type() {
        Physical::BYTE_ARRAY => return guard::Entry::Bytes,
        Physical::BOOLEAN => 1,
        Physical::INT32 | Physical::FLOAT => 4,
        Physical::INT64 | Physical::DOUBLE => 8,
        Physical::INT96 => 12,
        Physical::FIXED_LEN_BYTE_ARRAY => u64::try_from(column.type_length()).unwrap_or(0),
    };
    guard::Entry::Fixed(width)
}

/// A column chunk's bytes, refused when they fall outside the file.
fn chunk_range(chunk: &ColumnChunkMetaData, len: u64) -> Result<(u64, u64), TableError> {
    let start = chunk
        .dictionary_page_offset()
        .unwrap_or(chunk.data_page_offset());
    let start = u64::try_from(start).map_err(unreadable)?;
    let size = u64::try_from(chunk.compressed_size()).map_err(unreadable)?;
    match start.checked_add(size) {
        Some(end) if end <= len => Ok((start, size)),
        _ => Err(TableError::Unreadable),
    }
}

impl ParquetTable {
    pub(crate) fn open(grant: &Grant) -> Result<Self, TableError> {
        let mut file = grant.open()?;
        let stamp = Stamp::of(&file)?;
        let len = stamp.len;
        let footer = guard::check_footer(&mut file, len)?;
        let metadata = ParquetMetaDataReader::decode_metadata(&footer.bytes).map_err(unreadable)?;
        let groups = metadata.row_groups();
        if groups
            .iter()
            .flat_map(|group| group.columns())
            .any(|chunk| !built_in(chunk.compression()))
        {
            return Err(TableError::UnsupportedCodec);
        }
        let chunks = groups
            .iter()
            .map(|group| {
                group
                    .columns()
                    .iter()
                    .map(|c| chunk_range(c, len))
                    .collect()
            })
            .collect::<Result<Vec<Vec<_>>, _>>()?;
        let mut starts = Vec::with_capacity(groups.len());
        let mut rows = 0_u64;
        for group in groups {
            starts.push(rows);
            rows = rows.saturating_add(u64::try_from(group.num_rows()).unwrap_or(0));
        }
        let (columns, hints) = metadata
            .file_metadata()
            .schema()
            .get_fields()
            .iter()
            .map(|field| {
                let (kind, hint) = kind_of(field);
                let name = field.name().to_string();
                (Column { name, kind }, hint)
            })
            .unzip();
        Ok(Self {
            file: Arc::new(file),
            columns,
            hints,
            starts,
            rows,
            cursor: None,
            metadata: Arc::new(metadata),
            checked: vec![false; chunks.len()],
            chunks,
            stamp,
        })
    }

    pub(crate) fn columns(&self) -> Vec<Column> {
        self.columns.clone()
    }

    pub(crate) fn row_count(&self) -> u64 {
        self.rows
    }

    /// Each row group's file rows.
    pub(crate) fn groups(&self) -> Vec<std::ops::Range<u64>> {
        let ends = self.starts.iter().skip(1).copied().chain([self.rows]);
        self.starts.iter().zip(ends).map(|(&s, e)| s..e).collect()
    }

    /// A row iterator over one row group, optionally projected to one top-level column.
    fn iter(
        &mut self,
        group: usize,
        column: Option<usize>,
    ) -> Result<RowIter<'static>, TableError> {
        if Stamp::of(&self.file)? != self.stamp {
            return Err(TableError::Unreadable);
        }
        let row_group = self
            .metadata
            .row_groups()
            .get(group)
            .ok_or(TableError::Unreadable)?
            .clone();
        let file_metadata = self.metadata.file_metadata().clone();
        let reader = GroupReader {
            file: Arc::new(Positional::new(Arc::clone(&self.file), self.stamp.len)),
            metadata: ParquetMetaData::new(file_metadata, vec![row_group]),
            // Without the fallback to an LZ4 frame, which is read to its end whatever the page
            // declares.
            props: Arc::new(
                ReaderProperties::builder()
                    .set_backward_compatible_lz4(false)
                    .build(),
            ),
        };
        if !self.checked.get(group).copied().unwrap_or(true) {
            self.check_group(group, &reader)?;
            self.checked[group] = true;
        }
        let iter = RowIter::from_file_into(Box::new(reader));
        let Some(column) = column else {
            return Ok(iter);
        };
        let root = self.metadata.file_metadata().schema();
        let field = root
            .get_fields()
            .get(column)
            .ok_or(TableError::Unreadable)?;
        let projection = Type::group_type_builder(root.name())
            .with_fields(vec![field.clone()])
            .build()
            .map_err(unreadable)?;
        iter.project(Some(projection)).map_err(unreadable)
    }

    /// The page checks of one row group, before its first read.
    fn check_group(&self, group: usize, reader: &GroupReader) -> Result<(), TableError> {
        let mut file = self.file.as_ref();
        let mut delta = Vec::new();
        let (mut held, mut repeated) = (0_u64, 0_u64);
        let columns = reader.metadata.row_group(0).columns();
        for (&(start, size), chunk) in self.chunks[group].iter().zip(columns) {
            let entry = entry_of(chunk.column_descr());
            let pages = guard::check_pages(&mut file, start, size, chunk.compression(), entry)?;
            if chunk.column_descr().max_rep_level() > 0 {
                repeated = repeated.saturating_add(pages.values);
            }
            held = held
                .saturating_add(pages.largest)
                .saturating_add(pages.dictionary);
            if repeated > REPEATED_VALUES_MAX || held > GROUP_MAX_BYTES {
                return Err(TableError::TooLarge(FILE_TOO_LARGE));
            }
            delta.push(pages.decode);
        }
        if !delta.contains(&true) {
            return Ok(());
        }
        let row_group = reader.get_row_group(0).map_err(unreadable)?;
        for (column, _) in delta.iter().enumerate().filter(|(_, delta)| **delta) {
            let mut pages = row_group
                .get_column_page_reader(column)
                .map_err(unreadable)?;
            let descriptor = row_group.metadata().column(column).column_descr();
            delta::check_chunk(pages.as_mut(), descriptor)?;
        }
        Ok(())
    }

    fn group_of(&self, index: u64) -> usize {
        self.starts
            .partition_point(|&start| start <= index)
            .saturating_sub(1)
    }

    fn convert(&self, row: &parquet::record::Row) -> Row {
        let mut out: Row = row
            .get_column_iter()
            .zip(&self.hints)
            .map(|((_, field), hint)| value::text(field, *hint))
            .collect();
        out.resize(self.columns.len(), None);
        out
    }

    /// The row at `index`, reusing the open row-group iterator when it has not passed it.
    fn read(&mut self, index: u64) -> Result<Option<Row>, TableError> {
        if index >= self.rows {
            return Ok(None);
        }
        let group = self.group_of(index);
        let reusable = self
            .cursor
            .as_ref()
            .is_some_and(|cursor| cursor.group == group && cursor.next <= index);
        let mut cursor = match self.cursor.take() {
            Some(cursor) if reusable => cursor,
            _ => Cursor {
                group,
                next: self.starts[group],
                iter: self.iter(group, None)?,
            },
        };
        loop {
            match cursor.iter.next() {
                Some(Ok(row)) if cursor.next == index => {
                    cursor.next += 1;
                    let row = self.convert(&row);
                    self.cursor = Some(cursor);
                    return Ok(Some(row));
                }
                Some(Ok(_)) => cursor.next += 1,
                Some(Err(_)) => return Err(TableError::Unreadable),
                None => return Ok(None),
            }
        }
    }

    pub(crate) fn rows(&mut self, offset: u64, limit: usize) -> Result<Vec<Row>, TableError> {
        let end = self.rows.min(offset.saturating_add(limit as u64));
        let indices: Vec<u64> = (offset..end).collect();
        self.rows_at(&indices)
    }

    /// Rows by file index in the order given, read in file order so each row group is read once.
    pub(crate) fn rows_at(&mut self, indices: &[u64]) -> Result<Vec<Row>, TableError> {
        let mut order: Vec<usize> = (0..indices.len()).collect();
        order.sort_by_key(|&at| indices[at]);
        let mut found: Vec<Option<Row>> = vec![None; indices.len()];
        for at in order {
            found[at] = self.read(indices[at])?;
        }
        Ok(found.into_iter().map_while(|row| row).collect())
    }

    pub(crate) fn column_values(
        &mut self,
        column: usize,
        limit: u64,
        each: &mut dyn FnMut(Option<&str>),
    ) -> Result<(), TableError> {
        let hint = self.hints.get(column).copied().unwrap_or(Hint::Plain);
        let mut seen = 0_u64;
        for group in 0..self.starts.len() {
            for row in self.iter(group, Some(column))? {
                if seen >= limit {
                    return Ok(());
                }
                let row = row.map_err(unreadable)?;
                let text = row
                    .get_column_iter()
                    .next()
                    .and_then(|(_, field)| value::text(field, hint));
                each(text.as_deref());
                seen += 1;
            }
        }
        Ok(())
    }
}
