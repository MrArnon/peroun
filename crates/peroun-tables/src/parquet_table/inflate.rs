//! The reader decompresses GZIP and ZSTD pages to the end of their stream and compares the
//! length only afterwards, so a small page can fill any amount of memory. Each such page is
//! first decompressed here, by the same decoders, into nothing, stopping one byte past its
//! declared size.

use std::io::{self, Read};

use parquet::basic::Compression;

use crate::model::{FILE_TOO_LARGE, TableError};

/// Whether the reader decompresses pages of `codec` without a bound on their output.
pub(super) fn unbounded(codec: Compression) -> bool {
    matches!(codec, Compression::GZIP(_) | Compression::ZSTD(_))
}

/// Refuses a page body whose output passes `declared` bytes.
pub(super) fn check<R: Read>(codec: Compression, body: R, declared: u64) -> Result<(), TableError> {
    match codec {
        Compression::GZIP(_) => bounded(flate2::read::MultiGzDecoder::new(body), declared),
        Compression::ZSTD(_) => {
            let decoder = zstd::Decoder::new(body).map_err(|_| TableError::Unreadable)?;
            bounded(decoder, declared)
        }
        _ => Ok(()),
    }
}

/// A page body of `codec` as it reads decompressed, where a streaming decoder is at hand.
pub(super) fn reader<'a, R: Read + 'a>(
    codec: Compression,
    body: R,
) -> Result<Option<Box<dyn Read + 'a>>, TableError> {
    Ok(match codec {
        Compression::UNCOMPRESSED => Some(Box::new(body)),
        Compression::GZIP(_) => Some(Box::new(flate2::read::MultiGzDecoder::new(body))),
        Compression::ZSTD(_) => Some(Box::new(
            zstd::Decoder::new(body).map_err(|_| TableError::Unreadable)?,
        )),
        _ => None,
    })
}

fn bounded(decoder: impl Read, declared: u64) -> Result<(), TableError> {
    let mut limited = decoder.take(declared.saturating_add(1));
    let out = io::copy(&mut limited, &mut io::sink()).map_err(|_| TableError::Unreadable)?;
    if out > declared {
        return Err(TableError::TooLarge(FILE_TOO_LARGE));
    }
    Ok(())
}
