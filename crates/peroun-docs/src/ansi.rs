use crate::limits::{ANSI_RGB, MAX_SPANS};

const ESC: char = '\u{1b}';
const BEL: char = '\u{7}';

fn within(c: Option<char>, low: char, high: char) -> bool {
    c.is_some_and(|c| (low..=high).contains(&c))
}

/// A character of text, or the parameters of a sequence that sets colours and styles.
enum Piece<'a> {
    Char(char),
    Sgr(&'a str),
}

/// Walks the text with every escape sequence removed, as `strip_ansi` removes them.
fn scan<'a>(text: &'a str, mut on: impl FnMut(Piece<'a>)) {
    let mut chars = text.char_indices().peekable();
    let next_at = |chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>| {
        chars.peek().map_or(text.len(), |&(at, _)| at)
    };
    while let Some((_, c)) = chars.next() {
        if c != ESC {
            on(Piece::Char(c));
            continue;
        }
        match chars.peek().map(|&(_, c)| c) {
            Some('[') => {
                chars.next();
                let start = next_at(&mut chars);
                while chars
                    .next_if(|&(_, c)| ('\u{20}'..='\u{3f}').contains(&c))
                    .is_some()
                {}
                let end = next_at(&mut chars);
                if within(chars.peek().map(|&(_, c)| c), '\u{40}', '\u{7e}') {
                    let params = &text[start..end];
                    let sgr = chars.next().is_some_and(|(_, c)| c == 'm')
                        && params
                            .bytes()
                            .all(|b| b.is_ascii_digit() || b == b';' || b == b':');
                    if sgr {
                        on(Piece::Sgr(params));
                    }
                }
            }
            Some(']') => {
                chars.next();
                while let Some((_, c)) = chars.next() {
                    if c == BEL {
                        break;
                    }
                    if c == ESC && chars.peek().map(|&(_, c)| c) == Some('\\') {
                        chars.next();
                        break;
                    }
                }
            }
            _ => {
                while chars
                    .next_if(|&(_, c)| ('\u{20}'..='\u{2f}').contains(&c))
                    .is_some()
                {}
                if within(chars.peek().map(|&(_, c)| c), '\u{30}', '\u{7e}') {
                    chars.next();
                }
            }
        }
    }
}

fn kept(c: char, keep_cr: bool) -> bool {
    c == '\n' || c == '\t' || (keep_cr && c == '\r') || !c.is_control()
}

/// Removes terminal escape sequences and control characters other than `\n` and `\t`.
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    scan(text, |piece| {
        if let Piece::Char(c) = piece
            && kept(c, false)
        {
            out.push(c);
        }
    });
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
pub fn spans(text: &str) -> Option<Vec<AnsiSpan>> {
    split(text, true).spans
}

pub(crate) struct Split {
    pub(crate) text: String,
    pub(crate) spans: Option<Vec<AnsiSpan>>,
    /// The text set colours or styles but passed `MAX_SPANS` spans.
    pub(crate) over: bool,
}

/// The text without escape sequences and, when it sets colours or styles, its spans; `\r` is
/// kept with `keep_cr`, as stream text keeps it.
pub(crate) fn split(text: &str, keep_cr: bool) -> Split {
    let mut plain = String::with_capacity(text.len());
    let mut spans: Vec<AnsiSpan> = Vec::new();
    let (mut style, mut styled, mut over) = (Style::default(), false, false);
    scan(text, |piece| match piece {
        Piece::Sgr(params) => {
            styled = true;
            style.apply(params);
        }
        Piece::Char(c) if kept(c, keep_cr) => {
            plain.push(c);
            if over {
                return;
            }
            if let Some(last) = spans.last_mut().filter(|last| style.of(last)) {
                last.text.push(c);
            } else if spans.len() < MAX_SPANS {
                spans.push(style.span(c));
            } else {
                over = true;
                spans = Vec::new();
            }
        }
        Piece::Char(_) => {}
    });
    Split {
        text: plain,
        spans: (styled && !over).then_some(spans),
        over,
    }
}

/// The spans cut to their first `len` bytes of text, which end at a character boundary.
pub(crate) fn cut_spans(spans: &mut Vec<AnsiSpan>, len: usize) {
    let mut seen = 0;
    let mut keep = spans.len();
    for (index, span) in spans.iter_mut().enumerate() {
        if seen + span.text.len() >= len {
            span.text.truncate(len - seen);
            keep = if span.text.is_empty() {
                index
            } else {
                index + 1
            };
            break;
        }
        seen += span.text.len();
    }
    spans.truncate(keep);
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Style {
    fg: Option<u8>,
    bg: Option<u8>,
    bold: bool,
    italic: bool,
    underline: bool,
}

impl Style {
    fn of(&self, span: &AnsiSpan) -> bool {
        (span.fg, span.bg, span.bold, span.italic, span.underline)
            == (self.fg, self.bg, self.bold, self.italic, self.underline)
    }

    fn span(&self, c: char) -> AnsiSpan {
        AnsiSpan {
            text: c.to_string(),
            fg: self.fg,
            bg: self.bg,
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
        }
    }

    fn apply(&mut self, params: &str) {
        let mut codes = params.split(';');
        while let Some(code) = codes.next() {
            if code.contains(':') {
                self.apply_sub(code);
                continue;
            }
            let Ok(code) = number(code) else { continue };
            match code {
                0 => *self = Style::default(),
                1 => self.bold = true,
                22 => self.bold = false,
                3 => self.italic = true,
                23 => self.italic = false,
                4 => self.underline = true,
                24 => self.underline = false,
                30..=37 => self.fg = Some(code as u8 - 30),
                90..=97 => self.fg = Some(code as u8 - 90 + 8),
                39 => self.fg = None,
                40..=47 => self.bg = Some(code as u8 - 40),
                100..=107 => self.bg = Some(code as u8 - 100 + 8),
                49 => self.bg = None,
                38 | 48 => {
                    let Some(colour) = extended(&mut codes) else {
                        return;
                    };
                    self.set(code, colour);
                }
                _ => {}
            }
        }
    }

    /// One code with `:` sub-parameters, as in `38:5:196`, `38:2::0:0:255` or `4:3`.
    fn apply_sub(&mut self, code: &str) {
        let mut parts = code.split(':');
        match parts.next().map(number) {
            Some(Ok(code @ (38 | 48))) => {
                let rest: Vec<&str> = parts.collect();
                let rest = match rest.first().map(|kind| number(kind)) {
                    Some(Ok(2)) if rest.len() == 5 => [&rest[..1], &rest[2..]].concat(),
                    _ => rest,
                };
                if let Some(colour) = extended(&mut rest.into_iter()) {
                    self.set(code, colour);
                }
            }
            Some(Ok(4)) => self.underline = parts.next().map(number) != Some(Ok(0)),
            _ => {}
        }
    }

    fn set(&mut self, code: u32, colour: Option<u8>) {
        if code == 38 {
            self.fg = colour.or(self.fg);
        } else {
            self.bg = colour.or(self.bg);
        }
    }
}

fn number(code: &str) -> Result<u32, std::num::ParseIntError> {
    if code.is_empty() { Ok(0) } else { code.parse() }
}

/// The colour after `38` or `48`: `None` outside when its codes are missing, `Some(None)` when
/// they are out of range.
fn extended<'a>(codes: &mut impl Iterator<Item = &'a str>) -> Option<Option<u8>> {
    let byte =
        |code: Option<&str>| code.map(|code| number(code).ok().and_then(|n| u8::try_from(n).ok()));
    match number(codes.next()?) {
        Ok(5) => Some(byte(codes.next())?.map(indexed)),
        Ok(2) => {
            let (r, g, b) = (
                byte(codes.next())?,
                byte(codes.next())?,
                byte(codes.next())?,
            );
            Some(r.zip(g).zip(b).map(|((r, g), b)| nearest([r, g, b])))
        }
        _ => None,
    }
}

/// A 256-colour index as one of the 16 standard colours.
fn indexed(code: u8) -> u8 {
    if code < 16 {
        return code;
    }
    let rgb = if code >= 232 {
        let grey = 8 + 10 * (code - 232);
        [grey, grey, grey]
    } else {
        let level = |step: u8| if step == 0 { 0 } else { 55 + 40 * step };
        let cube = code - 16;
        [level(cube / 36), level(cube / 6 % 6), level(cube % 6)]
    };
    nearest(rgb)
}

/// The nearest standard colour by squared distance, the first of equal distances.
fn nearest(rgb: [u8; 3]) -> u8 {
    let distance = |standard: &[u8; 3]| -> u32 {
        (0..3)
            .map(|channel| u32::from(rgb[channel].abs_diff(standard[channel])).pow(2))
            .sum()
    };
    let mut best = 0;
    for (index, standard) in ANSI_RGB.iter().enumerate() {
        if distance(standard) < distance(&ANSI_RGB[best]) {
            best = index;
        }
    }
    best as u8
}
