use std::cmp::Ordering;

use crate::model::{ColumnType, TableError};

const KEY_MAX_BYTES: usize = 64;

/// One sort key per row: numbers, or text cut to `KEY_MAX_BYTES` in one shared buffer.
pub(crate) enum Keys {
    Numbers(Vec<f64>),
    Texts {
        bytes: Vec<u8>,
        ends: Vec<u32>,
        fold: bool,
    },
}

// Empty cells and text in a number column, told apart by the sign of their NaN.
const EMPTY: f64 = -f64::NAN;
const NOT_A_NUMBER: f64 = f64::NAN;

fn rank(key: f64) -> u8 {
    match (key.is_nan(), key.is_sign_negative()) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 2,
    }
}

fn cut(text: &str) -> &str {
    let mut end = text.len().min(KEY_MAX_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

impl Keys {
    pub(crate) fn new(kind: ColumnType, rows: u64) -> Self {
        let rows = usize::try_from(rows).unwrap_or(0);
        match kind {
            ColumnType::Number => Self::Numbers(Vec::with_capacity(rows)),
            _ => Self::Texts {
                bytes: Vec::new(),
                ends: Vec::with_capacity(rows),
                fold: kind != ColumnType::Date,
            },
        }
    }

    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Numbers(keys) => keys.len(),
            Self::Texts { ends, .. } => ends.len(),
        }
    }

    pub(crate) fn push(&mut self, value: Option<&str>) -> Result<(), TableError> {
        let value = value.filter(|v| !v.is_empty());
        match self {
            Self::Numbers(keys) => keys.push(match value {
                None => EMPTY,
                Some(text) => match text.trim().parse::<f64>() {
                    Ok(number) if !number.is_nan() => number,
                    _ => NOT_A_NUMBER,
                },
            }),
            Self::Texts { bytes, ends, fold } => {
                let key = cut(value.unwrap_or_default()).as_bytes();
                if *fold {
                    bytes.extend(key.iter().map(u8::to_ascii_lowercase));
                } else {
                    bytes.extend_from_slice(key);
                }
                let end = u32::try_from(bytes.len()).map_err(|_| TableError::TooManyToSort)?;
                ends.push(end);
            }
        }
        Ok(())
    }

    /// Row numbers in key order; empty keys last in both directions and ties in file order.
    pub(crate) fn order(&self, descending: bool) -> Vec<u32> {
        let mut rows: Vec<u32> = (0..self.len())
            .filter_map(|i| u32::try_from(i).ok())
            .collect();
        let direct = |ordering: Ordering| {
            if descending {
                ordering.reverse()
            } else {
                ordering
            }
        };
        match self {
            Self::Numbers(keys) => rows.sort_by(|&a, &b| {
                let (a, b) = (keys[a as usize], keys[b as usize]);
                match (rank(a), rank(b)) {
                    (0, 0) => direct(a.partial_cmp(&b).unwrap_or(Ordering::Equal)),
                    (ra, rb) => ra.cmp(&rb),
                }
            }),
            Self::Texts { bytes, ends, .. } => {
                let key = |row: u32| {
                    let row = row as usize;
                    let start = row.checked_sub(1).map_or(0, |prev| ends[prev] as usize);
                    &bytes[start..ends[row] as usize]
                };
                rows.sort_by(|&a, &b| {
                    let (a, b) = (key(a), key(b));
                    match (a.is_empty(), b.is_empty()) {
                        (false, false) => direct(a.cmp(b)),
                        (ea, eb) => ea.cmp(&eb),
                    }
                });
            }
        }
        rows
    }
}
