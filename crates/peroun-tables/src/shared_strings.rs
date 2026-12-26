//! Bounds a workbook's shared strings before the reader loads them: it keeps every item for the
//! life of the table.

use std::io::{BufReader, Read, Seek};

use quick_xml::Reader;
use quick_xml::events::Event;
use zip::ZipArchive;

use crate::model::{FILE_TOO_LARGE, TableError};
use crate::{SHARED_STRINGS_MAX, SHEET_MAX_TEXT_BYTES, ZIP_MAX_UNPACKED};

const TOO_LARGE: TableError = TableError::TooLarge(FILE_TOO_LARGE);
/// The most bytes one character reference can stand for.
const REFERENCE_BYTES: u64 = 4;

fn is_shared_strings(name: &str) -> bool {
    name.replace('\\', "/")
        .to_ascii_lowercase()
        .ends_with("sharedstrings.xml")
}

/// Refuses a workbook whose shared-strings parts hold more than `SHARED_STRINGS_MAX` items or
/// `SHEET_MAX_TEXT_BYTES` of text in all.
pub(crate) fn check<R: Read + Seek>(archive: &mut ZipArchive<R>) -> Result<(), TableError> {
    let parts: Vec<usize> = (0..archive.len())
        .filter(|&i| {
            archive
                .name_for_index(i)
                .is_some_and(|n| n.is_ok_and(|n| is_shared_strings(&n)))
        })
        .collect();
    let (mut items, mut text) = (0_u64, 0_u64);
    for index in parts {
        let part = archive
            .by_index(index)
            .map_err(|_| TableError::Unreadable)?;
        let mut xml = Reader::from_reader(BufReader::new(part.take(ZIP_MAX_UNPACKED + 1)));
        let config = xml.config_mut();
        config.check_end_names = false;
        config.expand_empty_elements = true;
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match xml.read_event_into(&mut buf) {
                Ok(Event::Start(e)) if e.local_name().as_ref() == "si" => items += 1,
                Ok(Event::Text(t)) => text += t.len() as u64,
                Ok(Event::CData(t)) => text += t.len() as u64,
                Ok(Event::GeneralRef(_)) => text += REFERENCE_BYTES,
                Ok(Event::Eof) | Err(_) => break,
                Ok(_) => {}
            }
            if items > SHARED_STRINGS_MAX || text > SHEET_MAX_TEXT_BYTES {
                return Err(TOO_LARGE);
            }
        }
    }
    Ok(())
}
