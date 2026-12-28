//! Column chunks read by offset from the one shared handle, never through a duplicate of it. On
//! Windows `seek_read` also moves the handle's cursor; every other read of the handle seeks first.

use std::fs::File;
use std::io::{self, BufReader, Read};
use std::sync::Arc;

use bytes::Bytes;
use parquet::file::reader::{ChunkReader, Length};

pub(super) struct Positional {
    file: Arc<File>,
    len: u64,
}

impl Positional {
    pub(super) fn new(file: Arc<File>, len: u64) -> Self {
        Self { file, len }
    }
}

impl Length for Positional {
    fn len(&self) -> u64 {
        self.len
    }
}

impl ChunkReader for Positional {
    type T = BufReader<At>;

    fn get_read(&self, start: u64) -> parquet::errors::Result<Self::T> {
        Ok(BufReader::new(At {
            file: Arc::clone(&self.file),
            at: start,
        }))
    }

    fn get_bytes(&self, start: u64, length: usize) -> parquet::errors::Result<Bytes> {
        if start.saturating_add(length as u64) > self.len {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
        }
        let mut buf = vec![0_u8; length];
        let mut done = 0;
        while done < length {
            let n = os::read_at(
                &self.file,
                &mut buf[done..],
                start.saturating_add(done as u64),
            )?;
            if n == 0 {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
            }
            done += n;
        }
        Ok(buf.into())
    }
}

/// A reader of the shared handle from an offset of its own.
pub(super) struct At {
    file: Arc<File>,
    at: u64,
}

impl Read for At {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = os::read_at(&self.file, buf, self.at)?;
        self.at = self.at.saturating_add(n as u64);
        Ok(n)
    }
}

#[cfg(unix)]
mod os {
    use std::fs::File;
    use std::io;
    use std::os::unix::fs::FileExt;

    pub(super) fn read_at(file: &File, buf: &mut [u8], at: u64) -> io::Result<usize> {
        loop {
            match file.read_at(buf, at) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                read => return read,
            }
        }
    }
}

#[cfg(windows)]
mod os {
    use std::fs::File;
    use std::io;
    use std::os::windows::fs::FileExt;

    pub(super) fn read_at(file: &File, buf: &mut [u8], at: u64) -> io::Result<usize> {
        file.seek_read(buf, at)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn four_bytes() -> (tempfile::NamedTempFile, Positional) {
        let mut held = tempfile::NamedTempFile::new().unwrap();
        held.write_all(b"abcd").unwrap();
        let file = Arc::new(File::open(held.path()).unwrap());
        (held, Positional::new(file, 4))
    }

    #[test]
    fn bytes_inside_the_file_are_read_by_offset() {
        let (_held, reader) = four_bytes();
        assert_eq!(reader.get_bytes(1, 2).unwrap(), Bytes::from_static(b"bc"));
    }

    #[test]
    fn a_length_past_the_end_is_refused_before_allocating() {
        let (_held, reader) = four_bytes();
        assert!(reader.get_bytes(2, usize::MAX / 2).is_err());
        assert!(reader.get_bytes(u64::MAX, 1).is_err());
        assert!(reader.get_bytes(2, 3).is_err());
    }
}
