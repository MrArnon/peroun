//! A binary workbook's parts: variable-length records, each sheet's box and the string count.

use std::collections::HashSet;
use std::fs::File;
use std::io::{self, BufReader, Read, Seek};

use quick_xml::Reader;
use quick_xml::events::Event;
use zip::ZipArchive;

use crate::model::{SHEET_TOO_LARGE, TableError};
use crate::{PrescanLimits, ZIP_MAX_UNPACKED};

const RECORD_MAX: u64 = 16 * 1024 * 1024;
const WS_DIM: u16 = 0x0094;
const BEGIN_SST: u16 = 0x009F;
const RELS: &str = "xl/_rels/workbook.bin.rels";
const PARTS: [&str; 3] = ["xl/workbook.bin", "xl/styles.bin", "xl/sharedStrings.bin"];

fn too_large() -> TableError {
    TableError::TooLarge(SHEET_TOO_LARGE)
}

fn u32_at(bytes: &[u8], at: usize) -> u64 {
    u64::from(u32::from_le_bytes([
        bytes[at],
        bytes[at + 1],
        bytes[at + 2],
        bytes[at + 3],
    ]))
}

/// The library's part lookup: ASCII case and either slash.
fn normalized(name: &str) -> String {
    name.replace('\\', "/").to_ascii_lowercase()
}

pub(super) fn check(file: &mut File, limits: &PrescanLimits) -> Result<(), TableError> {
    let mut archive = super::archive(file)?;
    let mut wanted: HashSet<String> = PARTS.iter().map(|p| normalized(p)).collect();
    wanted.extend(sheet_parts(&mut archive)?);
    let indices: Vec<usize> = (0..archive.len())
        .filter(|&i| {
            let name = archive.name_for_index(i).and_then(Result::ok);
            name.is_some_and(|n| wanted.contains(&normalized(&n)))
        })
        .collect();
    for index in indices {
        let part = archive
            .by_index(index)
            .map_err(|_| TableError::Unreadable)?;
        records(BufReader::new(part.take(ZIP_MAX_UNPACKED + 1)), limits)?;
    }
    Ok(())
}

/// The worksheet parts the workbook's relationships name, as the library resolves them.
fn sheet_parts<R: Read + Seek>(archive: &mut ZipArchive<R>) -> Result<Vec<String>, TableError> {
    let Some(index) = archive.index_for_name(RELS) else {
        return Ok(Vec::new());
    };
    let part = archive
        .by_index(index)
        .map_err(|_| TableError::Unreadable)?;
    let mut xml = Reader::from_reader(BufReader::new(part.take(ZIP_MAX_UNPACKED + 1)));
    xml.config_mut().check_end_names = false;
    let mut buf = Vec::new();
    let mut out = Vec::new();
    loop {
        buf.clear();
        let element = match xml.read_event_into(&mut buf) {
            Ok(Event::Start(e) | Event::Empty(e)) => e,
            Ok(Event::Eof) => return Ok(out),
            Ok(_) => continue,
            Err(_) => return Err(TableError::Unreadable),
        };
        if element.local_name().as_ref() != "Relationship" {
            continue;
        }
        for attr in element.attributes().flatten() {
            if attr.key.as_ref() == "Target"
                && let Ok(target) = quick_xml::escape::unescape(&attr.value)
            {
                let path = format!("xl/{target}");
                if path.split('/').nth(1) == Some("worksheets") {
                    out.push(normalized(&path));
                }
            }
        }
    }
}

/// One byte, or `None` at the end of the part.
fn next_byte(input: &mut impl Read) -> Result<Option<u8>, TableError> {
    let mut b = [0u8];
    loop {
        match input.read(&mut b) {
            Ok(0) => return Ok(None),
            Ok(_) => return Ok(Some(b[0])),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Err(TableError::Unreadable),
        }
    }
}

fn byte(input: &mut impl Read) -> Result<u8, TableError> {
    next_byte(input)?.ok_or(TableError::Unreadable)
}

/// Every record of a part, each at most `RECORD_MAX` bytes; `BrtWsDim` and `BrtBeginSst`
/// bounded by what they declare.
fn records(mut input: impl Read, limits: &PrescanLimits) -> Result<(), TableError> {
    let mut body = [0u8; 16];
    while let Some(first) = next_byte(&mut input)? {
        let kind = if first & 0x80 == 0 {
            u16::from(first)
        } else {
            u16::from(first & 0x7F) | u16::from(byte(&mut input)? & 0x7F) << 7
        };
        let mut size = 0u64;
        for i in 0..4 {
            let b = byte(&mut input)?;
            size |= u64::from(b & 0x7F) << (7 * i);
            if b & 0x80 == 0 {
                break;
            }
        }
        if size > RECORD_MAX {
            return Err(too_large());
        }
        let wanted = match kind {
            WS_DIM => 16,
            BEGIN_SST => 8,
            _ => 0,
        };
        if size < wanted as u64 {
            return Err(TableError::Unreadable);
        }
        input
            .read_exact(&mut body[..wanted])
            .map_err(|_| TableError::Unreadable)?;
        let rest = size - wanted as u64;
        let skipped = io::copy(&mut (&mut input).take(rest), &mut io::sink())
            .map_err(|_| TableError::Unreadable)?;
        if skipped != rest {
            return Err(TableError::Unreadable);
        }
        let side = |first: usize| {
            let (from, to) = (u32_at(&body, first), u32_at(&body, first + 4));
            if to < from { 0 } else { to - from + 1 }
        };
        match kind {
            WS_DIM if side(0).saturating_mul(side(8)) > limits.sheet_cells => {
                return Err(too_large());
            }
            BEGIN_SST if u32_at(&body, 4) > limits.shared_strings => return Err(too_large()),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(kind: u8, body: &[u8]) -> Vec<u8> {
        let mut out = vec![kind | 0x80, 0x01, u8::try_from(body.len()).unwrap()];
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn a_full_range_box_does_not_wrap() {
        let mut body = Vec::new();
        for value in [0u32, u32::MAX, 0, u32::MAX] {
            body.extend_from_slice(&value.to_le_bytes());
        }
        let part = record(0x14, &body);
        assert!(matches!(
            records(&part[..], &PrescanLimits::DEFAULT),
            Err(TableError::TooLarge(_))
        ));
    }
}
