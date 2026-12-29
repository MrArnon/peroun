//! Line diffs of two texts with git's context and hunk headers.

use super::types::MAX_FUNC_CONTEXT_BYTES;
use crate::changes::{DiffOp, Hunk};

// Lines of context around each change, as git shows them.
const CONTEXT: usize = 3;
// The most cells the line table may take before the diff is shown as too large.
const MAX_DIFF_CELLS: usize = 4_000_000;

// A line as shown: without its line end, so a last line without one still differs.
fn shown_line(line: &str) -> String {
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.strip_suffix('\r').unwrap_or(line).to_string()
}

/// The hunks between two texts by their longest common lines, with git's context and headers;
/// `None` when the changed middle is too large to compare.
pub fn line_diff(old: &str, new: &str) -> Option<Vec<Hunk>> {
    let a: Vec<&str> = old.split_inclusive('\n').collect();
    let b: Vec<&str> = new.split_inclusive('\n').collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (mid_a, mid_b) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let cells = (mid_a.len() + 1).checked_mul(mid_b.len() + 1)?;
    if cells > MAX_DIFF_CELLS {
        return None;
    }
    let width = mid_b.len() + 1;
    let mut table = vec![0u32; cells];
    for i in (0..mid_a.len()).rev() {
        for j in (0..mid_b.len()).rev() {
            table[i * width + j] = if mid_a[i] == mid_b[j] {
                table[(i + 1) * width + j + 1] + 1
            } else {
                table[(i + 1) * width + j].max(table[i * width + j + 1])
            };
        }
    }
    let mut ops: Vec<(DiffOp, &str)> = a[..head].iter().map(|l| (DiffOp::Context, *l)).collect();
    let (mut i, mut j) = (0, 0);
    while i < mid_a.len() || j < mid_b.len() {
        if i < mid_a.len() && j < mid_b.len() && mid_a[i] == mid_b[j] {
            ops.push((DiffOp::Context, mid_a[i]));
            (i, j) = (i + 1, j + 1);
        } else if j == mid_b.len()
            || (i < mid_a.len() && table[(i + 1) * width + j] >= table[i * width + j + 1])
        {
            ops.push((DiffOp::Removed, mid_a[i]));
            i += 1;
        } else {
            ops.push((DiffOp::Added, mid_b[j]));
            j += 1;
        }
    }
    ops.extend(a[a.len() - tail..].iter().map(|l| (DiffOp::Context, *l)));
    Some(hunks_of(&ops, &a))
}

fn hunks_of(ops: &[(DiffOp, &str)], old_text: &[&str]) -> Vec<Hunk> {
    let changed: Vec<usize> = (0..ops.len())
        .filter(|&k| ops[k].0 != DiffOp::Context)
        .collect();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for k in changed {
        let (from, to) = (k.saturating_sub(CONTEXT), (k + CONTEXT + 1).min(ops.len()));
        match spans.last_mut() {
            Some(last) if from <= last.1 => last.1 = to,
            _ => spans.push((from, to)),
        }
    }
    let (mut old_no, mut new_no, mut at) = (1u32, 1u32, 0usize);
    let mut out = Vec::new();
    for (from, to) in spans {
        for (op, _) in &ops[at..from] {
            old_no += u32::from(*op != DiffOp::Added);
            new_no += u32::from(*op != DiffOp::Removed);
        }
        let (old_start, new_start) = (old_no, new_no);
        let mut lines = Vec::new();
        for (op, text) in &ops[from..to] {
            let old = (*op != DiffOp::Added).then_some(old_no);
            let new = (*op != DiffOp::Removed).then_some(new_no);
            old_no += u32::from(old.is_some());
            new_no += u32::from(new.is_some());
            lines.push(peroun_git::DiffLine {
                op: match op {
                    DiffOp::Context => ' ',
                    DiffOp::Removed => '-',
                    DiffOp::Added => '+',
                },
                text: shown_line(text),
                old_no: old,
                new_no: new,
            });
        }
        let (old_lines, new_lines) = (old_no - old_start, new_no - new_start);
        let start = |s: u32, n: u32| if n == 0 { s - 1 } else { s };
        let range = |s: u32, n: u32| match n {
            1 => format!("{s}"),
            _ => format!("{},{n}", start(s, n)),
        };
        let mut header = format!(
            "@@ -{} +{} @@",
            range(old_start, old_lines),
            range(new_start, new_lines)
        );
        if let Some(context) = function_context(old_text, old_start as usize - 1) {
            header.push(' ');
            header.push_str(&context);
        }
        out.push(Hunk::from(peroun_git::Hunk {
            id: String::new(),
            old_start: start(old_start, old_lines),
            old_lines,
            new_start: start(new_start, new_lines),
            new_lines,
            header,
            lines,
        }));
        at = to;
    }
    out
}

/// The hunk header's function context for a hunk starting at `first`, as git finds it.
pub fn function_context(old_lines: &[&str], first: usize) -> Option<String> {
    let heading = |l: &&&str| {
        l.bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_' || b == b'$')
    };
    let line = old_lines.get(..first)?.iter().rev().find(heading)?;
    let trim = |s: &str| {
        s.trim_end_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c'])
            .len()
    };
    let mut end = trim(line).min(MAX_FUNC_CONTEXT_BYTES);
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    // git cuts first and trims again, so a cut can expose more trailing whitespace.
    Some(line[..trim(&line[..end])].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_ending_in_whitespace_is_trimmed_again() {
        let line = format!("f{} tail", "x".repeat(MAX_FUNC_CONTEXT_BYTES - 2));
        let got = function_context(&[line.as_str(), "body"], 1).unwrap();
        assert_eq!(got, line[..MAX_FUNC_CONTEXT_BYTES - 1]);
    }
}
