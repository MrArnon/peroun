use std::io::{BufRead, Cursor, Read, Write};

use peroun_lsp::framing::{
    FrameError, MAX_HEADER_BYTES, MAX_MESSAGE_BYTES, read_message, write_message,
};

fn read(bytes: &[u8]) -> Result<Vec<u8>, FrameError> {
    read_message(&mut Cursor::new(bytes.to_vec()))
}

/// Answers at most one byte per read.
struct OneByte {
    data: Vec<u8>,
    pos: usize,
}

impl Read for OneByte {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.data.len() || out.is_empty() {
            return Ok(0);
        }
        out[0] = self.data[self.pos];
        self.pos += 1;
        Ok(1)
    }
}

impl BufRead for OneByte {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        let end = (self.pos + 1).min(self.data.len());
        Ok(&self.data[self.pos..end])
    }
    fn consume(&mut self, amount: usize) {
        self.pos += amount;
    }
}

/// Hands out the first `limit` bytes and panics on any attempt to read past them.
struct Guarded {
    data: Vec<u8>,
    pos: usize,
    limit: usize,
}

impl Guarded {
    fn new(data: &[u8], limit: usize) -> Self {
        Guarded {
            data: data.to_vec(),
            pos: 0,
            limit,
        }
    }
}

impl Read for Guarded {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = {
            let available = self.fill_buf()?;
            let n = available.len().min(out.len());
            out[..n].copy_from_slice(&available[..n]);
            n
        };
        self.consume(n);
        Ok(n)
    }
}

impl BufRead for Guarded {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        assert!(
            self.pos < self.limit,
            "read past the header ({} B)",
            self.limit
        );
        Ok(&self.data[self.pos..self.limit.min(self.data.len())])
    }
    fn consume(&mut self, amount: usize) {
        self.pos += amount;
        assert!(self.pos <= self.limit, "consumed past the header");
    }
}

#[test]
fn reads_one_message() {
    assert_eq!(read(b"Content-Length: 2\r\n\r\n{}"), Ok(b"{}".to_vec()));
    let mixed = b"content-LENGTH: 13\r\nContent-Type: application/vscode-jsonrpc; \
charset=utf-8\r\nX-Fake: ignored\r\n\r\n{\"fake\":true}";
    assert_eq!(read(mixed), Ok(b"{\"fake\":true}".to_vec()));
    let mut cursor = Cursor::new(b"Content-Length: 2\r\n\r\n{}".to_vec());
    assert_eq!(read_message(&mut cursor), Ok(b"{}".to_vec()));
    assert_eq!(read_message(&mut cursor), Err(FrameError::Closed));
}

#[test]
fn reads_split_and_joined_messages() {
    let joined = b"Content-Length: 3\r\n\r\n[1]Content-Length: 7\r\n\r\n\"fak\xc3\xa9\"";
    let mut cursor = Cursor::new(joined.to_vec());
    assert_eq!(read_message(&mut cursor), Ok(b"[1]".to_vec()));
    assert_eq!(read_message(&mut cursor), Ok(b"\"fak\xc3\xa9\"".to_vec()));
    assert_eq!(read_message(&mut cursor), Err(FrameError::Closed));

    let body = br#"{"jsonrpc":"2.0","method":"window/logMessage","params":{}}"#;
    let mut data = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    data.extend_from_slice(body);
    let mut slow = OneByte { data, pos: 0 };
    assert_eq!(read_message(&mut slow), Ok(body.to_vec()));
    assert_eq!(read_message(&mut slow), Err(FrameError::Closed));
}

#[test]
fn oversized_lengths_are_refused_before_reading() {
    for length in ["16777217", "99999999999"] {
        let header = format!("Content-Length: {length}\r\n\r\n");
        let mut data = header.clone().into_bytes();
        data.extend(std::iter::repeat_n(b'x', 64));
        let mut reader = Guarded::new(&data, header.len());
        assert_eq!(
            read_message(&mut reader),
            Err(FrameError::TooLarge),
            "{length}"
        );
    }
    let at_cap = format!("Content-Length: {MAX_MESSAGE_BYTES}\r\n\r\n{{}}");
    assert_eq!(read(at_cap.as_bytes()), Err(FrameError::Malformed));
}

#[test]
fn missing_or_repeated_lengths_are_malformed() {
    let missing = b"Content-Type: application/vscode-jsonrpc; charset=utf-8\r\n\r\n{}";
    assert_eq!(read(missing), Err(FrameError::Malformed));
    let repeated = b"Content-Length: 2\r\nContent-Length: 2\r\n\r\n{}";
    assert_eq!(read(repeated), Err(FrameError::Malformed));
    let repeated_other_case = b"Content-Length: 2\r\ncontent-length: 2\r\n\r\n{}";
    assert_eq!(read(repeated_other_case), Err(FrameError::Malformed));
}

#[test]
fn non_digit_lengths_are_malformed() {
    for value in ["+5", "5 ", "0x10", "", "-2", "5a"] {
        let frame = format!("Content-Length: {value}\r\n\r\n{{\"fake\":1234567890}}");
        assert_eq!(
            read(frame.as_bytes()),
            Err(FrameError::Malformed),
            "{value:?}"
        );
    }
    assert_eq!(
        read(b"Content-Length:\r\n\r\n{}"),
        Err(FrameError::Malformed)
    );
}

/// A header block of exactly `total` bytes, its final empty line included, then a body of 2 B.
fn long_headers(total: usize) -> (Vec<u8>, usize) {
    let start = "Content-Length: 2\r\nX-Fake: ";
    let pad = total - start.len() - "\r\n\r\n".len();
    let header = format!("{start}{}\r\n\r\n", "a".repeat(pad));
    assert_eq!(header.len(), total);
    let mut data = header.into_bytes();
    data.extend_from_slice(b"{}");
    (data, total)
}

#[test]
fn headers_over_the_limit_are_refused() {
    let (data, header) = long_headers(MAX_HEADER_BYTES + 1);
    let mut reader = Guarded::new(&data, header);
    assert_eq!(read_message(&mut reader), Err(FrameError::Malformed));

    let (data, _) = long_headers(MAX_HEADER_BYTES);
    assert_eq!(read(&data), Ok(b"{}".to_vec()));

    let mut endless = b"Content-Length: 2\r\n".to_vec();
    endless.extend(std::iter::repeat_n(b'a', 4 * MAX_HEADER_BYTES));
    let mut reader = Guarded::new(&endless, 2 * MAX_HEADER_BYTES);
    assert_eq!(read_message(&mut reader), Err(FrameError::Malformed));
}

#[test]
fn non_ascii_headers_are_malformed() {
    assert_eq!(
        read(b"Content-Length: 2\r\nX-Fake: caf\xe9\r\n\r\n{}"),
        Err(FrameError::Malformed)
    );
    assert_eq!(
        read(b"Content-Length: 2\r\nX-Fake: caf\xc3\xa9\r\n\r\n{}"),
        Err(FrameError::Malformed)
    );
}

#[test]
fn end_of_input() {
    assert_eq!(read(b""), Err(FrameError::Closed));
    assert_eq!(
        read(b"Content-Length: 10\r\n\r\n{}"),
        Err(FrameError::Malformed)
    );
    assert_eq!(read(b"Content-Le"), Err(FrameError::Malformed));
    assert_eq!(read(b"Content-Length: 2\r\n"), Err(FrameError::Malformed));
}

/// Records what is written and how often it is flushed.
#[derive(Default)]
struct Recorder {
    bytes: Vec<u8>,
    flushes: usize,
}

impl Write for Recorder {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.flushes += 1;
        Ok(())
    }
}

#[test]
fn writes_content_length_frames() {
    let body = "{\"fake\":\"é\"}".as_bytes();
    let mut out = Recorder::default();
    write_message(&mut out, body).unwrap();
    let mut expected = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    expected.extend_from_slice(body);
    assert_eq!(out.bytes, expected);
    assert!(out.flushes >= 1);

    write_message(&mut out, b"").unwrap();
    write_message(&mut out, b"[2]").unwrap();
    let mut cursor = Cursor::new(out.bytes);
    assert_eq!(read_message(&mut cursor), Ok(body.to_vec()));
    assert_eq!(read_message(&mut cursor), Ok(Vec::new()));
    assert_eq!(read_message(&mut cursor), Ok(b"[2]".to_vec()));
    assert_eq!(read_message(&mut cursor), Err(FrameError::Closed));
}
