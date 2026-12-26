use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use parquet::basic::{
    Compression, ConvertedType, LogicalType, Repetition, TimeUnit, Type as Physical,
};
use parquet::file::metadata::ColumnChunkMetaData;
use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::file::serialized_reader::ReadOptionsBuilder;
use parquet::record::reader::RowIter;
use parquet::schema::types::Type;

use crate::model::{Column, ColumnType, Row, TableError};

mod guard;
mod value;

use value::Hint;

/// A row iterator over one row group, and the absolute row it yields next.
struct Cursor {
    group: usize,
    next: u64,
    iter: RowIter<'static>,
}

pub(crate) struct ParquetTable {
    path: PathBuf,
    root: Type,
    columns: Vec<Column>,
    hints: Vec<Hint>,
    starts: Vec<u64>,
    rows: u64,
    cursor: Option<Cursor>,
    /// Each row group's column chunks as byte ranges, and whether their pages were checked.
    chunks: Vec<Vec<(u64, u64)>>,
    checked: Vec<bool>,
    /// The file as it was opened; a reread of a changed file is refused.
    stamp: Stamp,
}

#[derive(PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
    footer: u64,
}

impl Stamp {
    fn of(file: &mut File) -> Result<Self, TableError> {
        let metadata = file.metadata().map_err(unreadable)?;
        let len = metadata.len();
        let footer = guard::check_footer(file, len)?;
        Ok(Self {
            len,
            modified: metadata.modified().ok(),
            footer,
        })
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
        Some(LogicalType::Timestamp { unit, .. }) => {
            let hint = match unit {
                TimeUnit::NANOS => Hint::TimestampNanos,
                _ => Hint::Plain,
            };
            return (ColumnType::Date, hint);
        }
        Some(LogicalType::Time { unit, .. }) => {
            let hint = match unit {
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
    pub(crate) fn open(path: &Path) -> Result<Self, TableError> {
        let mut file = File::open(path).map_err(unreadable)?;
        let stamp = Stamp::of(&mut file)?;
        let len = stamp.len;
        let reader = SerializedFileReader::new(file).map_err(unreadable)?;
        let metadata = reader.metadata();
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
        let root = metadata.file_metadata().schema().clone();
        let (columns, hints) = root
            .get_fields()
            .iter()
            .map(|field| {
                let (kind, hint) = kind_of(field);
                let name = field.name().to_string();
                (Column { name, kind }, hint)
            })
            .unzip();
        Ok(Self {
            path: path.to_path_buf(),
            root,
            columns,
            hints,
            starts,
            rows,
            cursor: None,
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
        let mut file = File::open(&self.path).map_err(unreadable)?;
        if Stamp::of(&mut file)? != self.stamp {
            return Err(TableError::Unreadable);
        }
        if !self.checked.get(group).copied().unwrap_or(true) {
            for &(start, size) in &self.chunks[group] {
                guard::check_pages(&mut file, start, size)?;
            }
            self.checked[group] = true;
        }
        let options = ReadOptionsBuilder::new()
            .with_predicate(Box::new(move |_, index| index == group))
            .build();
        let reader = SerializedFileReader::new_with_options(file, options).map_err(unreadable)?;
        let iter = RowIter::from_file_into(Box::new(reader));
        let Some(column) = column else {
            return Ok(iter);
        };
        let field = self
            .root
            .get_fields()
            .get(column)
            .ok_or(TableError::Unreadable)?;
        let projection = Type::group_type_builder(self.root.name())
            .with_fields(vec![field.clone()])
            .build()
            .map_err(unreadable)?;
        iter.project(Some(projection)).map_err(unreadable)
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
