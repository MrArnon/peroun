//! The workbook stream's BIFF8 records.

use std::fs::File;
use std::io::{self, BufReader, Read};

use super::cfb::Stream;
use crate::PrescanLimits;
use crate::model::{SHEET_TOO_LARGE, TableError};

const RECORD_MAX: u64 = 8_224;
const BOF: u16 = 0x0809;
const OLD_BOFS: [u16; 3] = [0x0009, 0x0209, 0x0409];
const BIFF8: u16 = 0x0600;
const DIMENSIONS: u16 = 0x0200;
const SST: u16 = 0x00FC;

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn too_large() -> TableError {
    TableError::TooLarge(SHEET_TOO_LARGE)
}

/// Every record of the stream, `CONTINUE` records included, bounded in size and count; the
/// sizes `DIMENSIONS` and `SST` declare bounded; any `BOF` of BIFF8.
pub(super) fn check(
    stream: &Stream,
    file: &mut File,
    limits: &PrescanLimits,
) -> Result<(), TableError> {
    let unreadable = |_: io::Error| TableError::Unreadable;
    let len = stream.len();
    let mut input = BufReader::with_capacity(64 * 1024, stream.reader(file));
    let (mut at, mut records) = (0u64, 0u64);
    let (mut head, mut body) = ([0u8; 4], [0u8; 12]);
    while len - at >= 4 {
        input.read_exact(&mut head).map_err(unreadable)?;
        let kind = u16_at(&head, 0);
        let size = u64::from(u16_at(&head, 2));
        records += 1;
        if records > limits.biff_records {
            return Err(too_large());
        }
        if size > RECORD_MAX || at + 4 + size > len {
            return Err(TableError::Unreadable);
        }
        if at == 0 && kind != BOF {
            return Err(if OLD_BOFS.contains(&kind) {
                TableError::Unsupported
            } else {
                TableError::Unreadable
            });
        }
        let wanted = match kind {
            BOF => 2,
            DIMENSIONS => 12,
            SST => 8,
            _ => 0,
        };
        if size < wanted as u64 {
            return Err(TableError::Unreadable);
        }
        input.read_exact(&mut body[..wanted]).map_err(unreadable)?;
        let rest = size - wanted as u64;
        let skipped =
            io::copy(&mut (&mut input).take(rest), &mut io::sink()).map_err(unreadable)?;
        if skipped != rest {
            return Err(TableError::Unreadable);
        }
        match kind {
            BOF if u16_at(&body, 0) != BIFF8 => return Err(TableError::Unsupported),
            DIMENSIONS => {
                let rows = u32_at(&body, 4).saturating_sub(u32_at(&body, 0));
                let columns = u16_at(&body, 10).saturating_sub(u16_at(&body, 8));
                if u64::from(rows) * u64::from(columns) > limits.sheet_cells {
                    return Err(too_large());
                }
            }
            SST if u64::from(u32_at(&body, 4)) > limits.shared_strings => {
                return Err(too_large());
            }
            _ => {}
        }
        at += 4 + size;
    }
    Ok(())
}
