//! A settings file's text, parsed with the spans of its values, and edits that keep the rest of
//! the text as it was.

use std::collections::HashSet;
use std::fmt;

use serde_json::{Map, Value};

use peroun_cli::mcp::{MASK, is_secret_value};

use crate::Problem;
use crate::limits::{MAX_EDITS, MAX_JSON_DEPTH, MAX_SETTINGS_BYTES};

const BOM: char = '\u{feff}';

#[derive(Clone, PartialEq)]
pub struct Doc {
    text: String,
    value: Value,
    duplicate: Option<String>,
    root: Node,
}

/// A value's byte span and, for an object or a list, its entries.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) kind: Kind,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Kind {
    Other,
    Text,
    Object(Vec<Member>),
    List(Vec<Node>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Member {
    pub(crate) key: String,
    pub(crate) key_start: usize,
    pub(crate) value: Node,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

#[derive(Clone, PartialEq)]
pub enum Edit {
    Set(Vec<String>, Value),
    Remove(Vec<String>),
    Insert(Vec<String>, usize, Value),
    RemoveAt(Vec<String>, usize),
    Move(Vec<String>, usize, usize),
}

impl fmt::Debug for Doc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Doc")
            .field("bytes", &self.text.len())
            .field("duplicate_key", &self.duplicate)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for Edit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let size = |v: &Value| v.to_string().len();
        match self {
            Edit::Set(p, v) => write!(f, "Set({}, {} bytes)", p.join("."), size(v)),
            Edit::Remove(p) => write!(f, "Remove({})", p.join(".")),
            Edit::Insert(p, i, v) => write!(f, "Insert({}, {i}, {} bytes)", p.join("."), size(v)),
            Edit::RemoveAt(p, i) => write!(f, "RemoveAt({}, {i})", p.join(".")),
            Edit::Move(p, from, to) => write!(f, "Move({}, {from}, {to})", p.join(".")),
        }
    }
}

impl Doc {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn value(&self) -> &Value {
        &self.value
    }

    /// The first key the text sets twice in one object, as a key path with secret-looking keys
    /// masked.
    pub fn duplicate_key(&self) -> Option<String> {
        self.duplicate.clone()
    }

    pub(crate) fn root(&self) -> &Node {
        &self.root
    }
}

pub fn parse(text: &str) -> Result<Doc, ParseError> {
    if text.len() > MAX_SETTINGS_BYTES {
        let message = format!("The file is larger than {MAX_SETTINGS_BYTES} bytes");
        return Err(error_at(text, 0, &message));
    }
    let start = if text.starts_with(BOM) {
        BOM.len_utf8()
    } else {
        0
    };
    let mut p = Parser {
        text,
        bytes: text.as_bytes(),
        pos: start,
        path: Vec::new(),
        duplicate: None,
    };
    p.skip_ws();
    match p.peek() {
        Some(b'{') => {}
        None => return Err(p.fail("The file is empty")),
        Some(_) => return Err(p.fail("The top level must be an object")),
    }
    let (root, value) = p.value(1)?;
    p.skip_ws();
    if p.peek().is_some() {
        return Err(p.unexpected("the end of the file after the closing brace"));
    }
    Ok(Doc {
        text: text.to_string(),
        value,
        duplicate: p.duplicate,
        root,
    })
}

fn error_at(text: &str, pos: usize, message: &str) -> ParseError {
    let mut pos = pos.min(text.len());
    while !text.is_char_boundary(pos) {
        pos -= 1;
    }
    let before = &text[..pos];
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let mut column = before[line_start..].chars().count() + 1;
    if line_start == 0 && text.starts_with(BOM) && pos > 0 {
        column -= 1;
    }
    ParseError {
        line: before.matches('\n').count() + 1,
        column,
        message: message.to_string(),
    }
}

enum Seg {
    Key(String),
    Index(usize),
}

// The path reaches the webview, so a key that looks like a secret shows as the mask.
fn path_text(path: &[Seg]) -> String {
    let mut out = String::new();
    for seg in path {
        let shown;
        let seg = match seg {
            Seg::Key(k) if is_secret_value(k) => {
                shown = Seg::Key(MASK.to_string());
                &shown
            }
            other => other,
        };
        match seg {
            Seg::Key(k) if out.is_empty() => out.push_str(k),
            Seg::Key(k) => {
                out.push('.');
                out.push_str(k);
            }
            Seg::Index(i) => out.push_str(&format!("[{i}]")),
        }
    }
    out
}

struct Parser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
    path: Vec<Seg>,
    duplicate: Option<String>,
}

type Parsed = Result<(Node, Value), ParseError>;

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn fail(&self, message: &str) -> ParseError {
        error_at(self.text, self.pos, message)
    }

    fn unexpected(&self, wanted: &str) -> ParseError {
        match self.peek() {
            None => self.fail(&format!("The text ends where {wanted} should be")),
            Some(b'/') => self.fail("Comments are not allowed in JSON"),
            Some(b'\'') => self.fail("JSON strings take double quotes"),
            Some(_) => self.fail(&format!("Expected {wanted}")),
        }
    }

    fn node(&self, start: usize, kind: Kind) -> Node {
        Node {
            start,
            end: self.pos,
            kind,
        }
    }

    fn value(&mut self, depth: usize) -> Parsed {
        let start = self.pos;
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => self.list(depth),
            Some(b'"') => {
                let text = self.string()?;
                Ok((self.node(start, Kind::Text), Value::String(text)))
            }
            Some(b't') => self.word("true", Value::Bool(true)),
            Some(b'f') => self.word("false", Value::Bool(false)),
            Some(b'n') => self.word("null", Value::Null),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(self.unexpected("a value")),
        }
    }

    fn word(&mut self, word: &str, value: Value) -> Parsed {
        if !self.text[self.pos..].starts_with(word) {
            return Err(self.fail("Expected a value"));
        }
        let start = self.pos;
        self.pos += word.len();
        Ok((self.node(start, Kind::Other), value))
    }

    fn digits(&mut self) -> Result<(), ParseError> {
        if !matches!(self.peek(), Some(b'0'..=b'9')) {
            return Err(self.fail("Expected a digit"));
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        Ok(())
    }

    fn number(&mut self) -> Parsed {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        if self.peek() == Some(b'0') {
            self.pos += 1;
        } else {
            self.digits()?;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            self.digits()?;
        }
        let value: Value = serde_json::from_str(&self.text[start..self.pos])
            .map_err(|_| error_at(self.text, start, "The number is out of range"))?;
        Ok((self.node(start, Kind::Other), value))
    }

    fn string(&mut self) -> Result<String, ParseError> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            let rest = &self.text[self.pos..];
            let plain = rest
                .find(|c: char| c == '"' || c == '\\' || c < ' ')
                .unwrap_or(rest.len());
            out.push_str(&rest[..plain]);
            self.pos += plain;
            match self.peek() {
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => self.escape(&mut out)?,
                Some(_) => return Err(self.fail("A control character in a string must be escaped")),
                None => return Err(self.fail("The string is not closed")),
            }
        }
    }

    fn escape(&mut self, out: &mut String) -> Result<(), ParseError> {
        let at = self.pos;
        self.pos += 1;
        let c = match self.peek() {
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'/') => '/',
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => {
                self.pos += 1;
                let high = self.hex4(at)?;
                let code = if (0xD800..0xDC00).contains(&high) {
                    if !self.text[self.pos..].starts_with("\\u") {
                        return Err(error_at(self.text, at, "A lone surrogate escape"));
                    }
                    self.pos += 2;
                    let low = self.hex4(at)?;
                    if !(0xDC00..0xE000).contains(&low) {
                        return Err(error_at(self.text, at, "A lone surrogate escape"));
                    }
                    0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00)
                } else {
                    high
                };
                let c = char::from_u32(code)
                    .ok_or_else(|| error_at(self.text, at, "A lone surrogate escape"))?;
                out.push(c);
                return Ok(());
            }
            _ => return Err(error_at(self.text, at, "An escape JSON does not allow")),
        };
        self.pos += 1;
        out.push(c);
        Ok(())
    }

    fn hex4(&mut self, at: usize) -> Result<u32, ParseError> {
        let digits = self.text.get(self.pos..self.pos + 4).unwrap_or("");
        let code = (digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| u32::from_str_radix(digits, 16).ok())
            .flatten()
            .ok_or_else(|| error_at(self.text, at, "A \\u escape needs four hex digits"))?;
        self.pos += 4;
        Ok(code)
    }

    fn deeper(&self, depth: usize) -> Result<(), ParseError> {
        if depth > MAX_JSON_DEPTH {
            let message = format!("The value is nested more than {MAX_JSON_DEPTH} levels deep");
            return Err(self.fail(&message));
        }
        Ok(())
    }

    fn object(&mut self, depth: usize) -> Parsed {
        self.deeper(depth)?;
        let start = self.pos;
        self.pos += 1;
        let mut members = Vec::new();
        let mut map = Map::new();
        let mut seen = HashSet::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok((self.node(start, Kind::Object(members)), Value::Object(map)));
        }
        loop {
            self.skip_ws();
            match self.peek() {
                Some(b'"') => {}
                Some(b'}') => return Err(self.fail("JSON does not allow a comma before `}`")),
                _ => return Err(self.unexpected("a key in double quotes")),
            }
            let key_start = self.pos;
            let key = self.string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(self.unexpected("a colon after the key"));
            }
            self.pos += 1;
            self.skip_ws();
            self.path.push(Seg::Key(key.clone()));
            if !seen.insert(key.clone()) && self.duplicate.is_none() {
                self.duplicate = Some(path_text(&self.path));
            }
            let (node, value) = self.value(depth + 1)?;
            self.path.pop();
            map.insert(key.clone(), value);
            members.push(Member {
                key,
                key_start,
                value: node,
            });
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok((self.node(start, Kind::Object(members)), Value::Object(map)));
                }
                _ => return Err(self.unexpected("a comma or `}`")),
            }
        }
    }

    fn list(&mut self, depth: usize) -> Parsed {
        self.deeper(depth)?;
        let start = self.pos;
        self.pos += 1;
        let mut items = Vec::new();
        let mut values = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok((self.node(start, Kind::List(items)), Value::Array(values)));
        }
        loop {
            self.skip_ws();
            if self.peek() == Some(b']') {
                return Err(self.fail("JSON does not allow a comma before `]`"));
            }
            self.path.push(Seg::Index(items.len()));
            let (node, value) = self.value(depth + 1)?;
            self.path.pop();
            items.push(node);
            values.push(value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok((self.node(start, Kind::List(items)), Value::Array(values)));
                }
                _ => return Err(self.unexpected("a comma or `]`")),
            }
        }
    }
}

pub fn apply(text: &str, edits: &[Edit]) -> Result<String, Problem> {
    if edits.len() > MAX_EDITS {
        return Err(Problem {
            path: String::new(),
            message: format!("At most {MAX_EDITS} edits go in one save"),
        });
    }
    let doc = parse(text).map_err(unreadable)?;
    if let Some(key) = doc.duplicate_key() {
        return Err(Problem {
            message: format!("This file sets `{key}` twice; edit it as text"),
            path: key,
        });
    }
    let mut expected = doc.value.clone();
    let mut out = text.to_string();
    for edit in edits {
        simulate(&mut expected, edit)?;
        out = edit_text(&out, edit)?;
    }
    let done = parse(&out).map_err(unreadable)?;
    if done.value != expected || done.duplicate.is_some() {
        return Err(Problem {
            path: String::new(),
            message: "The edit would change more than it names".to_string(),
        });
    }
    Ok(out)
}

fn unreadable(e: ParseError) -> Problem {
    Problem {
        path: String::new(),
        message: format!("Line {}, column {}: {}", e.line, e.column, e.message),
    }
}

fn refuse(path: &[String], why: &str) -> Problem {
    let shown = path.join(".");
    Problem {
        message: format!("`{shown}` {why}"),
        path: shown,
    }
}

const NOT_SET: &str = "is not set";
const NO_ITEM: &str = "names no item of its list";
const NOT_CONTAINER: &str = "goes through a value that is neither an object nor a list";
const NOT_LIST: &str = "is not a list";

fn nest(keys: &[String], value: &Value) -> Value {
    keys.iter().rev().fold(value.clone(), |inner, key| {
        let mut map = Map::new();
        map.insert(key.clone(), inner);
        Value::Object(map)
    })
}

fn index(path: &[String], seg: &str, len: usize) -> Result<usize, Problem> {
    seg.parse::<usize>()
        .ok()
        .filter(|i| *i < len)
        .ok_or_else(|| refuse(path, NO_ITEM))
}

fn value_at<'v>(
    root: &'v mut Value,
    at: &[String],
    path: &[String],
) -> Result<&'v mut Value, Problem> {
    let mut cur = root;
    for seg in at {
        cur = match cur {
            Value::Object(map) => map.get_mut(seg).ok_or_else(|| refuse(path, NOT_SET))?,
            Value::Array(items) => {
                let i = index(path, seg, items.len())?;
                &mut items[i]
            }
            _ => return Err(refuse(path, NOT_CONTAINER)),
        };
    }
    Ok(cur)
}

fn list_at<'v>(root: &'v mut Value, path: &[String]) -> Result<&'v mut Vec<Value>, Problem> {
    match value_at(root, path, path)? {
        Value::Array(items) => Ok(items),
        _ => Err(refuse(path, NOT_LIST)),
    }
}

fn simulate(root: &mut Value, edit: &Edit) -> Result<(), Problem> {
    match edit {
        Edit::Set(path, value) => {
            if path.is_empty() {
                return Err(refuse(path, "names the whole file"));
            }
            let mut cur = root;
            for (i, seg) in path.iter().enumerate() {
                cur = match cur {
                    Value::Object(map) => {
                        if !map.contains_key(seg) {
                            map.insert(seg.clone(), nest(&path[i + 1..], value));
                            return Ok(());
                        }
                        map.get_mut(seg).ok_or_else(|| refuse(path, NOT_SET))?
                    }
                    Value::Array(items) => {
                        let i = index(path, seg, items.len())?;
                        &mut items[i]
                    }
                    _ => return Err(refuse(path, NOT_CONTAINER)),
                };
            }
            *cur = value.clone();
        }
        Edit::Remove(path) => {
            let Some((last, at)) = path.split_last() else {
                return Err(refuse(path, "names the whole file"));
            };
            match value_at(root, at, path)? {
                Value::Object(map) => {
                    map.shift_remove(last)
                        .ok_or_else(|| refuse(path, NOT_SET))?;
                }
                Value::Array(items) => {
                    let i = index(path, last, items.len())?;
                    items.remove(i);
                }
                _ => return Err(refuse(path, NOT_CONTAINER)),
            }
        }
        Edit::Insert(path, at, value) => {
            let items = list_at(root, path)?;
            if *at > items.len() {
                return Err(refuse(path, NO_ITEM));
            }
            items.insert(*at, value.clone());
        }
        Edit::RemoveAt(path, at) => {
            let items = list_at(root, path)?;
            if *at >= items.len() {
                return Err(refuse(path, NO_ITEM));
            }
            items.remove(*at);
        }
        Edit::Move(path, from, to) => {
            let items = list_at(root, path)?;
            if *from >= items.len() || *to >= items.len() {
                return Err(refuse(path, NO_ITEM));
            }
            let item = items.remove(*from);
            items.insert(*to, item);
        }
    }
    Ok(())
}

/// The line end and the indentation unit the lines an edit adds take.
struct Style {
    nl: &'static str,
    unit: &'static str,
}

impl Style {
    fn of(text: &str) -> Style {
        let bytes = text.as_bytes();
        let crlf = text.contains("\r\n");
        let bare = (0..bytes.len()).any(|i| bytes[i] == b'\n' && (i == 0 || bytes[i - 1] != b'\r'));
        let unit = text
            .split('\n')
            .find_map(|line| {
                let rest = line.trim_start_matches([' ', '\t']);
                let lead = &line[..line.len() - rest.len()];
                if lead.is_empty() || rest.trim().is_empty() {
                    None
                } else if lead.starts_with('\t') {
                    Some("\t")
                } else if lead.len() % 4 == 0 {
                    Some("    ")
                } else {
                    Some("  ")
                }
            })
            .unwrap_or("  ");
        Style {
            nl: if crlf && !bare { "\r\n" } else { "\n" },
            unit,
        }
    }

    /// `value` as JSON: on one line without an indentation, else one entry per line.
    fn write(&self, value: &Value, indent: Option<&str>) -> String {
        match indent {
            None => value.to_string(),
            Some(indent) => {
                let mut out = String::new();
                self.pretty(value, indent, &mut out);
                out
            }
        }
    }

    fn pretty(&self, value: &Value, indent: &str, out: &mut String) {
        let inner = format!("{indent}{}", self.unit);
        let (open, close) = match value {
            Value::Object(map) if !map.is_empty() => ('{', '}'),
            Value::Array(items) if !items.is_empty() => ('[', ']'),
            other => return out.push_str(&other.to_string()),
        };
        out.push(open);
        let entry = |i: usize, out: &mut String| {
            if i > 0 {
                out.push(',');
            }
            out.push_str(self.nl);
            out.push_str(&inner);
        };
        match value {
            Value::Object(map) => {
                for (i, (key, v)) in map.iter().enumerate() {
                    entry(i, out);
                    out.push_str(&Value::String(key.clone()).to_string());
                    out.push_str(": ");
                    self.pretty(v, &inner, out);
                }
            }
            Value::Array(items) => {
                for (i, v) in items.iter().enumerate() {
                    entry(i, out);
                    self.pretty(v, &inner, out);
                }
            }
            _ => {}
        }
        out.push_str(self.nl);
        out.push_str(indent);
        out.push(close);
    }
}

fn line_start(text: &str, pos: usize) -> usize {
    text[..pos].rfind('\n').map_or(0, |i| i + 1)
}

fn line_indent(text: &str, pos: usize) -> &str {
    let line = &text[line_start(text, pos)..pos];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

fn starts_line(text: &str, pos: usize) -> bool {
    text[line_start(text, pos)..pos]
        .bytes()
        .all(|b| b == b' ' || b == b'\t')
}

/// The byte after the line end that follows `pos`, when only spaces and tabs come between.
fn after_line_end(text: &str, pos: usize) -> Option<usize> {
    let rest = &text[pos..];
    let blank = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    let tail = &rest[blank..];
    let end = if tail.starts_with("\r\n") {
        2
    } else if tail.starts_with('\n') {
        1
    } else {
        return None;
    };
    Some(pos + blank + end)
}

fn splice(text: &str, from: usize, to: usize, with: &str) -> String {
    let mut out = String::with_capacity(text.len() + with.len());
    out.push_str(&text[..from]);
    out.push_str(with);
    out.push_str(&text[to..]);
    out
}

/// Each entry's span: from its key (or the item) to the end of its value.
fn entries(node: &Node) -> Vec<(usize, usize)> {
    match &node.kind {
        Kind::Object(members) => members.iter().map(|m| (m.key_start, m.value.end)).collect(),
        Kind::List(items) => items.iter().map(|i| (i.start, i.end)).collect(),
        _ => Vec::new(),
    }
}

type Raw<'a> = &'a dyn Fn(Option<&str>) -> String;

/// Puts an entry at `at` of an object or a list, on its own line when its siblings have theirs.
fn insert_entry(
    text: &str,
    st: &Style,
    node: &Node,
    at: usize,
    raw: Raw<'_>,
    sep: Option<&str>,
) -> String {
    let spans = entries(node);
    let n = spans.len();
    if n == 0 {
        let outer = line_indent(text, node.start);
        let inner = format!("{outer}{}", st.unit);
        let body = format!("{nl}{inner}{}{nl}{outer}", raw(Some(&inner)), nl = st.nl);
        return splice(text, node.start + 1, node.end - 1, &body);
    }
    let near = spans[at.min(n - 1)].0;
    if starts_line(text, near) {
        let indent = line_indent(text, near);
        if at < n {
            let pos = line_start(text, near);
            splice(
                text,
                pos,
                pos,
                &format!("{indent}{},{}", raw(Some(indent)), st.nl),
            )
        } else {
            let pos = spans[n - 1].1;
            splice(
                text,
                pos,
                pos,
                &format!(",{}{indent}{}", st.nl, raw(Some(indent))),
            )
        }
    } else {
        let own = (n >= 2).then(|| &text[spans[0].1..spans[1].0]);
        let sep = sep.or(own).unwrap_or(", ");
        if at < n {
            let pos = spans[at].0;
            splice(text, pos, pos, &format!("{}{sep}", raw(None)))
        } else {
            let pos = spans[n - 1].1;
            splice(text, pos, pos, &format!("{sep}{}", raw(None)))
        }
    }
}

/// Takes an entry out with its comma and the whitespace of its line.
fn remove_entry(text: &str, node: &Node, at: usize) -> String {
    let spans = entries(node);
    let (start, end) = spans[at];
    if spans.len() == 1 {
        return match after_line_end(text, end) {
            Some(after) if starts_line(text, start) => {
                splice(text, line_start(text, start), after, "")
            }
            _ => splice(text, start, end, ""),
        };
    }
    if at + 1 < spans.len() {
        let next = spans[at + 1].0;
        if starts_line(text, start) && starts_line(text, next) {
            splice(text, line_start(text, start), line_start(text, next), "")
        } else {
            splice(text, start, next, "")
        }
    } else {
        splice(text, spans[at - 1].1, end, "")
    }
}

fn node_at<'n>(root: &'n Node, path: &[String], at: &[String]) -> Result<&'n Node, Problem> {
    let mut node = root;
    for seg in at {
        node = match &node.kind {
            Kind::Object(members) => {
                let found = members.iter().rev().find(|m| &m.key == seg);
                &found.ok_or_else(|| refuse(path, NOT_SET))?.value
            }
            Kind::List(items) => &items[index(path, seg, items.len())?],
            _ => return Err(refuse(path, NOT_CONTAINER)),
        };
    }
    Ok(node)
}

fn list_node<'n>(root: &'n Node, path: &[String]) -> Result<(&'n Node, usize), Problem> {
    let node = node_at(root, path, path)?;
    match &node.kind {
        Kind::List(items) => Ok((node, items.len())),
        _ => Err(refuse(path, NOT_LIST)),
    }
}

fn edit_text(text: &str, edit: &Edit) -> Result<String, Problem> {
    let doc = parse(text).map_err(unreadable)?;
    let st = Style::of(text);
    let root = &doc.root;
    match edit {
        Edit::Set(path, value) => set_text(text, &st, root, path, value),
        Edit::Remove(path) => {
            let Some((last, at)) = path.split_last() else {
                return Err(refuse(path, "names the whole file"));
            };
            let parent = node_at(root, path, at)?;
            let i = match &parent.kind {
                Kind::Object(members) => members
                    .iter()
                    .rposition(|m| &m.key == last)
                    .ok_or_else(|| refuse(path, NOT_SET))?,
                Kind::List(items) => index(path, last, items.len())?,
                _ => return Err(refuse(path, NOT_CONTAINER)),
            };
            Ok(remove_entry(text, parent, i))
        }
        Edit::Insert(path, at, value) => {
            let (list, n) = list_node(root, path)?;
            if *at > n {
                return Err(refuse(path, NO_ITEM));
            }
            let raw = |indent: Option<&str>| st.write(value, indent);
            Ok(insert_entry(text, &st, list, *at, &raw, None))
        }
        Edit::RemoveAt(path, at) => {
            let (list, n) = list_node(root, path)?;
            if *at >= n {
                return Err(refuse(path, NO_ITEM));
            }
            Ok(remove_entry(text, list, *at))
        }
        Edit::Move(path, from, to) => {
            let (list, n) = list_node(root, path)?;
            if *from >= n || *to >= n {
                return Err(refuse(path, NO_ITEM));
            }
            if from == to {
                return Ok(text.to_string());
            }
            let spans = entries(list);
            let item = &text[spans[*from].0..spans[*from].1];
            let sep = (n >= 2).then(|| &text[spans[0].1..spans[1].0]);
            let without = remove_entry(text, list, *from);
            let doc = parse(&without).map_err(unreadable)?;
            let (list, _) = list_node(&doc.root, path)?;
            let raw = |_: Option<&str>| item.to_string();
            Ok(insert_entry(&without, &st, list, *to, &raw, sep))
        }
    }
}

fn set_text(
    text: &str,
    st: &Style,
    root: &Node,
    path: &[String],
    value: &Value,
) -> Result<String, Problem> {
    if path.is_empty() {
        return Err(refuse(path, "names the whole file"));
    }
    let mut node = root;
    let mut entry = root.start;
    for (i, seg) in path.iter().enumerate() {
        match &node.kind {
            Kind::Object(members) => match members.iter().rev().find(|m| &m.key == seg) {
                Some(m) => (entry, node) = (m.key_start, &m.value),
                None => {
                    let nested = nest(&path[i + 1..], value);
                    let key = Value::String(seg.clone()).to_string();
                    let raw =
                        |indent: Option<&str>| format!("{key}: {}", st.write(&nested, indent));
                    return Ok(insert_entry(text, st, node, members.len(), &raw, None));
                }
            },
            Kind::List(items) => {
                let item = &items[index(path, seg, items.len())?];
                (entry, node) = (item.start, item);
            }
            _ => return Err(refuse(path, NOT_CONTAINER)),
        }
    }
    let indent = starts_line(text, entry).then(|| line_indent(text, entry));
    Ok(splice(text, node.start, node.end, &st.write(value, indent)))
}
