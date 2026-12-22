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
    read_new_lines_limited(path, offset, u64::MAX)
}

// Stops after the first complete line that reaches `max_bytes`; one longer line is still returned whole.
pub fn read_new_lines_limited(path: &Path, offset: u64, max_bytes: u64) -> io::Result<ReadResult> {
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
        if new_offset - start >= max_bytes {
            break;
        }
    }
    Ok(ReadResult {
        lines,
        new_offset,
        reset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limited_stops_after_line_reaching_limit() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("a.jsonl");
        std::fs::write(&p, "aaaa\nbbbb\ncccc\n").unwrap();
        let r = read_new_lines_limited(&p, 0, 6).unwrap();
        assert_eq!(r.lines.len(), 2);
        assert_eq!(r.new_offset, 10);
        let r = read_new_lines_limited(&p, 10, 6).unwrap();
        assert_eq!(r.lines, vec![b"cccc".to_vec()]);
        assert_eq!(r.new_offset, 15);
    }

    #[test]
    fn limited_returns_one_long_line_whole() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("a.jsonl");
        std::fs::write(&p, "0123456789\nx\n").unwrap();
        let r = read_new_lines_limited(&p, 0, 2).unwrap();
        assert_eq!(r.lines, vec![b"0123456789".to_vec()]);
        assert_eq!(r.new_offset, 11);
    }
}
