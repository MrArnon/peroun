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
    pub(crate) error: Option<String>,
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

pub(crate) fn read(text: &str) -> Result<Option<Block>, Fault> {
    let start = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let Some(first) = text[start..].split_inclusive('\n').next() else {
        return Ok(None);
    };
    if !is_fence(first.strip_suffix('\n').unwrap_or(first)) {
        return Ok(None);
    }
    let mut pos = start + first.len();
    let mut inner = Vec::new();
    let body_start = loop {
        if !first.ends_with('\n') || pos >= text.len() {
            return Err(Fault::Unclosed);
        }
        let line = text[pos..].split_inclusive('\n').next().unwrap_or("");
        let end = pos + line.len();
        if end > MAX_FRONT_MATTER_BYTES {
            return Err(Fault::TooLarge);
        }
        let bare = line.strip_suffix('\n').unwrap_or(line);
        if is_fence(bare) {
            break end;
        }
        inner.push(bare.strip_suffix('\r').unwrap_or(bare));
        pos = end;
    };
    let mut block = Block {
        fields: Vec::new(),
        lines: Vec::new(),
        body_start,
        error: None,
    };
    fill(&mut block, &inner);
    if block.error.is_none() && block.fields.len() > MAX_FRONT_MATTER_FIELDS {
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

/// The value of the last `key` field, when the text has a front matter block that holds one.
pub(crate) fn field(text: &str, key: &str) -> Option<String> {
    let block = read(text).ok()??;
    block
        .fields
        .into_iter()
        .rev()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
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
