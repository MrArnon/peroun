//! Base protocol frames: `Content-Length` headers, then the body.

use std::io::{BufRead, ErrorKind, Write};

pub const MAX_HEADER_BYTES: usize = 8_192;
pub const MAX_MESSAGE_BYTES: usize = 16_777_216;

#[derive(Debug, PartialEq, Eq)]
pub enum FrameError {
    Closed,
    TooLarge,
    Malformed,
    Io(String),
}

enum Length {
    Missing,
    Bytes(usize),
    TooLarge,
    Malformed,
}

/// Reads one message's body, holding at most the header budget before the length is known.
pub fn read_message(reader: &mut impl BufRead) -> Result<Vec<u8>, FrameError> {
    let mut header: Vec<u8> = Vec::with_capacity(256);
    let mut line_start = 0;
    let mut length = Length::Missing;
    loop {
        if header.len() >= MAX_HEADER_BYTES {
            return Err(FrameError::Malformed);
        }
        let available = match reader.fill_buf() {
            Ok(available) => available,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(FrameError::Io(e.to_string())),
        };
        if available.is_empty() {
            return Err(if header.is_empty() {
                FrameError::Closed
            } else {
                FrameError::Malformed
            });
        }
        let room = (MAX_HEADER_BYTES - header.len()).min(available.len());
        let newline = available[..room].iter().position(|b| *b == b'\n');
        let taken = newline.map_or(room, |i| i + 1);
        header.extend_from_slice(&available[..taken]);
        reader.consume(taken);
        if newline.is_none() {
            continue;
        }
        let line = &header[line_start..header.len() - 1];
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            break;
        }
        length = header_line(line, length);
        line_start = header.len();
    }
    let size = match length {
        Length::Bytes(size) => size,
        Length::TooLarge => return Err(FrameError::TooLarge),
        Length::Missing | Length::Malformed => return Err(FrameError::Malformed),
    };
    let mut body = Vec::new();
    body.try_reserve_exact(size)
        .map_err(|e| FrameError::Io(e.to_string()))?;
    body.resize(size, 0);
    match reader.read_exact(&mut body) {
        Ok(()) => Ok(body),
        Err(e) if e.kind() == ErrorKind::UnexpectedEof => Err(FrameError::Malformed),
        Err(e) => Err(FrameError::Io(e.to_string())),
    }
}

fn header_line(line: &[u8], length: Length) -> Length {
    if !line.is_ascii() {
        return Length::Malformed;
    }
    let Some(colon) = line.iter().position(|b| *b == b':') else {
        return Length::Malformed;
    };
    if !line[..colon].eq_ignore_ascii_case(b"content-length") {
        return length;
    }
    if !matches!(length, Length::Missing) {
        return Length::Malformed;
    }
    let value = &line[colon + 1..];
    let start = value
        .iter()
        .position(|b| *b != b' ' && *b != b'\t')
        .unwrap_or(value.len());
    let digits = &value[start..];
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return Length::Malformed;
    }
    let mut size: usize = 0;
    for digit in digits {
        size = match size
            .checked_mul(10)
            .and_then(|n| n.checked_add(usize::from(digit - b'0')))
        {
            Some(n) if n <= MAX_MESSAGE_BYTES => n,
            _ => return Length::TooLarge,
        };
    }
    Length::Bytes(size)
}

/// Writes one frame and flushes it.
pub fn write_message(writer: &mut impl Write, body: &[u8]) -> std::io::Result<()> {
    writer.write_all(format!("Content-Length: {}\r\n\r\n", body.len()).as_bytes())?;
    writer.write_all(body)?;
    writer.flush()
}
