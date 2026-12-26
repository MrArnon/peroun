use std::io::{self, BufRead, Read};

use serde_json::{Value, json};

pub const MAX_LINE: usize = 16 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    Data,
    TooLong,
    Eof,
}

/// Reads one line into `buf` without ever holding more than `MAX_LINE` bytes of it.
pub fn read_line(r: &mut impl BufRead, buf: &mut Vec<u8>) -> io::Result<Line> {
    buf.clear();
    let n = r
        .by_ref()
        .take(MAX_LINE as u64 + 1)
        .read_until(b'\n', buf)?;
    if n == 0 {
        return Ok(Line::Eof);
    }
    if buf.last() == Some(&b'\n') {
        buf.pop();
        if buf.last() == Some(&b'\r') {
            buf.pop();
        }
        return Ok(Line::Data);
    }
    if buf.len() <= MAX_LINE {
        return Ok(Line::Data);
    }
    buf.clear();
    loop {
        let chunk = r.fill_buf()?;
        if chunk.is_empty() {
            return Ok(Line::TooLong);
        }
        match chunk.iter().position(|b| *b == b'\n') {
            Some(i) => {
                r.consume(i + 1);
                return Ok(Line::TooLong);
            }
            None => {
                let len = chunk.len();
                r.consume(len);
            }
        }
    }
}

pub fn request_line(id: u64, method: &str, params: Value) -> Vec<u8> {
    let mut line =
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }).to_string();
    line.push('\n');
    line.into_bytes()
}

#[derive(Debug, PartialEq)]
pub enum Incoming {
    Response {
        id: u64,
        result: Result<Value, String>,
    },
    Event {
        key: String,
        event: Value,
    },
    /// An agent program the sidecar started or saw end; never a session's event.
    Process {
        pid: u32,
        start_ms: u64,
        running: bool,
    },
    Ignored,
}

pub fn parse(line: &[u8]) -> Incoming {
    let Ok(msg) = serde_json::from_slice::<Value>(line) else {
        return Incoming::Ignored;
    };
    if let (Some(id), None) = (msg.get("id").and_then(Value::as_u64), msg.get("method")) {
        let result = match msg.get("error") {
            Some(err) => Err(err
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("agent request failed")
                .to_string()),
            None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
        };
        return Incoming::Response { id, result };
    }
    if msg.get("method").and_then(Value::as_str) == Some("session/event") {
        let params = &msg["params"];
        if let (Some(key), Some(event)) = (params["sessionKey"].as_str(), params.get("event"))
            && event.is_object()
        {
            return Incoming::Event {
                key: key.to_string(),
                event: event.clone(),
            };
        }
    }
    if msg.get("method").and_then(Value::as_str) == Some("agent/process") {
        let params = &msg["params"];
        let pid = params["pid"].as_u64().and_then(|p| u32::try_from(p).ok());
        if let (Some(pid), Some(start_ms), Some(running)) =
            (pid, params["startMs"].as_u64(), params["running"].as_bool())
        {
            return Incoming::Process {
                pid,
                start_ms,
                running,
            };
        }
    }
    Incoming::Ignored
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn reads_lines_and_strips_line_endings() {
        let mut r = Cursor::new(b"one\r\ntwo\nlast".to_vec());
        let mut buf = Vec::new();
        assert_eq!(read_line(&mut r, &mut buf).unwrap(), Line::Data);
        assert_eq!(buf, b"one");
        assert_eq!(read_line(&mut r, &mut buf).unwrap(), Line::Data);
        assert_eq!(buf, b"two");
        assert_eq!(read_line(&mut r, &mut buf).unwrap(), Line::Data);
        assert_eq!(buf, b"last");
        assert_eq!(read_line(&mut r, &mut buf).unwrap(), Line::Eof);
    }

    #[test]
    fn skips_an_oversized_line_and_continues() {
        let mut data = vec![b'x'; MAX_LINE + 10];
        data.extend_from_slice(b"\nok\n");
        let mut r = Cursor::new(data);
        let mut buf = Vec::new();
        assert_eq!(read_line(&mut r, &mut buf).unwrap(), Line::TooLong);
        assert!(buf.is_empty());
        assert_eq!(read_line(&mut r, &mut buf).unwrap(), Line::Data);
        assert_eq!(buf, b"ok");
    }

    #[test]
    fn oversized_line_without_newline_ends_at_eof() {
        let mut r = Cursor::new(vec![b'x'; MAX_LINE * 2]);
        let mut buf = Vec::new();
        assert_eq!(read_line(&mut r, &mut buf).unwrap(), Line::TooLong);
        assert_eq!(read_line(&mut r, &mut buf).unwrap(), Line::Eof);
    }

    #[test]
    fn parses_responses_errors_and_events() {
        assert_eq!(
            parse(br#"{"jsonrpc":"2.0","id":3,"result":{"a":1}}"#),
            Incoming::Response {
                id: 3,
                result: Ok(json!({"a": 1}))
            }
        );
        assert_eq!(
            parse(br#"{"jsonrpc":"2.0","id":4,"error":{"code":-32000,"message":"boom"}}"#),
            Incoming::Response {
                id: 4,
                result: Err("boom".into())
            }
        );
        assert_eq!(
            parse(
                br#"{"jsonrpc":"2.0","method":"session/event","params":{"sessionKey":"s-1","event":{"kind":"notice"}}}"#
            ),
            Incoming::Event {
                key: "s-1".into(),
                event: json!({"kind": "notice"})
            }
        );
    }

    #[test]
    fn ignores_garbage_and_malformed_events() {
        assert_eq!(parse(b"not json"), Incoming::Ignored);
        assert_eq!(
            parse(br#"{"method":"session/event","params":{"sessionKey":"s-1","event":3}}"#),
            Incoming::Ignored
        );
        assert_eq!(parse(br#"{"method":"other"}"#), Incoming::Ignored);
        assert_eq!(
            parse(br#"{"id":1,"method":"x","result":{}}"#),
            Incoming::Ignored
        );
    }

    #[test]
    fn request_line_is_one_json_line() {
        let line = request_line(2, "session/close", json!({"sessionKey": "s-1"}));
        assert_eq!(line.last(), Some(&b'\n'));
        let v: Value = serde_json::from_slice(&line).unwrap();
        assert_eq!(v["id"], 2);
        assert_eq!(v["method"], "session/close");
    }
}
