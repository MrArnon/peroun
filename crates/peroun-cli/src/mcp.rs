//! Parses the MCP list and get output, keeping names and never values.

use serde::Serialize;

use crate::command::Name;
use crate::text::{clean, clean_line, is_invisible_format};

pub const MASK: &str = "•••";

const NAME_BYTES: usize = 128;
const PART_BYTES: usize = 4096;
const DETAIL_BYTES: usize = 300;
const FREE_TEXT_BYTES: usize = 64 * 1024;
const MAX_ITEMS: usize = 64;
const WRAPPER: &str = "peroun-mcp-env";
const SECRET_WORDS: &[&str] = &[
    "token", "key", "secret", "pass", "auth", "bearer", "cred", "header", "cookie",
];
const TOKEN_PREFIXES: &[&str] = &[
    "bearer ",
    "basic ",
    "sk-",
    "ghp_",
    "gho_",
    "github_pat_",
    "xox",
    "glpat-",
    "akia",
    "eyj",
];
const SECRET_NAMES: &[&str] = &[
    "token",
    "secret",
    "password",
    "passwd",
    "pwd",
    "passphrase",
    "auth",
    "credential",
    "apikey",
    "api_key",
    "api-key",
    "access_key",
    "private_key",
    "client_secret",
    "cookie",
    "session",
];
const SECRET_PARTS: &[&str] = &["key", "pw", "creds", "sid"];
const MAX_DEPTH: usize = 32;
const GLYPHS: &[char] = &['✔', '✘', '!', '⏸', '⊘', '-'];
const OPENERS: &[char] = &['(', '[', '{', '"', '\'', '<'];
const CLOSERS: &[char] = &[')', ']', '}', '"', '\'', '>', ',', '.', ';', ':'];
/// Characters after which token prefixes and `-H` headers are looked for again inside a word.
const INNER_STARTS: &[char] = &['(', '[', '{', '"', '\'', '<', '=', ':', ','];
const QUOTES: &[char] = &['"', '\''];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum McpStatus {
    Connected,
    Failed,
    NeedsAuth,
    NeedsApproval,
    Pending,
    Disabled,
    NotChecked,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Transport {
    Stdio,
    Http,
    Sse,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum McpScope {
    User,
    Project,
    Local,
    Managed,
    Plugin,
    Other,
}

/// One `mcp list` row. Every text field is cleaned and redacted when it is built.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServer {
    pub name: String,
    pub transport: Transport,
    pub target: String,
    pub status: McpStatus,
    pub detail: Option<String>,
    pub scope: Option<McpScope>,
    pub read_only: bool,
    pub in_keychain: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpList {
    pub servers: Vec<McpServer>,
    pub skipped: usize,
}

/// `mcp get` output with environment and header names only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServerDetails {
    pub name: String,
    pub scope: McpScope,
    pub transport: Transport,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    pub env_names: Vec<String>,
    pub header_names: Vec<String>,
    pub in_keychain: bool,
    pub status: Option<McpStatus>,
    pub read_only: bool,
}

pub fn status_from_text(text: &str) -> McpStatus {
    let text = clean_line(text, FREE_TEXT_BYTES).to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if has(&["fail", "error"]) {
        McpStatus::Failed
    } else if has(&["auth", "sign in", "log in", "login"]) {
        McpStatus::NeedsAuth
    } else if has(&["approval", "approve"]) {
        McpStatus::NeedsApproval
    } else if has(&["not checked", "untrusted", "not trusted", "skipped"]) {
        McpStatus::NotChecked
    } else if has(&["disabled", "turned off"]) {
        McpStatus::Disabled
    } else if has(&["pending", "connecting", "starting"]) {
        McpStatus::Pending
    } else if has(&["connected", "✓"]) {
        McpStatus::Connected
    } else {
        McpStatus::Unknown
    }
}

pub fn parse_mcp_list(stdout: &str) -> McpList {
    let mut servers = Vec::new();
    let mut skipped = 0;
    for line in stdout.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            continue;
        }
        if clean_line(line, 64).starts_with("MCP config diagnostics") {
            break;
        }
        match parse_list_line(line) {
            Some(server) => servers.push(server),
            None => skipped += 1,
        }
    }
    McpList { servers, skipped }
}

fn parse_list_line(line: &str) -> Option<McpServer> {
    let (raw_name, rest) = line.split_once(": ")?;
    let name = Name::parse(raw_name.trim()).ok()?;
    let name = clean_line(name.as_str(), NAME_BYTES);
    let (raw_target, status_text, detail_text) = split_status(rest)?;

    let target = clean(raw_target, usize::MAX);
    let (transport, body) = transport_of(target.trim());
    let (target, in_keychain) = match transport {
        Transport::Stdio => {
            let words: Vec<&str> = body.split_whitespace().collect();
            match wrapper_in_words(&words) {
                Some(program) => (
                    redact_program_line(&words[program..], unbalanced(body)).join(" "),
                    true,
                ),
                None => (
                    redact_program_line(&words, unbalanced(body)).join(" "),
                    false,
                ),
            }
        }
        _ => (redact_address(body), false),
    };

    let detail = clean_line(&redact_detail(detail_text), DETAIL_BYTES);
    let plugin = name.starts_with("plugin:");
    Some(McpServer {
        transport,
        target: clean_line(&target, PART_BYTES),
        status: status_from_text(status_text),
        detail: (!detail.is_empty()).then_some(detail),
        scope: plugin.then_some(McpScope::Plugin),
        read_only: plugin,
        in_keychain,
        name,
    })
}

/// Splits `<target> - <glyph> <text>` into the target, the status with its glyph and the text.
fn split_status(rest: &str) -> Option<(&str, &str, &str)> {
    for (at, sep) in rest.match_indices(" - ") {
        let status = &rest[at + sep.len()..];
        let mut chars = status.chars();
        if let (Some(glyph), Some(' ')) = (chars.next(), chars.next())
            && GLYPHS.contains(&glyph)
        {
            return Some((&rest[..at], status, &status[glyph.len_utf8() + 1..]));
        }
    }
    let at = rest.rfind(" - ")?;
    let status = &rest[at + 3..];
    Some((&rest[..at], status, status))
}

fn transport_of(target: &str) -> (Transport, &str) {
    for (suffix, transport) in [
        (" (HTTP)", Transport::Http),
        (" (SSE)", Transport::Sse),
        (" (stdio)", Transport::Stdio),
    ] {
        if let Some(body) = strip_suffix_ignore_case(target, suffix) {
            return (transport, body.trim_end());
        }
    }
    let lower = target.get(..8).unwrap_or(target).to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        (Transport::Http, target)
    } else {
        (Transport::Stdio, target)
    }
}

fn strip_suffix_ignore_case<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
    let at = s.len().checked_sub(suffix.len())?;
    s.get(at..)?.eq_ignore_ascii_case(suffix).then(|| &s[..at])
}

pub fn parse_mcp_get(stdout: &str) -> Option<McpServerDetails> {
    #[derive(PartialEq)]
    enum Block {
        None,
        Env,
        Headers,
    }

    let mut lines = stdout.lines().map(str::trim_end).filter(|l| !l.is_empty());
    let name = Name::parse(lines.next()?.trim().strip_suffix(':')?).ok()?;
    let name = clean_line(name.as_str(), NAME_BYTES);

    let mut scope_text = None;
    let mut status = None;
    let mut kind = None;
    let mut command = None;
    let mut args_text = None;
    let mut url = None;
    let mut env_names = Vec::new();
    let mut header_names = Vec::new();
    let mut block = Block::None;

    for line in lines {
        let body = line.trim_start();
        let indent = line.len() - body.len();
        if indent >= 4 && block != Block::None {
            let (names, name) = match block {
                Block::Env => (&mut env_names, env_name(body)),
                _ => (&mut header_names, header_name(body)),
            };
            if let Some(name) = name
                && names.len() < MAX_ITEMS
            {
                names.push(clean_line(name, NAME_BYTES));
            }
            continue;
        }
        block = Block::None;
        let Some((key, value)) = body.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "scope" => scope_text = Some(value),
            "status" => status = Some(status_from_text(value)),
            "type" => kind = Some(value),
            "command" => command = Some(value),
            "args" => args_text = Some(value),
            "url" => url = Some(value),
            "environment" => block = Block::Env,
            "headers" => block = Block::Headers,
            _ => {}
        }
    }

    let plugin = name.starts_with("plugin:");
    let scope = scope_of(scope_text, plugin);
    let transport = match kind.map(str::to_ascii_lowercase).as_deref() {
        Some("stdio") => Transport::Stdio,
        Some("http") => Transport::Http,
        Some("sse") => Transport::Sse,
        Some(_) => Transport::Other,
        None if command.is_some() => Transport::Stdio,
        None if url.is_some() => Transport::Http,
        None => Transport::Other,
    };

    let args_clean = args_text.map(|a| clean(a, usize::MAX)).unwrap_or_default();
    let words: Vec<&str> = args_clean.split_whitespace().collect();
    let command_clean = command.map(|c| clean(c, usize::MAX));
    let wrapped = command_clean
        .as_deref()
        .filter(|c| is_wrapper_path(c.trim()))
        .and_then(|_| wrapped_program(&words, 0));
    let (command, rest) = match wrapped {
        Some(program) => (Some(words[program]), &words[program + 1..]),
        None => (command_clean.as_deref().map(str::trim), &words[..]),
    };
    let command = command.map(|c| {
        let words: Vec<&str> = c.split_whitespace().collect();
        clean_line(
            &redact_program_line(&words, unbalanced(c)).join(" "),
            PART_BYTES,
        )
    });
    let args = redact_words(rest, unbalanced(&args_clean))
        .iter()
        .take(MAX_ITEMS)
        .map(|a| clean_line(a, PART_BYTES))
        .collect();
    let url = url.map(|u| clean_line(&redact_address(&clean(u, usize::MAX)), PART_BYTES));

    Some(McpServerDetails {
        read_only: plugin || matches!(scope, McpScope::Managed | McpScope::Plugin),
        name,
        scope,
        transport,
        command,
        args,
        url,
        env_names,
        header_names,
        in_keychain: wrapped.is_some(),
        status,
    })
}

fn scope_of(value: Option<&str>, plugin: bool) -> McpScope {
    let Some(value) = value else {
        return if plugin {
            McpScope::Plugin
        } else {
            McpScope::Other
        };
    };
    let value = clean_line(value, NAME_BYTES).to_lowercase();
    if value.contains("managed") || value.contains("enterprise") {
        return McpScope::Managed;
    }
    let mut words = value.split_whitespace();
    match (words.next(), words.next()) {
        (Some("user"), Some("config")) => McpScope::User,
        (Some("project"), Some("config")) => McpScope::Project,
        (Some("local"), Some("config")) => McpScope::Local,
        (Some("dynamic"), Some("config")) if plugin => McpScope::Plugin,
        _ => McpScope::Other,
    }
}

/// The name of a `NAME=value` line, sliced out so the value is never copied.
fn env_name(line: &str) -> Option<&str> {
    let (name, _) = line.split_once('=')?;
    is_identifier(name).then_some(name)
}

/// The name of a `Name: value` line.
fn header_name(line: &str) -> Option<&str> {
    let (name, _) = line.split_once(':')?;
    let token = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c);
    (!name.is_empty() && name.chars().all(token)).then_some(name)
}

fn is_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_wrapper_path(path: &str) -> bool {
    let path = path.trim_matches(QUOTES);
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let file = match file.len().checked_sub(4).and_then(|at| file.get(at..)) {
        Some(ext) if ext.eq_ignore_ascii_case(".exe") => &file[..file.len() - 4],
        _ => file,
    };
    file.eq_ignore_ascii_case(WRAPPER)
}

/// `run <entry> -- <program> …` starting at `at`: the index of the program.
fn wrapped_program(words: &[&str], at: usize) -> Option<usize> {
    let program = at + 3;
    (words.get(at) == Some(&"run")
        && words
            .get(at + 1)
            .is_some_and(|id| peroun_secrets::is_mcp_entry_id(id))
        && words.get(at + 2) == Some(&"--")
        && program < words.len())
    .then_some(program)
}

/// A command line split on whitespace; an absolute path with spaces may span several words.
fn wrapper_in_words(words: &[&str]) -> Option<usize> {
    let spans_words = words
        .first()
        .is_some_and(|w| w.contains('\\') || w.trim_start_matches(QUOTES).starts_with('/'));
    for (i, word) in words.iter().enumerate() {
        if i > 0 && (!spans_words || word.starts_with('-')) {
            return None;
        }
        if is_wrapper_path(word) && (i == 0 || word.contains(['/', '\\'])) {
            return wrapped_program(words, i + 1);
        }
    }
    None
}

fn unbalanced(text: &str) -> bool {
    text.matches('"').count() % 2 == 1 || text.matches('\'').count() % 2 == 1
}

/// Redacts a split program line; with unbalanced quotes, hides everything from the first quote
/// or after the first secret-looking flag.
fn redact_words(words: &[&str], unbalanced: bool) -> Vec<String> {
    let stop = unbalanced
        .then(|| {
            words
                .iter()
                .position(|w| w.contains(QUOTES) || is_secret_flag(w))
        })
        .flatten();
    let Some(stop) = stop else {
        return redact_list(words).0;
    };
    let keep = if words[stop].contains(QUOTES) {
        stop
    } else {
        stop + 1
    };
    let mut out = redact_list(&words[..keep]).0;
    if keep < words.len() {
        out.push(MASK.to_string());
    }
    out
}

/// [`redact_words`] for a line that starts with its program, whose plain name stays readable
/// even with a token prefix, as in `sk-tools serve`.
fn redact_program_line(words: &[&str], unbalanced: bool) -> Vec<String> {
    match words.split_first() {
        Some((&first, rest)) if is_plain_program(first) => {
            let mut out = vec![visible(first).into_owned()];
            out.extend(redact_words(rest, unbalanced));
            out
        }
        _ => redact_words(words, unbalanced),
    }
}

/// A name with a token prefix, but not a token: no run of 16 or more token characters after
/// the prefix, unless a `/` shows it is a path.
fn is_plain_program(word: &str) -> bool {
    let word = visible(word);
    let lower = word.to_ascii_lowercase();
    let Some(prefix) = TOKEN_PREFIXES.iter().find(|p| lower.starts_with(**p)) else {
        return false;
    };
    let name_chars = word
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '\\'));
    let long_run = word[prefix.len()..]
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(|run| run.len() >= 16);
    name_chars
        && (word.contains('/') || !long_run)
        && jwt_start(&word).is_none()
        && !is_token_shape(&word)
        && !is_padded_base64(&word)
        && scheme_values(&word) == (None, false)
}

/// A URL alone goes through [`redact_url`]; anything longer is redacted word by word.
fn redact_address(text: &str) -> String {
    let text = text.trim();
    if scheme_end(text).is_some() && !text.contains(char::is_whitespace) {
        return redact_url(text);
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    redact_list(&words).0.join(" ")
}

pub fn redact_url(url: &str) -> String {
    let url = visible(url);
    let url = url.as_ref();
    match scheme_end(url).and_then(|_| redact_urls(url)) {
        Some((out, _)) => out,
        None => redact_list(&[url]).0.join(" "),
    }
}

pub fn redact_args(args: &[String]) -> Vec<String> {
    redact_list(args).0
}

pub fn redact_detail(text: &str) -> String {
    let cleaned = clean_line(text, FREE_TEXT_BYTES);
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let mut out = redact_list(&words).0;
    // A word cut at the bound may have lost the shape that would have masked it.
    if text.len() > FREE_TEXT_BYTES
        && cleaned.ends_with('…')
        && let Some(last) = out.last_mut()
    {
        *last = MASK.to_string();
    }
    out.join(" ")
}

pub fn holds_secret(url: Option<&str>, args: &[String]) -> bool {
    url.is_some_and(url_holds_secret) || redact_list(args).1
}

fn url_holds_secret(url: &str) -> bool {
    let url = visible(url);
    let url = url.trim();
    match scheme_end(url) {
        Some(_) if !url.contains(char::is_whitespace) => redact_urls(url).is_some_and(|r| r.1),
        _ => redact_list(&url.split_whitespace().collect::<Vec<_>>()).1,
    }
}

/// A value the word rule would mask on its own, whatever its name: a token-shaped word, a URL
/// with user information, or the credential after `Bearer` or `Basic`.
pub fn is_secret_value(value: &str) -> bool {
    let words: Vec<&str> = value.split_whitespace().collect();
    let scheme_word = |w: &&str| {
        let core = trim_punctuation(w);
        core.eq_ignore_ascii_case("bearer") || core.eq_ignore_ascii_case("basic")
    };
    words
        .iter()
        .any(|w| token_kind(trim_punctuation(w)).is_some())
        || words
            .iter()
            .any(|w| redact_urls(w).is_some_and(|(_, secret)| secret))
        || words.iter().any(|w| scheme_values(w).0.is_some())
        || words
            .split_last()
            .is_some_and(|(_, head)| head.iter().any(scheme_word))
}

fn contains_secret_word(s: &str) -> bool {
    let s = s.to_ascii_lowercase();
    SECRET_WORDS.iter().any(|w| s.contains(w))
}

/// A name whose value is a secret: one of [`SECRET_NAMES`] anywhere, or one of
/// [`SECRET_PARTS`] as a whole part.
pub fn is_secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    SECRET_NAMES.iter().any(|w| lower.contains(w)) || has_secret_part(name)
}

/// Parts split at punctuation and at a lower-to-upper case change, as in `sshKey` or `SSH_KEY`.
fn has_secret_part(name: &str) -> bool {
    let b = name.as_bytes();
    let mut start = 0;
    for i in 0..=b.len() {
        let alnum = i < b.len() && b[i].is_ascii_alphanumeric();
        let hump = alnum && i > start && b[i].is_ascii_uppercase() && b[i - 1].is_ascii_lowercase();
        if alnum && !hump {
            continue;
        }
        let part = &b[start..i];
        if SECRET_PARTS
            .iter()
            .any(|p| part.eq_ignore_ascii_case(p.as_bytes()))
        {
            return true;
        }
        start = if hump { i } else { i + 1 };
    }
    false
}

/// Flags read the wide list with and without their dashes.
fn is_secret_flag_name(name: &str) -> bool {
    is_secret_name(name) || contains_secret_word(&name.replace('-', ""))
}

/// A name before `:` or `=` reads the wide list too, `key` included, so `privatekey:x` is masked
/// at the cost of `monkey:•••`.
fn is_secret_key_name(name: &str) -> bool {
    is_secret_name(name) || contains_secret_word(name)
}

fn is_scheme_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-')
}

const ENCODED_SEP: &str = "%3a%2f%2f";

/// Every `://`, or its percent-encoded form in any case.
fn separators(s: &str) -> Vec<usize> {
    let lower = s.to_ascii_lowercase();
    let mut found: Vec<usize> = s.match_indices("://").map(|(i, _)| i).collect();
    found.extend(lower.match_indices(ENCODED_SEP).map(|(i, _)| i));
    found.sort_unstable();
    found
}

fn sep_len(url: &str, sep: usize) -> usize {
    if url[sep..].starts_with("://") {
        3
    } else {
        ENCODED_SEP.len()
    }
}

/// The index of `://` when `s` starts with a URL scheme.
fn scheme_end(s: &str) -> Option<usize> {
    let sep = *separators(s).first()?;
    let mut scheme = s[..sep].chars();
    (scheme.next()?.is_ascii_alphabetic() && scheme.all(is_scheme_char)).then_some(sep)
}

/// Every URL inside a word: its start and its `://`. A URL inside the previous one's query
/// belongs to that query value.
fn url_starts(word: &str) -> Vec<(usize, usize)> {
    let bytes = word.as_bytes();
    let mut found: Vec<(usize, usize)> = Vec::new();
    let (mut cursor, mut in_query) = (0, false);
    for sep in separators(word) {
        let mut start = sep;
        while start > 0 && is_scheme_char(char::from(bytes[start - 1])) {
            start -= 1;
        }
        while start < sep && !bytes[start].is_ascii_alphabetic() {
            start += 1;
        }
        if start >= sep
            || found
                .last()
                .is_some_and(|&(_, prev)| start < prev + sep_len(word, prev))
        {
            continue;
        }
        while cursor < start {
            let b = bytes[cursor];
            if b == b'?'
                || (b == b'%'
                    && word[cursor..]
                        .get(..3)
                        .is_some_and(|e| e.eq_ignore_ascii_case("%3f")))
            {
                in_query = true;
            } else if b.is_ascii_whitespace() || b"\"'<>{}".contains(&b) {
                in_query = false;
            }
            cursor += 1;
        }
        if in_query {
            continue;
        }
        found.push((start, sep));
        cursor = sep + sep_len(word, sep);
    }
    found
}

/// Redacts every URL in a word; each ends where the next one starts, with brackets and
/// punctuation around it left out. `None` when the word holds no URL.
fn redact_urls(word: &str) -> Option<(String, bool)> {
    redact_urls_in(word, true)
}

/// `outer` also reads URLs inside query values; one level keeps the scan linear.
fn redact_urls_in(word: &str, outer: bool) -> Option<(String, bool)> {
    let starts = url_starts(word);
    let mut out = String::with_capacity(word.len());
    out.push_str(&word[..starts.first()?.0]);
    let mut secret = false;
    for (i, &(start, sep)) in starts.iter().enumerate() {
        let limit = starts.get(i + 1).map_or(word.len(), |&(next, _)| next);
        let mut end = limit;
        while end > sep + sep_len(word, sep) {
            match word[..end].chars().next_back() {
                Some(c) if CLOSERS.contains(&c) => end -= c.len_utf8(),
                _ => break,
            }
        }
        let (url, held) = redact_full_url(&word[start..end], sep - start, outer);
        out.push_str(&url);
        out.push_str(&word[end..limit]);
        secret |= held;
    }
    Some((out, secret))
}

/// Where the user info starts and ends: up to the last `@` of the authority, or, for a password
/// holding `/`, up to the last `@` before any `?` or `#` when a `:` that is not a port comes
/// before it. A host before that `:` and its `/` stays out of the user info.
fn user_info_span(rest: &str) -> Option<(usize, usize)> {
    let authority = rest.find('/').unwrap_or(rest.len());
    if let Some(at) = rest[..authority].rfind('@') {
        return Some((0, at));
    }
    let head = rest.find(['?', '#']).unwrap_or(rest.len());
    let at = rest[..head].rfind('@')?;
    // The colons of an IPv6 host are not a password.
    let host_start = if rest.starts_with('[') {
        rest.find(']').unwrap_or(0)
    } else {
        0
    };
    let is_port = |c: usize| {
        let digits = &rest[c + 1..authority.max(c + 1)];
        c < authority && !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
    };
    let (colon, _) = rest[..at]
        .match_indices(':')
        .find(|&(c, _)| c >= host_start && !is_port(c))?;
    let start = if colon < authority { 0 } else { authority + 1 };
    Some((start, at))
}

/// Masks user info and query values and drops the fragment; also says whether it held a secret.
/// A percent-encoded URL is read with its encoded delimiters, and decoded copies are checked.
fn redact_full_url(url: &str, sep: usize, outer: bool) -> (String, bool) {
    let after = sep + sep_len(url, sep);
    let encoded = after - sep != 3;
    let enc = |code: &'static str| encoded.then_some(code);
    let mut out = String::with_capacity(url.len());
    out.push_str(&url[..after]);
    let mut rest = &url[after..];
    let mut secret = false;
    let user_info = if encoded {
        encoded_user_info_end(rest).map(|at| (0, at))
    } else {
        user_info_span(rest)
    };
    if let Some((start, at)) = user_info {
        out.push_str(&rest[..start]);
        out.push_str(MASK);
        rest = &rest[at..];
        secret = true;
    }
    let rest = find_delim(rest, b'#', enc("%23")).map_or(rest, |(i, _)| &rest[..i]);
    let Some((q, len)) = find_delim(rest, b'?', enc("%3f")) else {
        secret |= push_path(&mut out, rest, encoded);
        return (out, secret);
    };
    secret |= push_path(&mut out, &rest[..q], encoded);
    out.push_str(&rest[q..q + len]);
    for (amp, pair) in split_at_delim(&rest[q + len..], b'&', enc("%26")) {
        out.push_str(amp);
        match find_delim(pair, b'=', enc("%3d")) {
            Some((eq, len)) => {
                out.push_str(&pair[..eq + len]);
                out.push_str(MASK);
                let value = decoded(&pair[eq + len..], encoded);
                secret |= is_secret_flag_name(&decoded(&pair[..eq], encoded))
                    || (outer && redact_urls_in(&value, false).is_some_and(|r| r.1));
            }
            None if is_token_segment(&decoded(pair, encoded)) => {
                out.push_str(MASK);
                secret = true;
            }
            None => out.push_str(pair),
        }
    }
    (out, secret)
}

fn decoded(s: &str, encoded: bool) -> std::borrow::Cow<'_, str> {
    if !encoded || !s.contains('%') {
        return s.into();
    }
    let b = s.as_bytes();
    let hex = |c: u8| char::from(c).to_digit(16);
    let mut bytes = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (
            b[i],
            b.get(i + 1).and_then(|&c| hex(c)),
            b.get(i + 2).and_then(|&c| hex(c)),
        ) {
            (b'%', Some(hi), Some(lo)) => {
                bytes.push((hi * 16 + lo) as u8);
                i += 3;
            }
            (c, _, _) => {
                bytes.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned().into()
}

/// The first `lit`, or its percent-encoded form `enc` in any case: its index and length.
fn find_delim(s: &str, lit: u8, enc: Option<&str>) -> Option<(usize, usize)> {
    let b = s.as_bytes();
    (0..b.len()).find_map(|i| {
        if b[i] == lit {
            return Some((i, 1));
        }
        let e = enc.filter(|_| b[i] == b'%')?;
        let head = b.get(i..i + e.len())?;
        head.eq_ignore_ascii_case(e.as_bytes())
            .then_some((i, e.len()))
    })
}

/// Pieces between delimiters, each with the delimiter before it.
fn split_at_delim<'a>(s: &'a str, lit: u8, enc: Option<&str>) -> Vec<(&'a str, &'a str)> {
    let mut pieces = Vec::new();
    let (mut lead, mut rest) = ("", s);
    while let Some((at, len)) = find_delim(rest, lit, enc) {
        pieces.push((lead, &rest[..at]));
        lead = &rest[at..at + len];
        rest = &rest[at + len..];
    }
    pieces.push((lead, rest));
    pieces
}

/// The host, then each path segment, masked when token-shaped.
fn push_path(out: &mut String, before: &str, encoded: bool) -> bool {
    let mut pieces = split_at_delim(before, b'/', encoded.then_some("%2f")).into_iter();
    out.push_str(pieces.next().map_or("", |(_, host)| host));
    let mut secret = false;
    for (slash, segment) in pieces {
        out.push_str(slash);
        if is_token_segment(&decoded(segment, encoded)) {
            out.push_str(MASK);
            secret = true;
        } else {
            out.push_str(segment);
        }
    }
    secret
}

/// A known token prefix, a JWT, or a run of 32 or more letters and digits.
fn is_token_segment(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    TOKEN_PREFIXES.iter().any(|p| lower.starts_with(p))
        || jwt_start(s).is_some()
        || s.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|run| run.len() >= 32)
}

/// In a percent-encoded URL, user info ends at the last `@` or `%40` of the authority.
fn encoded_user_info_end(rest: &str) -> Option<usize> {
    let lower = rest.to_ascii_lowercase();
    let authority = ["/", "?", "#", "%2f", "%3f", "%23"]
        .iter()
        .filter_map(|p| lower.find(p))
        .min()
        .unwrap_or(rest.len());
    let head = &lower[..authority];
    head.rfind('@').max(head.rfind("%40"))
}

/// Splits `--flag=value`, `--flag:value`, `--flag\tvalue` or `--flag value` at the separator.
fn split_flag(arg: &str) -> (&str, Option<(char, &str)>) {
    match arg
        .char_indices()
        .find(|&(_, c)| c == '=' || c == ':' || c.is_whitespace())
    {
        Some((at, sep)) => (&arg[..at], Some((sep, &arg[at + sep.len_utf8()..]))),
        None => (arg, None),
    }
}

/// The name of `-x` or `--name`, ending at the first character that cannot be in a name.
fn flag_name(arg: &str) -> Option<&str> {
    let bare = arg.strip_prefix('-')?.trim_start_matches('-');
    let end = bare
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-')))
        .unwrap_or(bare.len());
    Some(&bare[..end])
}

/// `-HName:value` and the like: curl's header flag with its value in the same argument, read
/// as one only after `=`, whitespace or a header-shaped `Name:` or `Name=`.
fn attached_header(arg: &str) -> Option<&str> {
    let rest = arg.strip_prefix("-H")?;
    if rest.starts_with(|c: char| c == '=' || c.is_whitespace()) {
        return Some(rest);
    }
    let name = rest
        .bytes()
        .take(NAME_BYTES + 1)
        .take_while(|&b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        .count();
    let sep = rest.as_bytes().get(name);
    (name > 0 && name <= NAME_BYTES && matches!(sep, Some(b':' | b'='))).then_some(rest)
}

fn is_secret_flag(arg: &str) -> bool {
    arg == "-H" || attached_header(arg).is_some() || flag_name(arg).is_some_and(is_secret_flag_name)
}

fn is_token_shape(s: &str) -> bool {
    s.len() >= 32
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '=' | '-'))
        && s.chars().any(|c| c.is_ascii_alphabetic())
        && s.chars().any(|c| c.is_ascii_digit())
}

/// Base64 that ends in `=` padding, such as an encoded `user:password`.
fn is_padded_base64(s: &str) -> bool {
    let body = s.trim_end_matches('=');
    let pad = s.len() - body.len();
    (1..=2).contains(&pad)
        && s.len().is_multiple_of(4)
        && body.len() >= 16
        && body
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '-' | '_'))
        && body.chars().any(|c| c.is_ascii_alphabetic())
        && body.chars().any(|c| c.is_ascii_digit())
}

/// A token-shaped word: `Some(true)` for a known secret prefix, `Some(false)` for a long
/// base64 or hex run that may be an identifier.
fn token_kind(core: &str) -> Option<bool> {
    let lower = core.to_ascii_lowercase();
    if TOKEN_PREFIXES.iter().any(|p| lower.starts_with(p)) {
        return Some(true);
    }
    (is_token_shape(core) || is_padded_base64(core)).then_some(false)
}

fn trim_punctuation(s: &str) -> &str {
    s.trim_start_matches(OPENERS).trim_end_matches(CLOSERS)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Run {
    Off,
    Mask,
    /// After `--flag=value`: a following `NAME=value` keeps its name.
    MaskKeepingNames,
    /// Inside a quoted value: masks up to the word holding this closing quote.
    Quote(u8),
}

fn follow(then: Then, run: &mut Run, mask_next: &mut bool) {
    match then {
        Then::Nothing => {}
        Then::Start(next) => *run = next,
        Then::MaskNext => *mask_next = true,
    }
}

enum Then {
    Nothing,
    Start(Run),
    MaskNext,
}

struct Step {
    text: Option<String>,
    secret: bool,
    then: Then,
}

impl Step {
    fn keep(then: Then) -> Step {
        Step {
            text: None,
            secret: false,
            then,
        }
    }

    fn replace(text: String, secret: bool, then: Then) -> Step {
        Step {
            text: Some(text),
            secret,
            then,
        }
    }
}

/// Redacts arguments one for one, and says whether any masked value was a secret.
fn redact_list<S: AsRef<str>>(args: &[S]) -> (Vec<String>, bool) {
    let mut out = Vec::with_capacity(args.len());
    let mut secret = false;
    let mut run = Run::Off;
    let mut mask_next = false;
    let mut pending = Pending::None;
    for arg in args {
        let arg = visible(arg.as_ref());
        let arg = arg.as_ref();
        if mask_next {
            mask_next = false;
            out.push(MASK.to_string());
            secret = true;
            if is_secret_flag(arg) {
                run = Run::Mask;
            }
            continue;
        }
        if let Run::Quote(q) = run {
            secret = true;
            let Some(at) = quote_end(arg.as_bytes(), 0, q) else {
                out.push(MASK.to_string());
                continue;
            };
            run = Run::Off;
            let tail = &arg[at..];
            let step = redact_word(tail);
            secret |= step.secret;
            follow(step.then, &mut run, &mut mask_next);
            out.push(format!("{MASK}{}", step.text.as_deref().unwrap_or(tail)));
            continue;
        }
        if run != Run::Off {
            // URL-safe base64 can start with `-`, so only a flag-shaped word ends the run.
            if !is_flag_shape(arg) {
                out.push(match run {
                    Run::MaskKeepingNames => upper_env_name(arg)
                        .map_or_else(|| MASK.to_string(), |name| format!("{name}={MASK}")),
                    _ => MASK.to_string(),
                });
                secret = true;
                continue;
            }
            run = Run::Off;
        }
        let prior = std::mem::replace(&mut pending, Pending::None);
        if prior == Pending::Name && is_separator_word(arg) {
            pending = Pending::Separator;
            out.push(arg.to_string());
            continue;
        }
        // A value cut off from its name by a separator, or starting with one, as in `token =x`.
        let joined = match prior {
            Pending::Separator => Some(format!("token={arg}")),
            Pending::Name if arg.starts_with(['=', ':']) => Some(format!("token{arg}")),
            _ => None,
        };
        if let Some(joined) = joined {
            let step = redact_word(&joined);
            let prefix = &joined[..joined.len() - arg.len()];
            let shown = step
                .text
                .as_deref()
                .and_then(|text| text.strip_prefix(prefix))
                .filter(|rest| *rest != arg)
                .map_or_else(|| MASK.to_string(), str::to_string);
            secret = true;
            follow(step.then, &mut run, &mut mask_next);
            out.push(shown);
            continue;
        }
        let step = redact_word(arg);
        secret |= step.secret;
        if step.text.is_none() && matches!(step.then, Then::Nothing) && is_bare_secret_name(arg) {
            pending = Pending::Name;
        }
        follow(step.then, &mut run, &mut mask_next);
        out.push(step.text.unwrap_or_else(|| arg.to_string()));
    }
    (out, secret)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    None,
    Name,
    Separator,
}

/// A secret-like name standing alone, possibly quoted or in a JSON array.
fn is_bare_secret_name(arg: &str) -> bool {
    let name = arg.trim_matches(|c| matches!(c, '"' | '\'' | ',' | '[' | ']'));
    !name.is_empty()
        && name.len() <= NAME_BYTES
        && !name.starts_with('-')
        && name.bytes().all(is_name_byte)
        && is_secret_key_name(name)
}

fn is_separator_word(arg: &str) -> bool {
    let sep = arg.trim_matches(|c| matches!(c, '"' | '\'' | ','));
    matches!(sep, "=" | ":" | "=>" | ":=")
}

fn upper_env_name(arg: &str) -> Option<&str> {
    let (name, _) = arg.split_once('=')?;
    (name.len() <= 64
        && is_identifier(name)
        && !name.contains(|c: char| c.is_ascii_lowercase())
        && token_kind(name).is_none())
    .then_some(name)
}

/// `-x`, `-vvv`, `-1`, `--`, or `--name` with an optional attached value. A short flag is at
/// most eight letters or eight digits, so a longer or mixed dash-led secret does not end a run.
fn is_flag_shape(arg: &str) -> bool {
    if let Some(long) = arg.strip_prefix("--") {
        let name = split_flag(long).0;
        return long.is_empty()
            || (name.starts_with(|c: char| c.is_ascii_alphabetic())
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')));
    }
    let Some(short) = arg.strip_prefix('-') else {
        return false;
    };
    (1..=8).contains(&short.len())
        && (short.bytes().all(|b| b.is_ascii_alphabetic())
            || short.bytes().all(|b| b.is_ascii_digit()))
}

fn visible(s: &str) -> std::borrow::Cow<'_, str> {
    if s.contains(is_invisible_format) {
        s.chars()
            .filter(|&c| !is_invisible_format(c))
            .collect::<String>()
            .into()
    } else {
        s.into()
    }
}

/// `-HName:value` keeps the header name; any other attached value is masked whole.
fn attached_header_word(arg: &str, rest: &str) -> Step {
    let header = rest.trim_start_matches(|c: char| c == '=' || c.is_whitespace());
    let lead = &arg[..arg.len() - header.len()];
    match header.find([':', '=']) {
        Some(at) if header[at + 1..].trim().is_empty() => Step::keep(Then::Start(Run::Mask)),
        Some(at) => Step::replace(
            format!("{lead}{}{MASK}", &header[..=at]),
            true,
            Then::Start(Run::Mask),
        ),
        None => Step::replace(format!("{lead}{MASK}"), true, Then::Start(Run::Mask)),
    }
}

fn is_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')
}

fn is_name_sep(b: u8) -> bool {
    b.is_ascii_whitespace() || b"=:,;\"'()[]{}<>".contains(&b)
}

/// `%3D` or `%3A`, in either case, read as `=` or `:`.
fn encoded_sep(b: &[u8]) -> Option<u8> {
    match b.get(..3)? {
        [b'%', b'3', c] if c.eq_ignore_ascii_case(&b'd') => Some(b'='),
        [b'%', b'3', c] if c.eq_ignore_ascii_case(&b'a') => Some(b':'),
        _ => None,
    }
}

fn ends_value(b: u8) -> bool {
    b.is_ascii_whitespace() || b",;&\"')]}>".contains(&b)
}

/// The index of the unescaped `quote` at or after `from`.
fn quote_end(b: &[u8], from: usize, quote: u8) -> Option<usize> {
    let mut j = from;
    while j < b.len() {
        match b[j] {
            b'\\' => j += 2,
            c if c == quote => return Some(j),
            _ => j += 1,
        }
    }
    None
}

/// The index of the bracket that closes the one at `open`, past quoted strings; `None` when the
/// word ends first, a bracket is closed by the other type, or nesting goes deeper than
/// [`MAX_DEPTH`].
fn nested_end(b: &[u8], open: usize) -> Option<usize> {
    let mut stack = [0u8; MAX_DEPTH];
    let mut depth = 0;
    let mut j = open;
    while j < b.len() {
        match b[j] {
            c @ (b'{' | b'[') => {
                if depth == MAX_DEPTH {
                    return None;
                }
                stack[depth] = if c == b'{' { b'}' } else { b']' };
                depth += 1;
            }
            c @ (b'}' | b']') => {
                depth -= 1;
                if stack[depth] != c {
                    return None;
                }
                if depth == 0 {
                    return Some(j);
                }
            }
            q @ (b'"' | b'\'') => j = quote_end(b, j + 1, q)?,
            _ => {}
        }
        j += 1;
    }
    None
}

/// The value after a name's separators, and what follows when the word ends first: an object or
/// array up to its matching close, a quoted string up to its closing quote, or a plain value up
/// to the first delimiter.
fn value_span(
    b: &[u8],
    at: usize,
    opener: Option<usize>,
    quote: Option<u8>,
    flag: bool,
    seps: &[u8],
) -> (usize, usize, Then) {
    if let Some(open) = opener {
        return match nested_end(b, open) {
            Some(close) => (open + 1, close, Then::Nothing),
            None => (open + 1, b.len(), Then::Start(Run::Mask)),
        };
    }
    if let Some(q) = quote {
        return match quote_end(b, at, q) {
            Some(close) => (at, close, Then::Nothing),
            None => (at, b.len(), Then::Start(Run::Quote(q))),
        };
    }
    let end = at + b[at..].iter().take_while(|&&c| !ends_value(c)).count();
    // A header may carry its value on into the next word.
    let then = match (end == b.len(), flag) {
        (true, true) => Then::Start(Run::MaskKeepingNames),
        (true, false) if seps.iter().any(|c| b":\"'".contains(c)) => Then::Start(Run::Mask),
        _ => Then::Nothing,
    };
    (at, end, then)
}

/// Masks the value after every secret-like name in a word: a flag, `NAME`, JSON key, query key
/// or dotted name, followed by separators. Names are runs no longer than [`NAME_BYTES`], and
/// each byte is read a bounded number of times, so the scan stays linear.
fn name_values(word: &str) -> Option<Step> {
    let b = word.as_bytes();
    let (mut out, mut copied) = (String::new(), 0);
    let (mut found, mut secret, mut then) = (false, false, Then::Nothing);
    let mut seps = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if !is_name_byte(b[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && is_name_byte(b[i]) {
            i += 1;
        }
        let name = &word[start..i];
        let flag = name.starts_with('-');
        let bare = name.trim_start_matches('-');
        if name.len() > NAME_BYTES {
            continue;
        }
        let mut opener = None;
        seps.clear();
        while i < b.len() {
            if is_name_sep(b[i]) {
                if opener.is_none() && b"{[".contains(&b[i]) {
                    opener = Some(i);
                }
                seps.push(b[i]);
                i += 1;
            } else if b[i] == b'\\' && b.get(i + 1).is_some_and(|c| b"\"'".contains(c)) {
                seps.push(b[i]);
                i += 1;
            } else if let Some(sep) = encoded_sep(&b[i..]) {
                seps.push(sep);
                i += 3;
            } else {
                break;
            }
        }
        let seps = seps.as_slice();
        let keyed = seps.iter().any(|c| b":=".contains(c));
        let named = if flag {
            is_secret_flag_name(bare)
        } else if keyed {
            is_secret_key_name(bare)
        } else {
            is_secret_name(bare)
        };
        if !named {
            continue;
        }
        // The first quote after a quoted name closes it; a later one opens the value.
        let quoted_name = start > 0 && b"\"'".contains(&b[start - 1]);
        let quote = seps.last().copied().filter(|&q| {
            (q == b'"' || q == b'\'')
                && seps.iter().filter(|&&c| c == q).count()
                    > usize::from(quoted_name && b[start - 1] == q)
        });
        if i == b.len() {
            // The value, if any, is in the next word.
            if let (None, Some(q), true) = (opener, quote, flag || keyed) {
                found = true;
                then = Then::Start(Run::Quote(q));
            } else if flag || opener.is_some() || seps.iter().any(|c| b"=:,".contains(c)) {
                found = true;
                then = Then::Start(Run::Mask);
            }
            continue;
        }
        if seps.is_empty() || (!flag && seps.iter().all(u8::is_ascii_whitespace)) {
            continue;
        }
        let (from, to, next) = value_span(b, i, opener, quote, flag, seps);
        i = i.max(to);
        if from >= to {
            continue;
        }
        out.push_str(&word[copied..from]);
        out.push_str(MASK);
        copied = to;
        found = true;
        secret = true;
        then = next;
    }
    if !found {
        return None;
    }
    let text = (copied > 0).then(|| out + &word[copied..]);
    Some(Step { text, secret, then })
}

/// A word that ends in `Bearer` or `Basic` also hides the next word, its credential.
fn redact_word(arg: &str) -> Step {
    let mut step = redact_one_word(arg);
    if matches!(step.then, Then::Nothing) && scheme_values(arg).1 {
        step.then = Then::MaskNext;
    }
    step
}

/// Masks the value after each `Bearer` or `Basic`, in any case, at the start of a word part;
/// also says whether one ends the word, leaving its value in the next word.
fn scheme_values(word: &str) -> (Option<String>, bool) {
    let b = word.as_bytes();
    let lower = word.to_ascii_lowercase();
    let mut ends: Vec<usize> = ["bearer", "basic"]
        .iter()
        .flat_map(|k| lower.match_indices(k))
        .filter(|&(i, _)| i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_'))
        .map(|(i, k)| i + k.len())
        .collect();
    ends.sort_unstable();
    let tail = b.len()
        - b.iter()
            .rev()
            .take_while(|&&c| c.is_ascii_whitespace() || CLOSERS.contains(&char::from(c)))
            .count();
    let (mut out, mut copied) = (String::new(), 0);
    for end in ends {
        if end >= tail {
            let text = (copied > 0).then(|| out + &word[copied..]);
            return (text, true);
        }
        if end < copied {
            continue;
        }
        let sep = usize::from(matches!(b.get(end), Some(b':' | b'=')));
        let start = end
            + sep
            + b[end + sep..]
                .iter()
                .take_while(|c| c.is_ascii_whitespace())
                .count();
        let stop = start + b[start..].iter().take_while(|&&c| !ends_value(c)).count();
        if start == end || stop == start {
            continue;
        }
        out.push_str(&word[copied..start]);
        out.push_str(MASK);
        copied = stop;
    }
    ((copied > 0).then(|| out + &word[copied..]), false)
}

fn redact_one_word(arg: &str) -> Step {
    if let Some(rest) = attached_header(arg) {
        return attached_header_word(arg, rest);
    }
    if arg == "-H" {
        return Step::keep(Then::Start(Run::Mask));
    }
    let scanned = scan_word(arg);
    if arg.starts_with('-')
        && let Some(step) = scanned
    {
        return step;
    }
    let core = trim_punctuation(arg);
    if core.eq_ignore_ascii_case("bearer") || core.eq_ignore_ascii_case("basic") {
        return Step::keep(Then::MaskNext);
    }
    let opened = arg.trim_start_matches(OPENERS);
    let pair = opened
        .split_once('=')
        .filter(|(name, value)| is_identifier(name) && value.contains(|c| c != '='));
    let named_secret = pair.is_some_and(|(name, _)| is_secret_flag_name(name));
    if let Some(kind) = token_kind(core) {
        return Step::replace(MASK.to_string(), kind || named_secret, Then::Nothing);
    }
    if let Some((name, value)) = pair {
        if let Some(kind) = token_kind(name) {
            return Step::replace(MASK.to_string(), kind, Then::Nothing);
        }
        let opening = &arg[..arg.len() - opened.len()];
        let value_secret = token_kind(trim_punctuation(value)) == Some(true);
        // An unclosed quote or bracket carries the value on into the next words.
        let then = match scanned {
            Some(Step {
                then: Then::Start(run),
                ..
            }) => Then::Start(run),
            _ => Then::Nothing,
        };
        return Step::replace(
            format!("{opening}{name}={MASK}"),
            named_secret || value_secret,
            then,
        );
    }
    scanned.unwrap_or_else(|| Step::keep(Then::Nothing))
}

/// Values after `Bearer` and `Basic`, then URLs, then values after secret-like names, then
/// tokens left in the word.
fn scan_word(arg: &str) -> Option<Step> {
    let schemed = scheme_values(arg).0;
    let arg = schemed.as_deref().unwrap_or(arg);
    let urls = redact_urls(arg);
    let base = urls.as_ref().map_or(arg, |(out, _)| out.as_str());
    let named = name_values(base);
    let after = named
        .as_ref()
        .and_then(|step| step.text.as_deref())
        .unwrap_or(base);
    let inner = inner_word(after);
    if schemed.is_none() && urls.is_none() && named.is_none() && inner.is_none() {
        return None;
    }
    let mut secret = schemed.is_some() || urls.as_ref().is_some_and(|(_, secret)| *secret);
    let (mut text, mut then) = (None, Then::Nothing);
    if let Some(step) = named {
        secret |= step.secret;
        (text, then) = (step.text, step.then);
    }
    if let Some(step) = inner {
        secret |= step.secret;
        text = step.text.or(text);
        if !matches!(step.then, Then::Nothing) {
            then = step.then;
        }
    }
    let text = text
        .or_else(|| urls.map(|(out, _)| out))
        .or_else(|| schemed.clone());
    Some(Step { text, secret, then })
}

/// Token prefixes, JWTs and `-H` headers found past a quote, bracket, `=`, `:` or `,`.
fn inner_word(arg: &str) -> Option<Step> {
    if let Some(at) = jwt_start(arg) {
        return Some(Step::replace(
            format!("{}{MASK}", &arg[..at]),
            true,
            Then::Nothing,
        ));
    }
    let bytes = arg.as_bytes();
    for at in 0..bytes.len().saturating_sub(1) {
        let c = bytes[at] as char;
        let next = bytes[at + 1].to_ascii_lowercase();
        // Cheap filter: the first letters of the token prefixes, or a `-H` flag.
        if !INNER_STARTS.contains(&c) || !b"bsgxae-".contains(&next) {
            continue;
        }
        let (lead, rest) = arg.split_at(at + 1);
        let prefixed = |p: &&str| {
            rest.as_bytes()
                .get(..p.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(p.as_bytes()))
        };
        if TOKEN_PREFIXES.iter().any(prefixed) {
            return Some(Step::replace(format!("{lead}{MASK}"), true, Then::Nothing));
        }
        if short_flag_name(rest)
            && let Some(header) = attached_header(rest)
        {
            let step = attached_header_word(rest, header);
            return Some(Step {
                text: step.text.map(|t| format!("{lead}{t}")),
                secret: step.secret,
                then: step.then,
            });
        }
    }
    None
}

/// A flag whose name ends within [`NAME_BYTES`], so scanning every start stays linear.
fn short_flag_name(rest: &str) -> bool {
    rest.len() <= NAME_BYTES
        || rest.as_bytes()[..NAME_BYTES]
            .iter()
            .any(|&b| b == b'=' || b == b':' || b.is_ascii_whitespace())
}

/// The start of `eyJ` followed by two `.`-separated base64url segments.
fn jwt_start(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let segment = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_');
    let run_end = |from: usize| from + bytes[from..].iter().take_while(|&&b| segment(b)).count();
    let mut from = 0;
    while let Some(found) = s[from..].find("eyJ") {
        let at = from + found;
        let first = run_end(at + 3);
        from = first.max(at + 1);
        if bytes.get(first) != Some(&b'.') || first == at + 3 {
            continue;
        }
        let second = run_end(first + 1);
        if second > first + 1 && bytes.get(second) == Some(&b'.') {
            let third = run_end(second + 1);
            if third > second + 1 {
                return Some(at);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    fn get(body: &str) -> McpServerDetails {
        parse_mcp_get(&format!("demo:\n{body}")).unwrap()
    }

    #[test]
    fn names_after_a_flag_with_a_value_are_kept() {
        let list = parse_mcp_list(
            "demo: node srv.mjs --password=fake-pass API_KEY=fake-plain lower=fake-low - ✔ Connected\n",
        );
        assert_eq!(
            list.servers[0].target,
            "node srv.mjs --password=••• API_KEY=••• •••"
        );
        assert_eq!(
            redact_args(&args(&["--api-key", "API_KEY=fake"])),
            args(&["--api-key", MASK])
        );
    }

    #[test]
    fn urls_inside_arguments_are_redacted() {
        assert_eq!(
            redact_args(&args(&["--url=https://u:fake-pass@h.invalid/x?k=v#f"])),
            args(&["--url=https://•••@h.invalid/x?k=•••"])
        );
        assert!(holds_secret(None, &args(&["--url=https://u:p@h.invalid/"])));
        assert_eq!(redact_url("1://u:p@h"), "1://u:p@h");
        assert_eq!(
            redact_args(&args(&["x,https://u:p@h.invalid"])),
            args(&["x,https://•••@h.invalid"])
        );
    }

    #[test]
    fn inline_header_values_and_quoted_tokens_are_masked() {
        assert_eq!(
            redact_args(&args(&["Authorization:Bearer", "fake-token", "-v"])),
            args(&["Authorization:•••", MASK, "-v"])
        );
        assert_eq!(
            redact_detail(r#"body {"access_token":"fake-token"} 'ghp_fake' "sk-fake","#),
            r#"body {"access_token":"•••"} ••• •••"#
        );
        assert_eq!(redact_args(&args(&["\"FOO=bar\""])), args(&["\"FOO=•••"]));
        assert_eq!(
            redact_args(&args(&["Bearer", "--token", "x", "-v"])),
            args(&["Bearer", MASK, MASK, "-v"])
        );
    }

    #[test]
    fn escaped_json_inside_a_string_is_masked() {
        let out =
            redact_detail(r#"Error: {"body":"{\"password\":\"hunter2\",\"user\":\"a\"}"} next"#);
        assert!(!out.contains("hunter2"), "{out}");
        assert!(
            out.starts_with(r#"Error: {"body":"{\"password\":\""#),
            "{out}"
        );
        let out = redact_detail(r#"x {\'api_key\': \'fake-short\'} y"#);
        assert!(!out.contains("fake-short"), "{out}");
        assert_eq!(redact_detail(r"C:\tokens\file.txt"), r"C:\tokens\file.txt");
    }

    #[test]
    fn detail_cut_at_the_bound_masks_the_last_word() {
        let text = format!(
            "{} https://u:fake-pass-long@h.invalid/",
            "w".repeat(FREE_TEXT_BYTES - 8)
        );
        let out = redact_detail(&text);
        assert!(!out.contains("fake"), "{}", &out[out.len() - 40..]);
        assert!(out.ends_with(MASK));
    }

    #[test]
    fn wrapper_on_a_windows_path_with_spaces() {
        let list = parse_mcp_list(
            "w: C:\\Program Files\\Peroun\\peroun-mcp-env.exe run mcp-0123456789abcdef01234567 -- node s.mjs - ✔ Connected\n\
             x: C:\\tools\\a -v peroun-mcp-env run mcp-0123456789abcdef01234567 -- node s.mjs - ✔ Connected\n\
             y: sh peroun-mcp-env run mcp-0123456789abcdef01234567 -- node s.mjs - ✔ Connected\n",
        );
        assert_eq!(list.servers[0].target, "node s.mjs");
        assert!(list.servers[0].in_keychain);
        assert!(!list.servers[1].in_keychain);
        assert!(!list.servers[2].in_keychain);
        let quoted = get(
            "  Command: \"C:\\Peroun\\peroun-mcp-env.exe\"\n  Args: run mcp-0123456789abcdef01234567 -- node\n",
        );
        assert!(quoted.in_keychain);
        assert_eq!(quoted.command.as_deref(), Some("node"));
        assert!(quoted.args.is_empty());
    }

    #[test]
    fn wrapper_on_a_unix_path_with_spaces() {
        let list = parse_mcp_list(
            "m: /Users/a b/Library/Application Support/dev.peroun.desktop/bin/peroun-mcp-env run mcp-0123456789abcdef01234567 -- node s.mjs - ✔ Connected\n\
             l: /home/a b/.local/share/dev.peroun.desktop/bin/peroun-mcp-env run mcp-0123456789abcdef01234567 -- node s.mjs - ✔ Connected\n\
             s: /bin/sh peroun-mcp-env run mcp-0123456789abcdef01234567 -- node s.mjs - ✔ Connected\n\
             f: /usr/bin/a -v /x/peroun-mcp-env run mcp-0123456789abcdef01234567 -- node s.mjs - ✔ Connected\n",
        );
        for server in &list.servers[..2] {
            assert_eq!(server.target, "node s.mjs");
            assert!(server.in_keychain);
        }
        assert!(!list.servers[2].in_keychain);
        assert!(!list.servers[3].in_keychain);
    }

    #[test]
    fn get_tolerates_missing_and_unknown_fields() {
        let d = get("  Type: ws\n  Weird: value\n");
        assert_eq!(d.transport, Transport::Other);
        assert_eq!(d.scope, McpScope::Other);
        assert_eq!(d.status, None);
        assert_eq!(
            get("  URL: https://h.invalid/x\n").transport,
            Transport::Http
        );
        assert_eq!(get("  Command: node\n").transport, Transport::Stdio);
        assert_eq!(get("").transport, Transport::Other);
        let managed = get("  Scope: Enterprise managed config\n");
        assert_eq!(managed.scope, McpScope::Managed);
        assert!(managed.read_only);
        assert_eq!(get("  Scope: Dynamic config\n").scope, McpScope::Other);
        let plugin = parse_mcp_get("plugin:a:b:\n  Type: stdio\n").unwrap();
        assert_eq!(plugin.scope, McpScope::Plugin);
        assert_eq!(parse_mcp_get("demo\n"), None);
        assert_eq!(parse_mcp_get("-bad:\n"), None);
        let url = get("  URL: see https://u:fake-pass@h.invalid/\n");
        assert_eq!(url.url.as_deref(), Some("see https://•••@h.invalid/"));
    }

    #[test]
    fn blocks_keep_only_valid_names() {
        let d = get(
            "  Environment:\n    GOOD=fake-1\n    continued value fake-2\n    9BAD=fake-3\n  Headers:\n    X-Ok: fake-4\n    bad name: fake-5\n    no colon fake-6\n",
        );
        assert_eq!(d.env_names, args(&["GOOD"]));
        assert_eq!(d.header_names, args(&["X-Ok"]));
        assert!(!format!("{d:?}").contains("fake"));

        let many: String = (0..70).map(|i| format!("    V{i}=x\n")).collect();
        let d = get(&format!(
            "  Environment:\n{many}  Args: {}\n",
            "a ".repeat(70)
        ));
        assert_eq!(d.env_names.len(), MAX_ITEMS);
        assert_eq!(d.args.len(), MAX_ITEMS);
    }

    #[test]
    fn list_lines_without_a_glyph_or_status() {
        let list = parse_mcp_list(
            "a: node x.js - ✓ Connected\nb: node y.js\nc: https://h.invalid/x (ws) - ✔ Connected\n",
        );
        assert_eq!(list.servers.len(), 2);
        assert_eq!(list.skipped, 1);
        assert_eq!(list.servers[0].status, McpStatus::Connected);
        assert_eq!(list.servers[0].detail.as_deref(), Some("✓ Connected"));
        assert_eq!(list.servers[1].transport, Transport::Http);
        assert_eq!(list.servers[1].target, "https://h.invalid/x (ws)");
        let bare = parse_mcp_list("a: node x.js - ✔ \n");
        assert_eq!(bare.servers[0].detail.as_deref(), Some("✔"));
        assert_eq!(bare.servers[0].status, McpStatus::Unknown);
    }

    #[test]
    fn holds_secret_for_urls_given_as_text() {
        assert!(holds_secret(Some("see https://u:p@h.invalid/"), &[]));
        assert!(holds_secret(Some("ghp_fake"), &[]));
        assert!(!holds_secret(Some("https://h.invalid/?token"), &[]));
    }
}
