use std::fs::File;
use std::io::{self, BufRead, BufReader, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadResult {
    pub lines: Vec<Vec<u8>>,
    pub new_offset: u64,
    pub reset: bool,
}

pub fn read_new_lines(path: &Path, offset: u64) -> io::Result<ReadResult> {
    let mut file = File::open(path)?;
    let reset = file.metadata()?.len() < offset;
    let start = if reset { 0 } else { offset };
    file.seek(SeekFrom::Start(start))?;
    let mut reader = BufReader::new(file);
    let mut lines = Vec::new();
    let mut new_offset = start;
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let n = reader.read_until(b'\n', &mut buf)?;
        if n == 0 || buf.last() != Some(&b'\n') {
            break;
        }
        new_offset += n as u64;
        buf.pop();
        lines.push(std::mem::take(&mut buf));
    }
    Ok(ReadResult {
        lines,
        new_offset,
        reset,
    })
}
