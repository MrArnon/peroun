//! The requests the app sends the reader process and its answers, one JSON object a line.

use std::io::{self, BufRead, ErrorKind, Write};
use std::path::PathBuf;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use peroun_tables::{IsolatedFormat, TableFilter};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub mod limits;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellRef {
    pub row: u64,
    pub column: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Op {
    Open {
        path: PathBuf,
        root: PathBuf,
        format: IsolatedFormat,
    },
    Info,
    SelectSheet {
        sheet: u32,
    },
    SetHeader {
        header: bool,
    },
    Rows {
        offset: u64,
        limit: u32,
    },
    Sort {
        column: Option<u32>,
        descending: bool,
    },
    Find {
        query: String,
        from: Option<CellRef>,
        backwards: bool,
    },
    Filter {
        filter: Option<TableFilter>,
    },
    Thumbnail {
        path: PathBuf,
        root: PathBuf,
        side: u32,
    },
    Close,
    // Answered only when `Limits::test` is set; otherwise `TEST_ONLY`.
    TestAllocate {
        bytes: u64,
    },
    TestCrash,
    TestHang,
    TestSlowRows {
        seconds: u32,
    },
    TestEcho,
    TestOpen {
        path: PathBuf,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    #[serde(flatten)]
    pub op: Op,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Ok { id: u64, ok: Value },
    Err { id: u64, err: String },
}

impl Answer {
    pub fn id(&self) -> u64 {
        match self {
            Answer::Ok { id, .. } | Answer::Err { id, .. } => *id,
        }
    }

    fn to_value(&self) -> Value {
        let mut out = Map::new();
        match self {
            Answer::Ok { id, ok } => {
                out.insert("id".into(), Value::from(*id));
                out.insert("ok".into(), ok.clone());
            }
            Answer::Err { id, err } => {
                out.insert("id".into(), Value::from(*id));
                out.insert("err".into(), Value::from(err.as_str()));
            }
        }
        Value::Object(out)
    }

    fn from_value(value: Value) -> Option<Answer> {
        let Value::Object(mut set) = value else {
            return None;
        };
        let id = set.get("id")?.as_u64()?;
        if let Some(ok) = set.remove("ok") {
            return Some(Answer::Ok { id, ok });
        }
        match set.remove("err")? {
            Value::String(err) => Some(Answer::Err { id, err }),
            _ => None,
        }
    }
}

/// What `testEcho` answers: what the reader was started with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderEcho {
    pub env: Vec<(String, String)>,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// The reader's own resource limits as the system reports them.
    pub limits: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineError {
    TooLong,
    NotJson,
    Io,
}

/// The `thumbnail` answer for a PNG.
pub fn png_answer(png: &[u8]) -> Value {
    serde_json::json!({ "png": STANDARD.encode(png) })
}

/// The PNG of a `thumbnail` answer.
pub fn png_of(ok: &Value) -> Option<Vec<u8>> {
    STANDARD.decode(ok.get("png")?.as_str()?).ok()
}

/// Skips to the next newline, so a long line leaves the stream at the line after it.
fn skip_line(input: &mut impl BufRead) -> Result<(), LineError> {
    loop {
        let (found, len) = match input.fill_buf() {
            Ok([]) => return Ok(()),
            Ok(buf) => match buf.iter().position(|&b| b == b'\n') {
                Some(at) => (true, at + 1),
                None => (false, buf.len()),
            },
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return Err(LineError::Io),
        };
        input.consume(len);
        if found {
            return Ok(());
        }
    }
}

/// One line of at most `max` bytes before its newline; `None` at the end of input.
fn read_line(input: &mut impl BufRead, max: usize) -> Result<Option<Vec<u8>>, LineError> {
    let mut line = Vec::new();
    loop {
        let buf = match input.fill_buf() {
            Ok(buf) => buf,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return Err(LineError::Io),
        };
        if buf.is_empty() {
            return Ok((!line.is_empty()).then_some(line));
        }
        let newline = buf.iter().position(|&b| b == b'\n');
        let take = newline.unwrap_or(buf.len());
        if line.len() + take > max {
            match newline {
                Some(at) => input.consume(at + 1),
                None => {
                    let len = buf.len();
                    input.consume(len);
                    skip_line(input)?;
                }
            }
            return Err(LineError::TooLong);
        }
        line.extend_from_slice(&buf[..take]);
        input.consume(newline.map_or(take, |at| at + 1));
        if newline.is_some() {
            return Ok(Some(line));
        }
    }
}

fn write_line(output: &mut impl Write, value: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(value).map_err(io::Error::other)?;
    line.push(b'\n');
    output.write_all(&line)?;
    output.flush()
}

pub fn read_request(input: &mut impl BufRead, max: usize) -> Result<Option<Request>, LineError> {
    let Some(line) = read_line(input, max)? else {
        return Ok(None);
    };
    serde_json::from_slice(&line)
        .map(Some)
        .map_err(|_| LineError::NotJson)
}

pub fn write_request(output: &mut impl Write, request: &Request) -> io::Result<()> {
    write_line(output, request)
}

pub fn read_answer(input: &mut impl BufRead, max: usize) -> Result<Option<Answer>, LineError> {
    let Some(line) = read_line(input, max)? else {
        return Ok(None);
    };
    let value: Value = serde_json::from_slice(&line).map_err(|_| LineError::NotJson)?;
    Answer::from_value(value)
        .map(Some)
        .ok_or(LineError::NotJson)
}

pub fn write_answer(output: &mut impl Write, answer: &Answer) -> io::Result<()> {
    write_line(output, &answer.to_value())
}

#[cfg(test)]
mod tests {
    use std::io::{BufReader, Read};

    use super::*;

    struct Failing;

    impl Read for Failing {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("fake failure"))
        }
    }

    #[test]
    fn a_long_line_read_in_pieces_is_skipped_to_its_end() {
        let text = format!("{}\n{{\"id\":3,\"op\":\"info\"}}\n", "x".repeat(40));
        let mut input = BufReader::with_capacity(4, text.as_bytes());
        assert_eq!(read_request(&mut input, 16), Err(LineError::TooLong));
        assert_eq!(read_request(&mut input, 64).unwrap().unwrap().id, 3);
        let long = "y".repeat(40);
        let mut tail = BufReader::with_capacity(4, long.as_bytes());
        assert_eq!(read_request(&mut tail, 16), Err(LineError::TooLong));
        assert_eq!(read_request(&mut tail, 16), Ok(None));
        let mut last = BufReader::with_capacity(4, &b"{\"id\":4,\"op\":\"close\"}"[..]);
        assert_eq!(read_request(&mut last, 64).unwrap().unwrap().op, Op::Close);
    }

    #[test]
    fn a_failing_input_is_an_io_error() {
        let mut input = BufReader::new(Failing);
        assert_eq!(read_request(&mut input, 16), Err(LineError::Io));
        assert_eq!(read_answer(&mut input, 16), Err(LineError::Io));
    }

    #[test]
    fn answers_carry_their_ids_and_pictures() {
        let ok = Answer::Ok {
            id: 7,
            ok: png_answer(b"fake png"),
        };
        assert_eq!(ok.id(), 7);
        let Answer::Ok { ok: value, .. } = &ok else {
            unreachable!()
        };
        assert_eq!(png_of(value).as_deref(), Some(&b"fake png"[..]));
        assert_eq!(png_of(&serde_json::json!({})), None);
        let err = Answer::Err {
            id: 8,
            err: "fake".into(),
        };
        assert_eq!(err.id(), 8);
        for line in [
            &b"{\"id\":1,\"err\":3}\n"[..],
            b"{\"err\":\"fake\"}\n",
            b"{\"id\":1}\n",
        ] {
            let mut input = line;
            assert_eq!(read_answer(&mut input, 64), Err(LineError::NotJson));
        }
    }
}
