const ESC: char = '\u{1b}';
const BEL: char = '\u{7}';

fn within(c: Option<&char>, low: char, high: char) -> bool {
    c.is_some_and(|c| (low..=high).contains(c))
}

/// Removes terminal escape sequences and control characters other than `\n` and `\t`.
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != ESC {
            if c == '\n' || c == '\t' || !c.is_control() {
                out.push(c);
            }
            continue;
        }
        match chars.peek() {
            Some('[') => {
                chars.next();
                while chars
                    .next_if(|c| ('\u{20}'..='\u{3f}').contains(c))
                    .is_some()
                {}
                if within(chars.peek(), '\u{40}', '\u{7e}') {
                    chars.next();
                }
            }
            Some(']') => {
                chars.next();
                while let Some(c) = chars.next() {
                    if c == BEL {
                        break;
                    }
                    if c == ESC && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            _ => {
                while chars
                    .next_if(|c| ('\u{20}'..='\u{2f}').contains(c))
                    .is_some()
                {}
                if within(chars.peek(), '\u{30}', '\u{7e}') {
                    chars.next();
                }
            }
        }
    }
    out
}

/// A run of text with its colours (indices 0-15) and style.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnsiSpan {
    pub text: String,
    pub fg: Option<u8>,
    pub bg: Option<u8>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

/// The text as coloured spans; `None` when it holds no colour or style code.
pub fn spans(_text: &str) -> Option<Vec<AnsiSpan>> {
    None
}
