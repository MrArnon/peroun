//! The delta byte-array decoders fill a vector to a count read from the page body before they
//! decode it, so each count is held to the page's values and to `VALUES_MAX` first. A delta
//! binary-packed run is held to the page's values too, and a v1 page's levels to its bytes: the
//! reader slices bit-packed levels by the page's count.

use parquet::basic::Encoding;
use parquet::column::page::{Page, PageReader};
use parquet::schema::types::ColumnDescriptor;

use crate::model::TableError;

const VALUES_MAX: u64 = 1 << 22;

/// Checks the levels of every v1 data page and the runs of every delta-encoded one.
pub(crate) fn check_chunk(
    pages: &mut dyn PageReader,
    column: &ColumnDescriptor,
) -> Result<(), TableError> {
    while let Some(page) = pages.get_next_page().map_err(|_| TableError::Unreadable)? {
        let (buf, values, encoding, start) = match &page {
            Page::DataPage {
                buf,
                num_values,
                encoding,
                def_level_encoding,
                rep_level_encoding,
                ..
            } => {
                let levels = [
                    (column.max_rep_level(), *rep_level_encoding),
                    (column.max_def_level(), *def_level_encoding),
                ];
                let start = v1_values(buf, *num_values, levels)?;
                if !delta(*encoding) {
                    continue;
                }
                (buf, *num_values, *encoding, start)
            }
            Page::DataPageV2 {
                buf,
                num_values,
                encoding,
                def_levels_byte_len,
                rep_levels_byte_len,
                ..
            } if delta(*encoding) => {
                let start = u64::from(*def_levels_byte_len) + u64::from(*rep_levels_byte_len);
                let start = usize::try_from(start).map_err(|_| TableError::Unreadable)?;
                (buf, *num_values, *encoding, start)
            }
            _ => continue,
        };
        let body = buf.get(start..).ok_or(TableError::Unreadable)?;
        let most = u64::from(values).min(VALUES_MAX);
        let lengths = lengths_end(body, most)?;
        if encoding == Encoding::DELTA_BYTE_ARRAY {
            lengths_end(&body[lengths..], most)?;
        }
    }
    Ok(())
}

fn delta(encoding: Encoding) -> bool {
    matches!(
        encoding,
        Encoding::DELTA_BINARY_PACKED
            | Encoding::DELTA_LENGTH_BYTE_ARRAY
            | Encoding::DELTA_BYTE_ARRAY
    )
}

/// Where the values start in a v1 page: after the repetition and then the definition levels.
#[allow(deprecated)]
fn v1_values(buf: &[u8], values: u32, levels: [(i16, Encoding); 2]) -> Result<usize, TableError> {
    let mut at = 0_usize;
    for (max, encoding) in levels.into_iter().filter(|&(max, _)| max > 0) {
        let rest = buf.get(at..).ok_or(TableError::Unreadable)?;
        let len = match encoding {
            Encoding::RLE => {
                let size = rest.get(..4).ok_or(TableError::Unreadable)?;
                let size = i32::from_le_bytes([size[0], size[1], size[2], size[3]]);
                usize::try_from(size)
                    .ok()
                    .and_then(|size| size.checked_add(4))
                    .ok_or(TableError::Unreadable)?
            }
            Encoding::BIT_PACKED => {
                let bits = 64 - u64::from(max.unsigned_abs()).leading_zeros() as usize;
                (values as usize).saturating_mul(bits).div_ceil(8)
            }
            _ => return Err(TableError::Unreadable),
        };
        if len > rest.len() {
            return Err(TableError::Unreadable);
        }
        at += len;
    }
    Ok(at)
}

fn varint(body: &[u8], at: &mut usize) -> Result<u64, TableError> {
    let mut value = 0_u64;
    for shift in (0..64).step_by(7) {
        let byte = *body.get(*at).ok_or(TableError::Unreadable)?;
        *at += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(TableError::Unreadable)
}

/// Walks one delta-encoded run of lengths as the reader lays it out, refusing more than `most`
/// values; answers where the run ends, as the reader finds it.
fn lengths_end(body: &[u8], most: u64) -> Result<usize, TableError> {
    let mut at = 0;
    let block = varint(body, &mut at)?;
    let minis = varint(body, &mut at)?;
    let total = varint(body, &mut at)?;
    varint(body, &mut at)?;
    let sane = block > 0
        && minis > 0
        && block.is_multiple_of(128)
        && block.is_multiple_of(minis)
        && (block / minis).is_multiple_of(32);
    if !sane || total > most {
        return Err(TableError::Unreadable);
    }
    let per_mini = block / minis;
    let minis = usize::try_from(minis).map_err(|_| TableError::Unreadable)?;
    let mut left = total.saturating_sub(1);
    while left > 0 {
        varint(body, &mut at)?;
        let end = at.checked_add(minis).ok_or(TableError::Unreadable)?;
        let widths = body.get(at..end).ok_or(TableError::Unreadable)?;
        at = end;
        for &width in widths {
            let width = if left == 0 { 0 } else { u64::from(width) };
            left = left.saturating_sub(per_mini);
            let bytes = width
                .checked_mul(per_mini)
                .and_then(|bits| usize::try_from(bits / 8).ok())
                .ok_or(TableError::Unreadable)?;
            at = at.checked_add(bytes).ok_or(TableError::Unreadable)?;
        }
    }
    if at > body.len() {
        return Err(TableError::Unreadable);
    }
    Ok(at)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use parquet::basic::Type as Physical;
    use parquet::column::page::PageMetadata;
    use parquet::schema::types::{ColumnPath, Type};

    use super::*;

    fn varint(mut value: u64, out: &mut Vec<u8>) {
        while value >= 0x80 {
            out.push((value as u8) | 0x80);
            value >>= 7;
        }
        out.push(value as u8);
    }

    /// A run of `total` values in one block of 128 in four mini blocks, the first 3 bits wide.
    fn run(total: u64) -> Vec<u8> {
        let mut out = vec![0x80, 0x01, 0x04];
        varint(total, &mut out);
        out.push(0x00);
        if total > 1 {
            out.extend([0x00, 3, 9, 9, 9]);
            out.extend([0xAA; 12]);
        }
        out
    }

    #[test]
    fn a_run_ends_where_the_reader_finds_its_end() {
        assert_eq!(lengths_end(&run(1), 3), Ok(5));
        assert_eq!(lengths_end(&run(3), 3), Ok(22));
        let mut longer = run(3);
        longer.extend([1, 2, 3]);
        assert_eq!(lengths_end(&longer, 3), Ok(22));
    }

    #[test]
    fn a_run_past_its_count_or_its_bytes_is_refused() {
        assert_eq!(lengths_end(&run(4), 3), Err(TableError::Unreadable));
        let short = &run(3)[..21];
        assert_eq!(lengths_end(short, 3), Err(TableError::Unreadable));
        for header in [
            [0x00, 0x04, 0x03, 0x00],
            [0x40, 0x04, 0x03, 0x00],
            [0x80, 0x01, 0x00, 0x03],
            [0x80, 0x01, 0x08, 0x03],
        ] {
            assert_eq!(lengths_end(&header, 3), Err(TableError::Unreadable));
        }
    }

    #[test]
    fn a_mini_block_too_wide_to_address_is_refused() {
        let mut out = Vec::new();
        varint(1 << 62, &mut out);
        out.extend([0x01, 0x03, 0x00, 0x00, 0xFF]);
        assert_eq!(lengths_end(&out, 3), Err(TableError::Unreadable));
    }

    struct Pages(std::vec::IntoIter<Page>);

    impl Iterator for Pages {
        type Item = parquet::errors::Result<Page>;

        fn next(&mut self) -> Option<Self::Item> {
            self.0.next().map(Ok)
        }
    }

    impl PageReader for Pages {
        fn get_next_page(&mut self) -> parquet::errors::Result<Option<Page>> {
            Ok(self.0.next())
        }

        fn peek_next_page(&mut self) -> parquet::errors::Result<Option<PageMetadata>> {
            Ok(None)
        }

        fn skip_next_page(&mut self) -> parquet::errors::Result<()> {
            self.0.next();
            Ok(())
        }
    }

    fn column(max_def: i16) -> ColumnDescriptor {
        let field = Type::primitive_type_builder("w", Physical::BYTE_ARRAY)
            .build()
            .unwrap();
        ColumnDescriptor::new(Arc::new(field), max_def, 0, ColumnPath::from("w"))
    }

    fn v1(encoding: Encoding, buf: Vec<u8>) -> Page {
        Page::DataPage {
            buf: buf.into(),
            num_values: 3,
            encoding,
            def_level_encoding: Encoding::RLE,
            rep_level_encoding: Encoding::RLE,
            statistics: None,
        }
    }

    fn check(pages: Vec<Page>, max_def: i16) -> Result<(), TableError> {
        check_chunk(&mut Pages(pages.into_iter()), &column(max_def))
    }

    #[test]
    fn delta_pages_are_held_to_their_values() {
        let lengths = Encoding::DELTA_LENGTH_BYTE_ARRAY;
        assert_eq!(check(vec![v1(lengths, run(3))], 0), Ok(()));
        assert_eq!(
            check(vec![v1(lengths, run(1 << 31))], 0),
            Err(TableError::Unreadable)
        );
        let prefixed = Encoding::DELTA_BYTE_ARRAY;
        let both = [run(3), run(3)].concat();
        assert_eq!(check(vec![v1(prefixed, both)], 0), Ok(()));
        let huge_suffixes = [run(3), run(1 << 31)].concat();
        assert_eq!(
            check(vec![v1(prefixed, huge_suffixes)], 0),
            Err(TableError::Unreadable)
        );
        let plain = run(1 << 31);
        assert_eq!(check(vec![v1(Encoding::PLAIN, plain)], 0), Ok(()));
    }

    #[test]
    #[allow(deprecated)]
    fn bit_packed_levels_are_held_to_the_page() {
        let page = |num_values: u32, buf: Vec<u8>| Page::DataPage {
            buf: buf.into(),
            num_values,
            encoding: Encoding::PLAIN,
            def_level_encoding: Encoding::BIT_PACKED,
            rep_level_encoding: Encoding::RLE,
            statistics: None,
        };
        assert_eq!(check(vec![page(16, vec![0xFF; 10])], 1), Ok(()));
        assert_eq!(
            check(vec![page(8191, vec![0xFF; 10])], 1),
            Err(TableError::Unreadable)
        );
        assert_eq!(check(vec![page(8191, vec![0xFF; 10])], 0), Ok(()));
    }

    #[test]
    fn levels_come_before_the_values() {
        let lengths = Encoding::DELTA_LENGTH_BYTE_ARRAY;
        let levels = |values: Vec<u8>| [vec![2, 0, 0, 0, 0x06, 0x01], values].concat();
        assert_eq!(check(vec![v1(lengths, levels(run(3)))], 1), Ok(()));
        assert_eq!(
            check(vec![v1(lengths, levels(run(1 << 31)))], 1),
            Err(TableError::Unreadable)
        );
        assert_eq!(
            check(vec![v1(lengths, vec![9, 0, 0, 0, 1])], 1),
            Err(TableError::Unreadable)
        );
        let v2 = |values: Vec<u8>| Page::DataPageV2 {
            buf: [vec![0x06, 0x01], values].concat().into(),
            num_values: 3,
            encoding: lengths,
            num_nulls: 0,
            num_rows: 3,
            def_levels_byte_len: 2,
            rep_levels_byte_len: 0,
            is_compressed: false,
            statistics: None,
        };
        assert_eq!(check(vec![v2(run(3))], 1), Ok(()));
        assert_eq!(
            check(vec![v2(run(1 << 31))], 1),
            Err(TableError::Unreadable)
        );
    }
}
