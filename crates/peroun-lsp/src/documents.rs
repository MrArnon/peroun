//! The client's copy of each open document's text.

use crate::types::{Position, TextChange};

pub const MAX_DOCUMENT_BYTES: usize = 10_485_760;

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
        let mut text: Option<String> = None;
        for change in changes {
            let current = text.as_deref().unwrap_or(&self.text);
            let Some(range) = change.range else {
                if change.text.len() > MAX_DOCUMENT_BYTES {
                    return Err(Resync);
                }
                text = Some(change.text.clone());
                continue;
            };
            let start = offset_of(current, range.start).ok_or(Resync)?;
            let end = offset_of(current, range.end).ok_or(Resync)?;
            if end < start || current.len() - (end - start) + change.text.len() > MAX_DOCUMENT_BYTES
            {
                return Err(Resync);
            }
            let mut next = String::with_capacity(current.len() - (end - start) + change.text.len());
            next.push_str(&current[..start]);
            next.push_str(&change.text);
            next.push_str(&current[end..]);
            text = Some(next);
        }
        if let Some(text) = text {
            self.text = text;
        }
        Ok(())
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
