//! The checks of a settings value or a Markdown item: problems, warnings, code keys and guards.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use serde_json::{Map, Value};

pub use crate::front::check_markdown;
use crate::hooks::HOOK_EVENTS;
use crate::limits::{
    ASKING_MODES, BYPASS_MODE, CODE_FIELDS, COMMAND_KEYS, ENV_NAME_PATTERN, GUARD_KEYS, LOADER_ENV,
    MAX_COMMAND_CHARS, MAX_ENV_VALUE_CHARS, MAX_ENV_VARS, MAX_EXTRA_DIRS, MAX_HOOK_GROUPS,
    MAX_HOOK_TIMEOUT_S, MAX_HOOKS_PER_GROUP, MAX_MATCHER_CHARS, MAX_PADDING, MAX_PATH_CHARS,
    MAX_RULE_CHARS, MAX_RULES, MAX_STYLE_NAME_CHARS, MODE_KEYS, MODEL_PATTERN, SERVER_KEYS,
    SHELL_LINE_PREFIX,
};
use crate::{ItemKind, Problem};

/// A key that runs code or skips a prompt: where it is, which key it is, and its text.
#[derive(Clone, PartialEq, Eq)]
pub struct CodeKey {
    pub place: String,
    pub key: String,
    pub text: String,
}

impl fmt::Debug for CodeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CodeKey")
            .field("key", &self.key)
            .field("text_bytes", &self.text.len())
            .finish_non_exhaustive()
    }
}

const WHOLE_FILE: &str = "The agent ignores this whole file: ";
const DEFAULT_MODE: &str = "default";

/// A character class and how many of it may follow.
type Part = (Vec<(char, char)>, usize, usize);

/// Matches the limits' anchored patterns: `[class]` items, each with an optional `{min,max}`.
fn pattern_matches(pattern: &str, text: &str) -> bool {
    let body = pattern.trim_start_matches('^').trim_end_matches('$');
    let mut parts: Vec<Part> = Vec::new();
    let mut chars = body.chars().peekable();
    while let Some(open) = chars.next() {
        if open != '[' {
            return false;
        }
        let mut class = Vec::new();
        let mut items = Vec::new();
        loop {
            match chars.next() {
                None => return false,
                Some(']') => break,
                Some('\\') => items.push(chars.next().unwrap_or('\\')),
                Some(c) => items.push(c),
            }
        }
        let mut i = 0;
        while i < items.len() {
            if i + 2 < items.len() && items[i + 1] == '-' {
                class.push((items[i], items[i + 2]));
                i += 3;
            } else {
                class.push((items[i], items[i]));
                i += 1;
            }
        }
        let (mut min, mut max) = (1, 1);
        if chars.peek() == Some(&'{') {
            let counts: String = chars.by_ref().skip(1).take_while(|c| *c != '}').collect();
            let (a, b) = counts.split_once(',').unwrap_or((&counts, &counts));
            min = a.parse().unwrap_or(0);
            max = b.parse().unwrap_or(min);
        }
        parts.push((class, min, max));
    }
    let text: Vec<char> = text.chars().collect();
    if text.len() > parts.iter().map(|p| p.2).sum::<usize>() {
        return false;
    }
    let mut reach = vec![0usize];
    for (class, min, max) in &parts {
        let fits = |c: &char| class.iter().any(|(a, b)| a <= c && c <= b);
        let mut next = Vec::new();
        for &at in &reach {
            let run = text[at..].iter().take(*max).take_while(|c| fits(c)).count();
            next.extend((*min..=run).map(|n| at + n));
        }
        next.sort_unstable();
        next.dedup();
        reach = next;
    }
    reach.contains(&text.len())
}

fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}

#[derive(Default)]
struct Checker {
    problems: Vec<Problem>,
    unchecked: Vec<String>,
}

impl Checker {
    fn problem(&mut self, path: &str, what: &str) {
        self.problems.push(Problem {
            path: path.to_string(),
            message: format!("`{path}` {what}"),
        });
    }

    fn wrong_type(&mut self, path: &str, wanted: &str, found: &Value) {
        self.problems.push(Problem {
            path: path.to_string(),
            message: format!("{WHOLE_FILE}`{path}` is {}, not {wanted}", kind_of(found)),
        });
    }

    fn object<'v>(&mut self, path: &str, value: &'v Value) -> Option<&'v Map<String, Value>> {
        match value {
            Value::Object(map) => Some(map),
            other => {
                self.wrong_type(path, "an object", other);
                None
            }
        }
    }

    fn list<'v>(&mut self, path: &str, value: &'v Value, max: usize) -> Option<&'v [Value]> {
        let Value::Array(items) = value else {
            self.wrong_type(path, "a list", value);
            return None;
        };
        if items.len() > max {
            self.problem(
                path,
                &format!("holds {} entries; at most {max} are allowed", items.len()),
            );
        }
        Some(items)
    }

    fn string<'v>(&mut self, path: &str, value: &'v Value) -> Option<&'v str> {
        match value {
            Value::String(text) => Some(text),
            other => {
                self.wrong_type(path, "a string", other);
                None
            }
        }
    }

    /// A string of 1 to `max` characters; `bad` names the characters it may not hold.
    fn text(&mut self, path: &str, value: &Value, max: usize, bad: fn(char) -> bool, what: &str) {
        let Some(text) = self.string(path, value) else {
            return;
        };
        let count = text.chars().count();
        if count == 0 {
            self.problem(path, "is empty");
        } else if count > max {
            self.problem(path, &format!("is longer than {max} characters"));
        } else if text.chars().any(bad) {
            self.problem(path, &format!("holds {what}"));
        }
    }

    fn whole(&mut self, path: &str, value: &Value, max: u32, min: u64) {
        if !value.is_number() {
            self.wrong_type(path, "a number", value);
        } else if !value
            .as_u64()
            .is_some_and(|n| n >= min && n <= u64::from(max))
        {
            self.problem(path, &format!("must be a whole number from {min} to {max}"));
        }
    }
}

fn is_nul(c: char) -> bool {
    c == '\0'
}

fn is_control(c: char) -> bool {
    c.is_control()
}

pub fn settings(value: &Value) -> (Vec<Problem>, Vec<String>) {
    let mut c = Checker::default();
    let Some(top) = c.object("", value) else {
        return (c.problems, c.unchecked);
    };
    for (key, v) in top {
        match key.as_str() {
            "permissions" => c.permissions(v),
            "env" => c.env(v),
            "model" => {
                if let Some(model) = c.string(key, v)
                    && !pattern_matches(MODEL_PATTERN, model)
                {
                    c.problem(key, "is not a model name or alias");
                }
            }
            "statusLine" => c.status_line(v),
            "outputStyle" => c.text(
                key,
                v,
                MAX_STYLE_NAME_CHARS,
                is_control,
                "a control character",
            ),
            "disableAllHooks" => {
                if !v.is_boolean() {
                    c.wrong_type(key, "a boolean", v);
                }
            }
            "hooks" => c.hooks(v),
            _ => c.unchecked.push(key.clone()),
        }
    }
    (c.problems, c.unchecked)
}

impl Checker {
    fn permissions(&mut self, value: &Value) {
        let Some(map) = self.object("permissions", value) else {
            return;
        };
        for (key, v) in map {
            let path = format!("permissions.{key}");
            match key.as_str() {
                "allow" | "ask" | "deny" => {
                    for (i, rule) in self
                        .list(&path, v, MAX_RULES)
                        .unwrap_or_default()
                        .iter()
                        .enumerate()
                    {
                        let at = format!("{path}[{i}]");
                        self.text(&at, rule, MAX_RULE_CHARS, is_control, "a control character");
                    }
                }
                "defaultMode" => {
                    self.string(&path, v);
                }
                "additionalDirectories" => {
                    for (i, dir) in self
                        .list(&path, v, MAX_EXTRA_DIRS)
                        .unwrap_or_default()
                        .iter()
                        .enumerate()
                    {
                        let at = format!("{path}[{i}]");
                        let Some(dir) = self.string(&at, dir) else {
                            continue;
                        };
                        if !Path::new(dir).is_absolute() {
                            self.problem(&at, "is not an absolute path");
                        } else if dir.chars().count() > MAX_PATH_CHARS {
                            self.problem(
                                &at,
                                &format!("is longer than {MAX_PATH_CHARS} characters"),
                            );
                        }
                    }
                }
                _ => self.unchecked.push(path),
            }
        }
    }

    fn env(&mut self, value: &Value) {
        let Some(vars) = self.object("env", value) else {
            return;
        };
        if vars.len() > MAX_ENV_VARS {
            let what = format!(
                "sets {} variables; at most {MAX_ENV_VARS} are allowed",
                vars.len()
            );
            self.problem("env", &what);
        }
        for (name, v) in vars {
            let path = format!("env.{name}");
            if !pattern_matches(ENV_NAME_PATTERN, name) {
                self.problem(&path, "is not a variable name the agent takes");
            }
            let Some(text) = self.string(&path, v) else {
                continue;
            };
            if text.chars().count() > MAX_ENV_VALUE_CHARS {
                self.problem(
                    &path,
                    &format!("is longer than {MAX_ENV_VALUE_CHARS} characters"),
                );
            } else if text.contains('\0') {
                self.problem(&path, "holds a NUL character");
            }
        }
    }
}

impl Checker {
    fn command(&mut self, path: &str, value: &Value) {
        self.text(path, value, MAX_COMMAND_CHARS, is_nul, "a NUL character");
    }

    fn status_line(&mut self, value: &Value) {
        let Some(map) = self.object("statusLine", value) else {
            return;
        };
        for (key, v) in map {
            let path = format!("statusLine.{key}");
            match key.as_str() {
                "type" => {
                    if self.string(&path, v).is_some_and(|t| t != "command") {
                        self.problem(&path, "must be `command`");
                    }
                }
                "command" => self.command(&path, v),
                "padding" => self.whole(&path, v, MAX_PADDING, 0),
                _ => self.unchecked.push(path),
            }
        }
        for key in ["type", "command"] {
            if !map.contains_key(key) {
                self.problem(&format!("statusLine.{key}"), "is missing");
            }
        }
    }

    fn hooks(&mut self, value: &Value) {
        let Some(events) = self.object("hooks", value) else {
            return;
        };
        for (event, groups) in events {
            let path = format!("hooks.{event}");
            if !HOOK_EVENTS.contains(&event.as_str()) {
                self.unchecked.push(path);
                continue;
            }
            for (g, group) in self
                .list(&path, groups, MAX_HOOK_GROUPS)
                .unwrap_or_default()
                .iter()
                .enumerate()
            {
                self.group(&format!("{path}[{g}]"), group);
            }
        }
    }

    fn group(&mut self, path: &str, value: &Value) {
        let Some(group) = self.object(path, value) else {
            return;
        };
        for (key, v) in group {
            let at = format!("{path}.{key}");
            match key.as_str() {
                "matcher" => {
                    if self
                        .string(&at, v)
                        .is_some_and(|m| m.chars().count() > MAX_MATCHER_CHARS)
                    {
                        self.problem(
                            &at,
                            &format!("is longer than {MAX_MATCHER_CHARS} characters"),
                        );
                    }
                }
                "hooks" => {
                    for (h, hook) in self
                        .list(&at, v, MAX_HOOKS_PER_GROUP)
                        .unwrap_or_default()
                        .iter()
                        .enumerate()
                    {
                        self.hook(&format!("{at}[{h}]"), hook);
                    }
                }
                _ => self.unchecked.push(at),
            }
        }
        if !group.contains_key("hooks") {
            self.problem(&format!("{path}.hooks"), "is missing");
        }
    }

    fn hook(&mut self, path: &str, value: &Value) {
        let Some(hook) = self.object(path, value) else {
            return;
        };
        let kind = match hook.get("type") {
            None => return self.problem(&format!("{path}.type"), "is missing"),
            Some(kind) => self.string(&format!("{path}.type"), kind),
        };
        match kind {
            Some("command") => {}
            Some(_) => return self.unchecked.push(path.to_string()),
            None => return,
        }
        for (key, v) in hook {
            let at = format!("{path}.{key}");
            match key.as_str() {
                "type" => {}
                "command" => self.command(&at, v),
                "timeout" => self.whole(&at, v, MAX_HOOK_TIMEOUT_S, 1),
                _ => self.unchecked.push(at),
            }
        }
        if !hook.contains_key("command") {
            self.problem(&format!("{path}.command"), "is missing");
        }
    }
}

fn is(at: &[String], key: &str) -> bool {
    at.iter().map(String::as_str).eq(key.split('.'))
}

fn named<'k>(at: &[String], keys: &[&'k str]) -> Option<&'k str> {
    keys.iter().copied().find(|k| is(at, k))
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn asks(value: &Value) -> bool {
    value.as_str().is_some_and(|m| ASKING_MODES.contains(&m))
}

fn key(place: String, key: &str, text: String) -> CodeKey {
    CodeKey {
        place,
        key: key.to_string(),
        text,
    }
}

pub fn code_keys(value: &Value) -> Vec<CodeKey> {
    let mut out = Vec::new();
    if let Value::Object(map) = value {
        code_walk(map, &mut Vec::new(), &mut out);
    }
    out
}

fn code_walk(map: &Map<String, Value>, at: &mut Vec<String>, out: &mut Vec<CodeKey>) {
    for (name, v) in map {
        at.push(name.clone());
        let path = at.join(".");
        if is(at, "hooks") {
            hook_code(v, out);
        } else if is(at, "env") {
            for (var, text) in v.as_object().into_iter().flatten() {
                if LOADER_ENV.iter().any(|l| l.eq_ignore_ascii_case(var)) {
                    let place = format!("The `{var}` variable");
                    out.push(key(place, &format!("env.{var}"), text_of(text)));
                }
            }
        } else if is(at, "permissions.allow") {
            for rule in v.as_array().into_iter().flatten() {
                out.push(key("An allow rule".into(), &path, text_of(rule)));
            }
        } else if named(at, &MODE_KEYS).is_some() {
            if !asks(v) && v.as_str() != Some(BYPASS_MODE) {
                out.push(key(mode_place(&path), &path, text_of(v)));
            }
        } else if named(at, &COMMAND_KEYS).is_some() {
            let place = if path == "statusLine.command" {
                "The status line".to_string()
            } else {
                format!("`{path}`")
            };
            out.push(key(place, &path, text_of(v)));
        } else if named(at, &SERVER_KEYS).is_some() {
            out.push(key(format!("`{path}`"), &path, v.to_string()));
        } else if let Value::Object(inner) = v {
            code_walk(inner, at, out);
        }
        at.pop();
    }
}

fn mode_place(path: &str) -> String {
    if path == "permissions.defaultMode" {
        "The permission mode".to_string()
    } else {
        format!("`{path}`")
    }
}

fn hook_code(value: &Value, out: &mut Vec<CodeKey>) {
    let fields: Vec<&str> = COMMAND_KEYS
        .iter()
        .filter_map(|k| k.strip_prefix("hooks.*."))
        .collect();
    for (event, groups) in value.as_object().into_iter().flatten() {
        for group in groups.as_array().into_iter().flatten() {
            let matcher = group
                .get("matcher")
                .and_then(Value::as_str)
                .filter(|m| !m.is_empty());
            let (place, name) = match matcher {
                Some(m) => (
                    format!("A `{event}` hook (`{m}`)"),
                    format!("hooks.{event}({m})"),
                ),
                None => (format!("A `{event}` hook"), format!("hooks.{event}")),
            };
            let hooks = group.get("hooks").and_then(Value::as_array);
            for hook in hooks.into_iter().flatten() {
                for field in &fields {
                    if let Some(v) = hook.get(field) {
                        let text = text_of(v) + &hook_rest(hook, field);
                        out.push(key(place.clone(), &name, text));
                    }
                }
            }
        }
    }
}

// Any other member changes what runs or when, so it is part of the text; the timeout is not.
fn hook_rest(hook: &Value, field: &str) -> String {
    let Some(map) = hook.as_object() else {
        return String::new();
    };
    let rest: Map<String, Value> = map
        .iter()
        .filter(|(k, v)| {
            k.as_str() != field
                && k.as_str() != "timeout"
                && !(k.as_str() == "type" && v.as_str() == Some("command"))
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if rest.is_empty() {
        String::new()
    } else {
        format!("\n{}", Value::Object(rest))
    }
}

pub fn markdown_code_keys(kind: ItemKind, text: &str) -> Vec<CodeKey> {
    let (fields, shell) = match kind {
        ItemKind::Agent => (&CODE_FIELDS[..], false),
        ItemKind::Skill => (&CODE_FIELDS[..], true),
        ItemKind::Command => (&["allowed-tools", "permissionMode"][..], true),
        _ => return Vec::new(),
    };
    let mut out = Vec::new();
    let body = match crate::front::read_all(text) {
        Ok(Some(block)) => {
            if !block.whole() {
                out.push(key(
                    "The front matter, which Peroun cannot read whole".into(),
                    "front matter",
                    text[block.inner.0..block.inner.1].to_string(),
                ));
            }
            for (name, lines) in block.lines {
                if fields.contains(&name.as_str()) {
                    out.push(key(format!("The front matter's `{name}`"), &name, lines));
                }
            }
            block.body_start
        }
        Ok(None) | Err(_) => 0,
    };
    if shell {
        let body = &text[body..];
        for found in shell_runs(body) {
            out.push(key("A shell line in the body".into(), "body", found.into()));
        }
        for line in body.lines() {
            let bare = line
                .strip_prefix(SHELL_LINE_PREFIX)
                .and_then(|rest| rest.chars().next())
                .is_some_and(|c| !c.is_whitespace() && c != '`');
            if bare {
                out.push(key(
                    "A shell line in the body".into(),
                    "body",
                    line.to_string(),
                ));
            }
        }
    }
    out
}

// Every `!` + backticked text the agent runs, as it matches them: anywhere after a space or at the
// start, fenced or not.
fn shell_runs(body: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut after_space = true;
    let mut at = 0;
    while let Some(c) = body[at..].chars().next() {
        if c == '!' && after_space {
            if let Some(inner) = body[at + 1..].strip_prefix('`') {
                if let Some(len) = inner.find('`').filter(|&n| n > 0) {
                    let end = at + 2 + len + 1;
                    out.push(&body[at..end]);
                    at = end;
                    after_space = false;
                    continue;
                }
            }
        }
        after_space = c.is_whitespace();
        at += c.len_utf8();
    }
    out
}

/// The entries of `new` that `old` does not hold, each copy counted.
pub fn new_code(old: &[CodeKey], new: &[CodeKey]) -> Vec<CodeKey> {
    let mut held = counts(old);
    new.iter()
        .filter(|k| !take(&mut held, k))
        .cloned()
        .collect()
}

fn counts(keys: &[CodeKey]) -> HashMap<(&str, &str), usize> {
    let mut held = HashMap::new();
    for k in keys {
        *held.entry((k.key.as_str(), k.text.as_str())).or_insert(0) += 1;
    }
    held
}

fn take<'a>(held: &mut HashMap<(&'a str, &'a str), usize>, k: &'a CodeKey) -> bool {
    match held.get_mut(&(k.key.as_str(), k.text.as_str())) {
        Some(n) if *n > 0 => {
            *n -= 1;
            true
        }
        _ => false,
    }
}

/// The key paths `new` sets to the bypass mode where `old` did not.
pub fn bypass_set(old: Option<&Value>, new: &Value) -> Vec<String> {
    let at = |value: &Value, path: &str| {
        path.split('.')
            .try_fold(value, |v, k| v.get(k))
            .and_then(Value::as_str)
            .is_some_and(|m| m == BYPASS_MODE)
    };
    MODE_KEYS
        .iter()
        .filter(|k| at(new, k) && !old.is_some_and(|o| at(o, k)))
        .map(|k| k.to_string())
        .collect()
}

pub fn markdown_bypass_set(old: Option<&str>, new: &str) -> bool {
    use crate::front::{field_text, holds, may_set};
    let key = "permissionMode";
    if old.is_some_and(|old| field_text(old, key) == field_text(new, key)) {
        return false;
    }
    may_set(new, key, BYPASS_MODE) && !old.is_some_and(|old| holds(old, key, BYPASS_MODE))
}

pub fn guard_keys(value: &Value) -> Vec<CodeKey> {
    let mut out = Vec::new();
    if let Value::Object(map) = value {
        guard_walk(map, &mut Vec::new(), &mut out);
    }
    out
}

fn guard_walk(map: &Map<String, Value>, at: &mut Vec<String>, out: &mut Vec<CodeKey>) {
    for (name, v) in map {
        at.push(name.clone());
        let path = at.join(".");
        if is(at, "permissions.deny") || is(at, "permissions.ask") {
            let place = if name == "deny" {
                "Deny rule removed"
            } else {
                "Ask rule removed"
            };
            for rule in v.as_array().into_iter().flatten() {
                out.push(key(place.into(), &path, text_of(rule)));
            }
        } else if named(at, &MODE_KEYS).is_some() {
            if asks(v) {
                let text = text_of(v);
                let place = if path == "permissions.defaultMode" {
                    format!("The permission mode is no longer `{text}`")
                } else {
                    format!("`{path}` is no longer `{text}`")
                };
                out.push(key(place, &path, text));
            }
        } else if named(at, &GUARD_KEYS).is_some() {
            let on = !matches!(v, Value::Null | Value::Bool(false)) && v.as_str() != Some("");
            if on {
                let place = if path == "disableAllHooks" {
                    "All hooks turn back on".to_string()
                } else {
                    format!("`{path}` is removed or loosened")
                };
                out.push(key(place, &path, text_of(v)));
            }
        } else if let Value::Object(inner) = v {
            guard_walk(inner, at, out);
        }
        at.pop();
    }
}

/// The guards of `old` that `new` removes or loosens.
pub fn lost_guards(old: &[CodeKey], new: &[CodeKey]) -> Vec<CodeKey> {
    let mut held = counts(new);
    let strictness = |mode: &str| ASKING_MODES.iter().position(|m| *m == mode);
    old.iter()
        .filter(|guard| {
            let mode = MODE_KEYS.contains(&guard.key.as_str());
            if mode && guard.text == DEFAULT_MODE {
                return false;
            }
            if take(&mut held, guard) {
                return false;
            }
            let Some(was) = strictness(&guard.text).filter(|_| mode) else {
                return true;
            };
            !new.iter()
                .any(|g| g.key == guard.key && strictness(&g.text).is_some_and(|now| now <= was))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(mode: &str) -> String {
        format!("---\nname: sample\ndescription: Sample\npermissionMode: {mode}\n---\nBody.\n")
    }

    #[test]
    fn bypass_in_any_yaml_form_is_set() {
        for mode in [
            "bypassPermissions # skip",
            "\"bypassPermissions\" # skip",
            ">-\n  bypassPermissions",
            "|\n  bypassPermissions\n",
        ] {
            assert!(markdown_bypass_set(None, &agent(mode)), "{mode:?}");
            assert!(markdown_bypass_set(Some(&agent("plan")), &agent(mode)));
            assert!(!markdown_bypass_set(Some(&agent(mode)), &agent(mode)));
        }
        let note = agent("plan # not bypassPermissions");
        assert!(markdown_bypass_set(
            Some(&note),
            &agent("bypassPermissions")
        ));
        let unreadable = "---\nname: sample\n\"permissionMode\": bypassPermissions\n---\n";
        assert!(markdown_bypass_set(None, unreadable));
    }

    #[test]
    fn bypass_through_escapes_or_aliases_is_set() {
        for mode in [
            r#""\x62ypassPermissions""#,
            r#""bypass\u0050ermissions""#,
            "\"bypass\\\n  Permissions\"",
            "*m",
            "!!str bypassPermissions",
        ] {
            let anchor = if mode == "*m" {
                "name: &m bypassPermissions"
            } else {
                "name: sample"
            };
            let text = agent(mode).replace("name: sample", anchor);
            assert!(markdown_bypass_set(None, &text), "{mode:?}");
            assert!(markdown_bypass_set(Some(&agent("plan")), &text), "{mode:?}");
        }
        let escaped = "---\nname: sample\n\"permission\\x4dode\": \"\\x62ypassPermissions\"\n---\n";
        assert!(markdown_bypass_set(None, escaped));
        for mode in ["plan", "\"plan\"", "'default' # mode", "acceptEdits"] {
            assert!(!markdown_bypass_set(None, &agent(mode)), "{mode:?}");
        }
    }

    #[test]
    fn an_unchanged_mode_is_never_refused() {
        for mode in [
            "plan # not bypassPermissions",
            "*m",
            "\"\\x62ypassPermissions\"",
        ] {
            let anchor = if mode == "*m" {
                "name: &m plan"
            } else {
                "name: sample"
            };
            let text = agent(mode).replace("name: sample", anchor);
            assert!(!markdown_bypass_set(Some(&text), &text), "{mode:?}");
            let body = text.replace("Body.", "Other body.");
            assert!(!markdown_bypass_set(Some(&text), &body), "{mode:?}");
        }
        let note = agent("plan # not bypassPermissions");
        let renamed = note.replace("description: Sample", "description: Other");
        assert!(!markdown_bypass_set(Some(&note), &renamed));
        let unreadable = "---\n\"name\": bypassPermissions\n---\nBody.\n";
        assert!(!markdown_bypass_set(
            Some(unreadable),
            &unreadable.replace("Body.", "Other.")
        ));
    }

    #[test]
    fn an_aliased_code_field_changes_with_its_anchor() {
        let agent = |command: &str| {
            format!(
                "---\nname: sample\ndescription: Sample\nx: &h\n  Stop:\n    - hooks:\n        \
                 - type: command\n          command: {command}\nhooks: *h\n---\nBody.\n"
            )
        };
        let old = markdown_code_keys(ItemKind::Agent, &agent("echo one"));
        let new = markdown_code_keys(ItemKind::Agent, &agent("echo two"));
        assert_eq!(new_code(&old, &new).len(), 1);
        assert!(new_code(&old, &old).is_empty());
        let group = |command: &str| format!("[{{hooks: [{{type: command, command: {command}}}]}}]");
        let flow = [
            |g: &str| format!("x: {{\"k\":&s {g}}}\nhooks: {{\"Stop\":*s}}"),
            |g: &str| {
                format!(
                    "x: [\"\n  \", &s {g}]\nhooks: {{PreToolUse: [{{matcher: \"a\n  \", \
                     hooks: []}}], Stop: *s}}"
                )
            },
        ];
        for form in flow {
            let agent = |command: &str| {
                format!(
                    "---\nname: sample\ndescription: Sample\n{}\n---\nBody.\n",
                    form(&group(command))
                )
            };
            let old = markdown_code_keys(ItemKind::Agent, &agent("echo one"));
            let new = markdown_code_keys(ItemKind::Agent, &agent("echo two"));
            assert_eq!(new_code(&old, &new).len(), 1, "{:?}", agent("echo one"));
        }
        let hooks = group("echo one");
        for anchor in ["x: {? &e EVENT : 1}", "x: [? &e EVENT : 1]"] {
            let agent = |event: &str| {
                format!(
                    "---\nname: sample\ndescription: Sample\n{}\nhooks: {{? *e : {hooks}}}\n\
                     ---\nBody.\n",
                    anchor.replace("EVENT", event)
                )
            };
            let old = markdown_code_keys(ItemKind::Agent, &agent("Stop"));
            let new = markdown_code_keys(ItemKind::Agent, &agent("PreToolUse"));
            assert_eq!(new_code(&old, &new).len(), 1, "{:?}", agent("PreToolUse"));
        }
    }

    #[test]
    fn long_front_matter_keeps_its_code_keys() {
        let pad = "a".repeat(crate::limits::MAX_FRONT_MATTER_BYTES);
        let skill = format!(
            "---\ndescription: {pad}\nhooks:\n  Stop: []\npermissionMode: bypassPermissions\n---\n"
        );
        let keys: Vec<_> = markdown_code_keys(ItemKind::Skill, &skill)
            .into_iter()
            .map(|k| k.key)
            .collect();
        assert_eq!(keys, ["hooks", "permissionMode"]);
        assert!(markdown_bypass_set(None, &skill));
    }

    #[test]
    fn unreadable_front_matter_is_one_code_key() {
        let text = "---\ndescription: Sample\n\"hooks\": {}\n---\nBody.\n";
        let keys = markdown_code_keys(ItemKind::Agent, text);
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].text, "description: Sample\n\"hooks\": {}\n");
        assert!(new_code(&keys, &markdown_code_keys(ItemKind::Agent, text)).is_empty());
    }
}
