//! The front matter of a Markdown item.

use std::fmt;

use crate::limits::{MAX_FRONT_MATTER_BYTES, MAX_FRONT_MATTER_FIELDS};
use crate::{ItemKind, Problem};

#[derive(Clone, PartialEq, Eq)]
pub struct FrontMatter {
    pub fields: Vec<(String, String)>,
    /// The byte offset where the body starts.
    pub body_start: usize,
}

impl fmt::Debug for FrontMatter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let fields: Vec<(&str, usize)> = self
            .fields
            .iter()
            .map(|(k, v)| (k.as_str(), v.len()))
            .collect();
        f.debug_struct("FrontMatter")
            .field("fields", &fields)
            .field("body_start", &self.body_start)
            .finish()
    }
}

/// A closed front matter block, read leniently: `error` holds the first rule it breaks.
pub(crate) struct Block {
    pub(crate) fields: Vec<(String, String)>,
    /// Each top-level field's lines, its nested and list lines included.
    pub(crate) lines: Vec<(String, String)>,
    pub(crate) body_start: usize,
    /// The byte range of the lines between the two `---` lines.
    pub(crate) inner: (usize, usize),
    pub(crate) error: Option<String>,
    /// A node starts with an anchor, an alias or a tag, so one field's value may live in
    /// another field's lines.
    pub(crate) refs: bool,
}

impl Block {
    /// Whether each field's lines hold all of its value.
    pub(crate) fn whole(&self) -> bool {
        self.error.is_none() && !self.refs
    }
}

pub(crate) enum Fault {
    Unclosed,
    TooLarge,
}

const UNCLOSED: &str = "The front matter is not closed with a `---` line";

pub fn front_matter(text: &str) -> Result<Option<FrontMatter>, String> {
    match read(text) {
        Ok(None) => Ok(None),
        Ok(Some(Block {
            error: Some(error), ..
        })) => Err(error),
        Ok(Some(block)) => Ok(Some(FrontMatter {
            fields: block.fields,
            body_start: block.body_start,
        })),
        Err(fault) => Err(fault_text(&fault)),
    }
}

fn fault_text(fault: &Fault) -> String {
    match fault {
        Fault::Unclosed => UNCLOSED.to_string(),
        Fault::TooLarge => {
            format!("The front matter is longer than {MAX_FRONT_MATTER_BYTES} bytes")
        }
    }
}

fn is_fence(line: &str) -> bool {
    line.strip_suffix('\r').unwrap_or(line) == "---"
}

/// The block as the listing reads it, at most `MAX_FRONT_MATTER_BYTES`.
pub(crate) fn read(text: &str) -> Result<Option<Block>, Fault> {
    scan(text, true)
}

/// The whole block, however long, for the checks of a save.
pub(crate) fn read_all(text: &str) -> Result<Option<Block>, Fault> {
    scan(text, false)
}

fn scan(text: &str, capped: bool) -> Result<Option<Block>, Fault> {
    let start = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let Some(first) = text[start..].split_inclusive('\n').next() else {
        return Ok(None);
    };
    if !is_fence(first.strip_suffix('\n').unwrap_or(first)) {
        return Ok(None);
    }
    let inner_start = start + first.len();
    let mut pos = inner_start;
    let mut inner = Vec::new();
    let mut too_large = false;
    let (inner_end, body_start) = loop {
        if !first.ends_with('\n') || pos >= text.len() {
            return Err(Fault::Unclosed);
        }
        let line = text[pos..].split_inclusive('\n').next().unwrap_or("");
        let end = pos + line.len();
        too_large |= capped && end > MAX_FRONT_MATTER_BYTES;
        let bare = line.strip_suffix('\n').unwrap_or(line);
        if is_fence(bare) {
            break (pos, end);
        }
        if !too_large {
            inner.push(bare.strip_suffix('\r').unwrap_or(bare));
        }
        pos = end;
    };
    if too_large {
        return Err(Fault::TooLarge);
    }
    let mut block = Block {
        fields: Vec::new(),
        lines: Vec::new(),
        body_start,
        inner: (inner_start, inner_end),
        error: None,
        refs: uses_refs(&inner),
    };
    fill(&mut block, &inner);
    if block.error.is_none() && block.lines.len() > MAX_FRONT_MATTER_FIELDS {
        block.error = Some(format!(
            "The front matter has more than {MAX_FRONT_MATTER_FIELDS} fields"
        ));
    }
    Ok(Some(block))
}

/// How the lines under the current field are read so far.
enum Under {
    Nothing,
    List(usize),
    Nested,
}

fn fill(block: &mut Block, lines: &[&str]) {
    let mut under = Under::Nothing;
    let fail = |block: &mut Block, i: usize| {
        block.error.get_or_insert_with(|| {
            format!(
                "Line {} of the front matter is not `key: value` or a list item",
                i + 2
            )
        });
    };
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let item = trimmed
            .strip_prefix("- ")
            .or((trimmed == "-").then_some(""));
        if indent > 0 || item.is_some() {
            let Some((key, raw)) = block.lines.last_mut() else {
                fail(block, i);
                continue;
            };
            raw.push('\n');
            raw.push_str(line);
            let key = key.clone();
            match (&under, item) {
                (Under::Nothing, Some(item)) => {
                    under = Under::List(indent);
                    let value = unquote(item.trim()).to_string();
                    match block.fields.last_mut() {
                        Some((k, v)) if *k == key && v.is_empty() => *v = value,
                        _ => block.fields.push((key, value)),
                    }
                }
                (Under::List(at), Some(item)) if *at == indent => {
                    block.fields.push((key, unquote(item.trim()).to_string()));
                }
                (Under::Nothing, None) => under = Under::Nested,
                _ => {}
            }
            continue;
        }
        match line.split_once(':') {
            Some((key, value))
                if is_key(key) && (value.is_empty() || value.starts_with([' ', '\t'])) =>
            {
                block
                    .fields
                    .push((key.to_string(), unquote(value.trim()).to_string()));
                block.lines.push((key.to_string(), line.to_string()));
                under = Under::Nothing;
            }
            _ => fail(block, i),
        }
    }
}

fn is_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn unquote(value: &str) -> &str {
    let quoted = value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')));
    if quoted {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

/// Whether a node starts with `&name`, `*name` or `!tag`. Lines inside a scalar that spans
/// lines are text, not nodes.
fn uses_refs(lines: &[&str]) -> bool {
    // Lines indented at least this much continue the scalar above.
    let mut text_from: Option<usize> = None;
    let mut flow = Flow::default();
    for line in lines {
        let content = line.trim_start();
        let indent = line.len() - content.len();
        if flow.open() {
            if flow_refs(content, &mut flow) {
                return true;
            }
            continue;
        }
        if content.is_empty() {
            continue;
        }
        if let Some(at) = text_from {
            if indent >= at {
                continue;
            }
            text_from = None;
        }
        let code = without_comment(content).trim_end();
        let mut node = code;
        let mut item = false;
        while let Some(rest) = node.strip_prefix(['-', '?'])
            && (rest.is_empty() || rest.starts_with([' ', '\t']))
        {
            node = rest.trim_start();
            item = true;
        }
        let column = indent + code.len() - node.len();
        if is_ref(node) {
            return true;
        }
        let mut from = if item { indent + 1 } else { indent };
        if let Some(value) = after_key(node) {
            node = value.trim_start();
            from = column + 1;
            if is_ref(node) {
                return true;
            }
        }
        if node.starts_with(['[', '{']) {
            // The comment cut may fall inside a quoted scalar, so read the raw rest.
            let start = code.len() - node.len();
            if flow_refs(&content[start..], &mut flow) {
                return true;
            }
        } else if !node.is_empty() {
            text_from = Some(from);
        }
    }
    false
}

fn is_ref(node: &str) -> bool {
    let mut chars = node.chars();
    chars.next().is_some_and(|c| matches!(c, '&' | '*' | '!'))
        && chars.next().is_some_and(|c| !c.is_whitespace())
}

/// The text after a mapping key's `:`, outside quotes.
fn after_key(node: &str) -> Option<&str> {
    let mut quote = None;
    let mut closed = None;
    let mut chars = node.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match (quote, c) {
            (Some('"'), '\\') => {
                chars.next();
            }
            (Some(q), c) if c == q => {
                quote = None;
                closed = Some(i + 1);
            }
            (None, '"' | '\'') if i == 0 => quote = Some(c),
            (None, ':')
                if closed == Some(i) || chars.peek().is_none_or(|(_, n)| n.is_whitespace()) =>
            {
                return Some(&node[i + 1..]);
            }
            _ => {}
        }
    }
    None
}

/// A flow collection read line by line: its open brackets, an open quoted scalar, the last
/// character outside whitespace and whether it was a `?` that starts an explicit key, since a
/// quote only opens where a node starts.
#[derive(Default)]
struct Flow {
    depth: usize,
    quote: Option<char>,
    prev: Option<char>,
    key: bool,
}

impl Flow {
    fn open(&self) -> bool {
        self.depth > 0 || self.quote.is_some()
    }
}

/// Reads one line of a flow collection; true at a node that starts with an anchor, an alias
/// or a tag.
fn flow_refs(line: &str, flow: &mut Flow) -> bool {
    let mut prev = flow.prev;
    let mut gap = prev.is_some();
    // A `:` right after a quoted key or a collection needs no space before its value.
    let mut adjacent = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = flow.quote {
            if q == '"' && c == '\\' {
                chars.next();
            } else if c == q {
                flow.quote = None;
            }
            prev = Some(c);
            gap = false;
            continue;
        }
        if c.is_whitespace() {
            gap = true;
            continue;
        }
        if c == '#' && (prev.is_none() || gap) {
            break;
        }
        let starts = match prev {
            None => true,
            Some('[' | '{' | ',') => true,
            Some(':') => gap || adjacent,
            Some('?') => gap && flow.key,
            _ => false,
        };
        flow.key = c == '?' && starts && chars.peek().is_none_or(|n| n.is_whitespace());
        adjacent = c == ':' && matches!(prev, Some('"' | '\'' | ']' | '}'));
        match c {
            '[' | '{' => flow.depth += 1,
            ']' | '}' => flow.depth = flow.depth.saturating_sub(1),
            '"' | '\'' if starts => flow.quote = Some(c),
            '&' | '*' | '!' if starts && chars.peek().is_some_and(|n| !n.is_whitespace()) => {
                return true;
            }
            _ => {}
        }
        prev = Some(c);
        gap = false;
    }
    flow.prev = prev;
    false
}

/// Whether the `key` fields may set `value` in any YAML form: false only when each is a plain
/// word other than `value`. A block Peroun cannot read whole may; an unclosed one may when
/// any of its text holds `value`.
pub(crate) fn may_set(text: &str, key: &str, value: &str) -> bool {
    match read_all(text) {
        Ok(None) => false,
        Ok(Some(block)) if block.whole() => block.lines.iter().any(|(k, raw)| {
            let word = scalar(raw);
            k == key && (word == value || !word.chars().all(|c| c.is_ascii_alphabetic()))
        }),
        Ok(Some(_)) => true,
        Err(_) => text.contains(value),
    }
}

/// Whether the last `key` field is plainly `value`, read as YAML reads a one-word scalar.
pub(crate) fn holds(text: &str, key: &str, value: &str) -> bool {
    let Ok(Some(block)) = read_all(text) else {
        return false;
    };
    block.whole()
        && block
            .lines
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .is_some_and(|(_, raw)| scalar(raw) == value)
}

/// The text that decides the `key` fields' values: their lines, or the whole block when Peroun
/// cannot read it whole, or the whole text when the block is not closed.
#[derive(PartialEq, Eq)]
pub(crate) enum FieldText<'a> {
    Lines(Vec<String>),
    Block(&'a str),
    Text(&'a str),
}

pub(crate) fn field_text<'a>(text: &'a str, key: &str) -> FieldText<'a> {
    match read_all(text) {
        Ok(None) => FieldText::Lines(Vec::new()),
        Ok(Some(block)) if block.whole() => FieldText::Lines(
            block
                .lines
                .into_iter()
                .filter(|(k, _)| k == key)
                .map(|(_, raw)| raw)
                .collect(),
        ),
        Ok(Some(block)) => FieldText::Block(&text[block.inner.0..block.inner.1]),
        Err(_) => FieldText::Text(text),
    }
}

fn scalar(raw: &str) -> String {
    let rest = raw.split_once(':').map_or("", |(_, v)| v);
    let mut words: Vec<&str> = rest
        .lines()
        .map(|line| without_comment(line).trim())
        .filter(|w| !w.is_empty())
        .collect();
    let header = |w: &str| {
        w.strip_prefix(['|', '>'])
            .is_some_and(|m| m.chars().all(|c| matches!(c, '-' | '+' | '0'..='9')))
    };
    if words.first().is_some_and(|w| header(w)) {
        words.remove(0);
    }
    unquote(&words.join(" ")).to_string()
}

fn without_comment(line: &str) -> &str {
    let mut prev = None;
    for (i, c) in line.char_indices() {
        if c == '#' && prev.is_none_or(char::is_whitespace) {
            return &line[..i];
        }
        prev = Some(c);
    }
    line
}

pub fn check_markdown(kind: ItemKind, name: &str, text: &str) -> (Vec<Problem>, Vec<String>) {
    let mut problems = Vec::new();
    let mut warnings = Vec::new();
    let fields = match read(text) {
        Err(Fault::Unclosed) => {
            problems.push(Problem {
                path: String::new(),
                message: UNCLOSED.to_string(),
            });
            return (problems, warnings);
        }
        Err(fault) => {
            warnings.push(fault_text(&fault));
            Vec::new()
        }
        Ok(None) => Vec::new(),
        Ok(Some(block)) => {
            warnings.extend(block.error);
            block.fields
        }
    };
    let value = |key: &str| {
        fields
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.trim().is_empty())
    };
    if kind == ItemKind::Agent {
        for key in ["name", "description"] {
            if value(key).is_none() {
                problems.push(Problem {
                    path: key.to_string(),
                    message: format!("An agent needs a `{key}` in its front matter"),
                });
            }
        }
    }
    if let Some(own) = value("name")
        && own != name
    {
        warnings.push(format!(
            "The front matter's `name` is `{own}`, but the file is named `{name}`"
        ));
    }
    (problems, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_unclosed_block_is_unclosed() {
        let text = format!("---\npad: {}\n", "a".repeat(MAX_FRONT_MATTER_BYTES));
        assert_eq!(front_matter(&text), Err(UNCLOSED.to_string()));
        let (problems, _) = check_markdown(ItemKind::Command, "sample", &text);
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn refs_are_found_only_where_a_node_starts() {
        let plain = [
            "allowed-tools: Bash(git add:*), Read",
            "description: Use * and & freely, even a!b",
            "description: |\n  **Note** *this*\n  &more",
            "description: first\n  *continued*",
            "tools: [Bash(git log *), Read]",
            "tools: [Bash(git add:*), Read]",
            "tools: [\"a # *b\", 'c''*d'] # *e",
            "tools: [\"a\n  , *b\"]",
            "hooks:\n  Stop:\n    - hooks:\n        - type: command\n          command: echo one",
            "- \"*quoted\"",
            "tools: [a?b, ?x, a? *b]",
            "map: {a?: b}",
        ];
        for text in plain {
            let lines: Vec<&str> = text.lines().collect();
            assert!(!uses_refs(&lines), "{text:?}");
        }
        let refs = [
            "x: &h one",
            "hooks: *h",
            "mode: !!str plan",
            "list:\n  - *a",
            "hooks:\n  *h",
            "tools: [Read, *a]",
            "map: {a: *b}",
            "tools: [\n  Read,\n  *a ]",
            "hooks:\n  Stop:\n    - hooks:\n        - type: command\n          command: *c",
            "nested:\n  <<: *base",
            "x: {\"k\":&s [a]}",
            "hooks: {\"Stop\":*s}",
            "\"hooks\":*s",
            "x: [\"\n  \", &s [a]]",
            "hooks: {Pre: [{matcher: \"a\n  \", hooks: []}], Stop: *s}",
            "x: [ \"a # b\", *s ]",
            "x: [\"a\n  b # c\", *s]",
            "x: [foo\n  \"bar, *s]",
            "x: {? &e Stop : 1}",
            "hooks: {? *e : []}",
            "x: [? &e Stop : 1]",
            "x: [a, ? *e : 1]",
            "x: {?\n  &e Stop : 1}",
        ];
        for text in refs {
            let lines: Vec<&str> = text.lines().collect();
            assert!(uses_refs(&lines), "{text:?}");
        }
    }

    #[test]
    fn list_items_are_not_fields() {
        let items: String = (0..MAX_FRONT_MATTER_FIELDS + 5)
            .map(|i| format!("  - Tool{i}\n"))
            .collect();
        let text = format!("---\nallowed-tools:\n{items}---\nBody.\n");
        let found = front_matter(&text).unwrap().unwrap();
        assert_eq!(found.fields.len(), MAX_FRONT_MATTER_FIELDS + 5);
    }
}
