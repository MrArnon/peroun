//! The client's copy of each open document's text.

use crate::types::{Position, TextChange};

pub const MAX_DOCUMENT_BYTES: usize = 10_485_760;
/// More changes than this in one call ask for the whole text instead.
pub const MAX_CHANGES: usize = 1_000;
/// Each run of last-to-first changes costs one pass over the text.
const MAX_RUNS: usize = 32;

/// A change did not apply; the client should send the whole text.
#[derive(Debug, PartialEq, Eq)]
pub struct Resync;

pub struct Document {
    pub text: String,
    pub version: i32,
    pub language_id: String,
}

impl Document {
    /// Applies the changes in order, each to the result of the one before; on `Resync` nothing changes.
    pub fn apply(&mut self, changes: &[TextChange]) -> Result<(), Resync> {
        if let Some(text) = applied(&self.text, changes)? {
            self.text = text;
        }
        Ok(())
    }
}

/// The text after the changes, `None` when there were none. Changes that run last to first
/// apply in one pass, so a long list costs about one copy of the text.
pub fn applied(text: &str, changes: &[TextChange]) -> Result<Option<String>, Resync> {
    if changes.len() > MAX_CHANGES {
        return Err(Resync);
    }
    let mut out: Option<String> = None;
    let mut rest = changes;
    for _ in 0..MAX_RUNS {
        let Some(first) = rest.first() else {
            return Ok(out);
        };
        let current = out.as_deref().unwrap_or(text);
        if first.range.is_none() {
            if first.text.len() > MAX_DOCUMENT_BYTES {
                return Err(Resync);
            }
            out = Some(first.text.clone());
            rest = &rest[1..];
            continue;
        }
        let (next, used) = apply_run(current, rest)?;
        out = Some(next);
        rest = &rest[used..];
    }
    if rest.is_empty() {
        Ok(out)
    } else {
        Err(Resync)
    }
}

fn before(a: Position, b: Position) -> bool {
    (a.line, a.character) <= (b.line, b.character)
}

/// The longest leading run whose changes all lie before the one ahead of them, applied to
/// `text` in one pass. Every position of the run then means the same offset in `text`, except
/// one past its line's end or at the start of a line after a lone `\r`, which ends the run.
fn apply_run(text: &str, changes: &[TextChange]) -> Result<(String, usize), Resync> {
    let mut n = 1;
    while let Some(change) = changes.get(n)
        && let (Some(range), Some(ahead)) = (change.range, changes[n - 1].range)
        && before(range.start, range.end)
        && before(range.end, ahead.start)
    {
        n += 1;
    }
    let mut cursor = Cursor::new(text);
    let mut spans = vec![(0, 0); n];
    for i in (0..n).rev() {
        let range = changes[i].range.ok_or(Resync)?;
        let (start, fragile_start) = cursor.resolve(range.start).ok_or(Resync)?;
        let (end, fragile_end) = cursor.resolve(range.end).ok_or(Resync)?;
        if i > 0 && (fragile_start || fragile_end) {
            n = i;
            spans.truncate(n);
            continue;
        }
        if end < start {
            return Err(Resync);
        }
        spans[i] = (start, end);
    }
    let mut len = text.len();
    for (i, (start, end)) in spans.iter().enumerate() {
        if i > 0 && spans[i - 1].0 < *end {
            return Err(Resync);
        }
        len = len - (end - start) + changes[i].text.len();
    }
    if len > MAX_DOCUMENT_BYTES {
        return Err(Resync);
    }
    let mut out = String::with_capacity(len);
    let mut at = 0;
    for i in (0..n).rev() {
        let (start, end) = spans[i];
        out.push_str(&text[at..start]);
        out.push_str(&changes[i].text);
        at = end;
    }
    out.push_str(&text[at..]);
    Ok((out, n))
}

/// Resolves positions in ascending order with one forward scan.
struct Cursor<'a> {
    text: &'a str,
    line: u32,
    line_start: usize,
    at: usize,
    units: u32,
}

impl<'a> Cursor<'a> {
    fn new(text: &'a str) -> Cursor<'a> {
        Cursor {
            text,
            line: 0,
            line_start: 0,
            at: 0,
            units: 0,
        }
    }

    /// The offset as `offset_of` gives it, and whether an edit just ahead could move it: the
    /// character lay past the line's end, or the line starts after a lone `\r`.
    fn resolve(&mut self, p: Position) -> Option<(usize, bool)> {
        let bytes = self.text.as_bytes();
        if p.line < self.line {
            return None;
        }
        while self.line < p.line {
            let rest = &bytes[self.at..];
            let i = rest.iter().position(|b| *b == b'\n' || *b == b'\r')?;
            let mut next = self.at + i + 1;
            if rest[i] == b'\r' && rest.get(i + 1) == Some(&b'\n') {
                next += 1;
            }
            (self.line, self.line_start, self.at, self.units) = (self.line + 1, next, next, 0);
        }
        if p.character < self.units {
            (self.at, self.units) = (self.line_start, 0);
        }
        let after_cr = self.line_start > 0 && bytes[self.line_start - 1] == b'\r';
        if p.character == 0 && after_cr {
            (self.at, self.units) = (self.line_start, 0);
            return Some((self.at, true));
        }
        for (i, c) in self.text[self.at..].char_indices() {
            if self.units == p.character || c == '\n' || c == '\r' {
                self.at += i;
                return Some((self.at, self.units < p.character));
            }
            self.units += c.len_utf16() as u32;
            if self.units > p.character {
                return None;
            }
        }
        self.at = self.text.len();
        Some((self.at, self.units < p.character))
    }
}

/// The byte offset of a UTF-16 position: a character past the line's end clamps to it; a line
/// past the end, or a position inside a surrogate pair, is `None`.
pub fn offset_of(text: &str, at: Position) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut start = 0;
    for _ in 0..at.line {
        let rest = &bytes[start..];
        let i = rest.iter().position(|b| *b == b'\n' || *b == b'\r')?;
        start += i + 1;
        if rest[i] == b'\r' && rest.get(i + 1) == Some(&b'\n') {
            start += 1;
        }
    }
    let mut units = 0u32;
    for (i, c) in text[start..].char_indices() {
        if units == at.character || c == '\n' || c == '\r' {
            return Some(start + i);
        }
        units += c.len_utf16() as u32;
        if units > at.character {
            return None;
        }
    }
    Some(text.len())
}
