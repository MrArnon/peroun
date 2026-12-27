use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::parse::{Entry, EntryKind, ParsedLine};

pub(crate) const AGENT: &str = "claude-code";
const TITLE_CHARS: usize = 120;
const UNTITLED: &str = "(untitled)";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionMeta {
    pub id: String,
    pub parent_id: Option<String>,
    pub agent: String,
    pub file: PathBuf,
    pub cwd: Option<String>,
    pub project_cwd: Option<String>,
    pub git_branch: Option<String>,
    pub title: String,
    pub first_prompt: Option<String>,
    pub started_ms: Option<i64>,
    pub updated_ms: Option<i64>,
    pub model: Option<String>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub files: BTreeSet<String>,
    pub user_messages: u32,
    pub malformed_lines: u32,
}

#[derive(Debug, Clone)]
pub struct Accumulator {
    meta: SessionMeta,
    ai_title: Option<String>,
    new_prompts: Vec<String>,
}

fn fallback_title(first_prompt: Option<&str>) -> String {
    match first_prompt {
        None => UNTITLED.to_string(),
        Some(p) => match p.char_indices().nth(TITLE_CHARS) {
            Some((cut, _)) => format!("{}…", &p[..cut]),
            None => p.to_string(),
        },
    }
}

fn set_latest(slot: &mut Option<String>, value: &Option<String>) {
    if let Some(v) = value.as_ref().filter(|v| !v.is_empty()) {
        *slot = Some(v.clone());
    }
}

impl Accumulator {
    pub fn new(id: String, parent_id: Option<String>, file: PathBuf) -> Self {
        Self::from_meta(SessionMeta {
            id,
            parent_id,
            file,
            title: UNTITLED.to_string(),
            ..SessionMeta::default()
        })
    }

    pub fn from_meta(mut meta: SessionMeta) -> Self {
        meta.agent = AGENT.to_string();
        let fallback = fallback_title(meta.first_prompt.as_deref());
        let ai_title =
            (!meta.title.is_empty() && meta.title != fallback).then(|| meta.title.clone());
        if meta.title.is_empty() {
            meta.title = fallback;
        }
        Self {
            meta,
            ai_title,
            new_prompts: Vec::new(),
        }
    }

    pub fn apply(&mut self, line: &ParsedLine) {
        match line {
            ParsedLine::Entry(e) => self.apply_entry(e),
            ParsedLine::Malformed => {
                self.meta.malformed_lines = self.meta.malformed_lines.saturating_add(1)
            }
            ParsedLine::Ignored => {}
        }
    }

    fn apply_entry(&mut self, e: &Entry) {
        let m = &mut self.meta;
        if let Some(ts) = e.timestamp_ms {
            m.started_ms = Some(m.started_ms.map_or(ts, |s| s.min(ts)));
            m.updated_ms = Some(m.updated_ms.map_or(ts, |u| u.max(ts)));
        }
        if m.project_cwd.is_none() {
            m.project_cwd = e.cwd.clone().filter(|c| !c.is_empty());
        }
        set_latest(&mut m.cwd, &e.cwd);
        set_latest(&mut m.git_branch, &e.git_branch);
        set_latest(&mut m.model, &e.model);
        m.input_tokens = m.input_tokens.saturating_add(e.input_tokens);
        m.output_tokens = m.output_tokens.saturating_add(e.output_tokens);
        m.files.extend(e.tool_files.iter().cloned());
        if e.kind == EntryKind::AiTitle
            && let Some(t) = e.ai_title.as_ref().filter(|t| !t.is_empty())
        {
            self.ai_title = Some(t.clone());
        }
        if let Some(text) = &e.user_text {
            m.user_messages = m.user_messages.saturating_add(1);
            if m.first_prompt.is_none() {
                m.first_prompt = Some(text.clone());
            }
            self.new_prompts.push(text.clone());
        }
        m.title = self
            .ai_title
            .clone()
            .unwrap_or_else(|| fallback_title(m.first_prompt.as_deref()));
    }

    pub fn take_new_prompts(&mut self) -> Vec<String> {
        std::mem::take(&mut self.new_prompts)
    }

    pub fn meta(&self) -> SessionMeta {
        self.meta.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_meta_title_recovers_after_prompt() {
        let mut a = Accumulator::from_meta(SessionMeta::default());
        assert_eq!(a.meta().title, UNTITLED);
        a.apply(&ParsedLine::Entry(Entry {
            kind: EntryKind::User,
            session_id: None,
            timestamp_ms: None,
            cwd: None,
            git_branch: None,
            user_text: Some("hello".to_string()),
            ai_title: None,
            model: None,
            input_tokens: 0,
            output_tokens: 0,
            tool_files: Vec::new(),
        }));
        assert_eq!(a.meta().title, "hello");
    }
}
