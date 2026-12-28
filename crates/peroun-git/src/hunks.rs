//! A hunk's changes (its runs of removed and added lines), each with a fingerprint, and the
//! text with one change taken back.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{DiffLine, Hunk};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevertError {
    Moved,
    NewFile,
    Binary,
}

/// One run of a hunk; the fingerprint is hex SHA-256.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub index: u32,
    pub old_start: u32,
    pub new_start: u32,
    pub removed: u32,
    pub added: u32,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRef {
    pub old_start: u32,
    pub new_start: u32,
    pub fingerprint: String,
}

/// The hunk's runs: removed lines, then the added lines after them, between context lines.
pub fn changes(hunk: &Hunk) -> Vec<Change> {
    let lines = &hunk.lines;
    // With no lines on a side, git's start is the line before; otherwise the first line.
    let before = |start: u32, count: u32| {
        if count == 0 {
            start
        } else {
            start.saturating_sub(1)
        }
    };
    let mut old_pos = before(hunk.old_start, hunk.old_lines);
    let mut new_pos = before(hunk.new_start, hunk.new_lines);
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        match lines[i].op {
            ' ' => {
                old_pos += 1;
                new_pos += 1;
                i += 1;
                continue;
            }
            '-' | '+' => {}
            _ => {
                i += 1;
                continue;
            }
        }
        let mut d = i;
        while d < lines.len() && lines[d].op == '-' {
            d += 1;
        }
        let mut a = d;
        while a < lines.len() && lines[a].op == '+' {
            a += 1;
        }
        let removed = count(d - i);
        let added = count(a - d);
        let old_start = if removed > 0 {
            lines[i].old_no.unwrap_or(old_pos + 1)
        } else {
            old_pos
        };
        let new_start = if added > 0 {
            lines[d].new_no.unwrap_or(new_pos + 1)
        } else {
            new_pos
        };
        out.push(Change {
            index: count(i),
            old_start,
            new_start,
            removed,
            added,
            fingerprint: fingerprint(old_start, &lines[i..a]),
        });
        old_pos += removed;
        new_pos += added;
        i = a;
    }
    out
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn fingerprint(old_start: u32, run: &[DiffLine]) -> String {
    let mut text = old_start.to_string();
    for line in run {
        text.push('\n');
        text.push(line.op);
        text.push_str(&line.text);
    }
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `text` with the run of `hunk` that has `change`'s fingerprint put back as the old side has it;
/// every other line stays byte for byte.
pub fn revert_text(text: &str, hunk: &Hunk, change: &ChangeRef) -> Result<String, RevertError> {
    if hunk.old_start == 0 && hunk.old_lines == 0 {
        return Err(RevertError::NewFile);
    }
    let run = changes(hunk)
        .into_iter()
        .find(|c| c.fingerprint == change.fingerprint)
        .ok_or(RevertError::Moved)?;
    let first = usize::try_from(run.index).map_err(|_| RevertError::Moved)?;
    let removed = &hunk.lines[first..first + run.removed as usize];
    let added = &hunk.lines[first + removed.len()..first + removed.len() + run.added as usize];

    let mut lines: Vec<(&str, &str)> = text.split_inclusive('\n').map(split_end).collect();
    let eol = lines
        .iter()
        .map(|(_, end)| *end)
        .find(|end| !end.is_empty())
        .unwrap_or("\n");
    let at = if added.is_empty() {
        run.new_start as usize
    } else {
        (run.new_start as usize)
            .checked_sub(1)
            .ok_or(RevertError::Moved)?
    };
    let to = at + added.len();
    if to > lines.len()
        || !lines[at..to]
            .iter()
            .zip(added)
            .all(|((body, _), line)| *body == line.text)
    {
        return Err(RevertError::Moved);
    }

    // The last line of both sides: its end is the old side's, which git shows only by
    // removing and adding a line of the same text.
    let old_last = hunk.lines[first + removed.len() + added.len()..]
        .iter()
        .all(|l| l.op != ' ' && l.op != '-');
    let mut last_end = eol;
    if old_last && !removed.is_empty() && to == lines.len() {
        let text_end = lines.last().map_or("", |(_, end)| *end);
        match (removed.last(), added.last()) {
            (Some(old), Some(new)) if old.text == new.text => {
                last_end = if text_end.is_empty() { eol } else { "" };
            }
            (_, Some(_)) => last_end = if text_end.is_empty() { "" } else { eol },
            (_, None) => {
                if let Some(line) = lines.last_mut().filter(|(_, end)| end.is_empty()) {
                    line.1 = eol;
                }
            }
        }
    }

    let restored = removed.iter().enumerate().map(|(k, line)| {
        let end = if k + 1 == removed.len() {
            last_end
        } else {
            eol
        };
        (line.text.as_str(), end)
    });
    lines.splice(at..to, restored.collect::<Vec<_>>());
    Ok(lines.iter().flat_map(|(body, end)| [*body, *end]).collect())
}

fn split_end(line: &str) -> (&str, &str) {
    if let Some(body) = line.strip_suffix("\r\n") {
        (body, "\r\n")
    } else if let Some(body) = line.strip_suffix('\n') {
        (body, "\n")
    } else {
        (line, "")
    }
}
