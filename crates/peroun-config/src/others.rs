//! Other agents' configuration files, listed and shown read-only.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_cli::mcp::{is_secret_name, redact_args};
use peroun_paths::{Env, Os};

use crate::document::parse;
use crate::limits::{MAX_LIST_DEPTH, MAX_OTHER_FILES, MAX_SCAN_ENTRIES, SECRET_ONLY_FILES};
use crate::mask::{MASK, mask_words, masked_text};
use Notation::{Json, Jsonc, Markdown as Md, Toml};
use OtherLevel::{Project as P, System as S, User as U};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherLevel {
    System,
    User,
    Project,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notation {
    Json,
    Jsonc,
    Toml,
    Markdown,
}

/// The folder a file's path starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    Home(&'static str),
    Var {
        name: &'static str,
        home: &'static str,
    },
    Project(&'static str),
    System(&'static str),
    VarOrSystem {
        name: &'static str,
        system: &'static str,
    },
}

/// One file an agent reads: a file name or `dir/**/*.ext` below its base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OtherSpec {
    pub agent: &'static str,
    pub level: OtherLevel,
    pub base: Base,
    pub pattern: &'static str,
    pub notation: Notation,
}

const fn row(
    agent: &'static str,
    level: OtherLevel,
    base: Base,
    pattern: &'static str,
    notation: Notation,
) -> OtherSpec {
    OtherSpec {
        agent,
        level,
        base,
        pattern,
        notation,
    }
}

const fn var(name: &'static str, home: &'static str) -> Base {
    Base::Var { name, home }
}

const fn or_system(name: &'static str, system: &'static str) -> Base {
    Base::VarOrSystem { name, system }
}

#[cfg(target_os = "macos")]
const GEMINI_SYSTEM: [&str; 2] = ["GeminiCli/settings.json", "GeminiCli/system-defaults.json"];
#[cfg(not(target_os = "macos"))]
const GEMINI_SYSTEM: [&str; 2] = [
    "gemini-cli/settings.json",
    "gemini-cli/system-defaults.json",
];
#[cfg(target_os = "macos")]
const QWEN_SYSTEM: [&str; 2] = ["QwenCode/settings.json", "QwenCode/system-defaults.json"];
#[cfg(not(target_os = "macos"))]
const QWEN_SYSTEM: [&str; 2] = ["qwen-code/settings.json", "qwen-code/system-defaults.json"];

const CODEX: Base = var("CODEX_HOME", ".codex");
const GEMINI: Base = var("GEMINI_CLI_HOME", "");
const QWEN: Base = var("QWEN_HOME", ".qwen");
const OPENCODE: Base = Base::Home(".config/opencode");
const COPILOT: Base = var("COPILOT_HOME", ".copilot");
const VIBE: Base = var("VIBE_HOME", ".vibe");
const KIMI: Base = var("KIMI_CODE_HOME", ".kimi-code");
const ROOT: Base = Base::Project("");
const GEMINI_DIR: Base = Base::Project(".gemini");
const GEMINI_SETTINGS: Base = or_system("GEMINI_CLI_SYSTEM_SETTINGS_PATH", GEMINI_SYSTEM[0]);
const GEMINI_DEFAULTS: Base = or_system("GEMINI_CLI_SYSTEM_DEFAULTS_PATH", GEMINI_SYSTEM[1]);
const QWEN_SETTINGS: Base = or_system("QWEN_CODE_SYSTEM_SETTINGS_PATH", QWEN_SYSTEM[0]);
const QWEN_DEFAULTS: Base = or_system("QWEN_CODE_SYSTEM_DEFAULTS_PATH", QWEN_SYSTEM[1]);
const OPENCODE_CONFIG: Base = var("OPENCODE_CONFIG", ".config/opencode/opencode.json");
const OPENCODE_DIR: Base = Base::Project(".opencode");
const OPENCODE_SYSTEM: Base = Base::System("opencode");
const GITHUB: Base = Base::Project(".github");
const GITHUB_COPILOT: Base = Base::Project(".github/copilot");
const KIMI_DIR: Base = Base::Project(".kimi-code");

/// The files each agent's makers document, in the spec's order; an empty pattern names the
/// base itself.
pub const AGENT_FILES: &[OtherSpec] = &[
    row("codex-acp", U, CODEX, "config.toml", Toml),
    row("codex-acp", U, CODEX, "AGENTS.md", Md),
    row("codex-acp", P, Base::Project(".codex"), "config.toml", Toml),
    row("codex-acp", P, ROOT, "AGENTS.md", Md),
    row("gemini", U, GEMINI, ".gemini/settings.json", Json),
    row("gemini", U, GEMINI, ".gemini/GEMINI.md", Md),
    row("gemini", U, GEMINI, ".gemini/commands/**/*.toml", Toml),
    row("gemini", P, GEMINI_DIR, "settings.json", Jsonc),
    row("gemini", P, ROOT, "GEMINI.md", Md),
    row("gemini", P, GEMINI_DIR, "commands/**/*.toml", Toml),
    row("gemini", S, GEMINI_SETTINGS, "", Json),
    row("gemini", S, GEMINI_DEFAULTS, "", Json),
    row("qwen", U, QWEN, "settings.json", Json),
    row("qwen", U, QWEN, "QWEN.md", Md),
    row("qwen", P, Base::Project(".qwen"), "settings.json", Jsonc),
    row("qwen", P, ROOT, "QWEN.md", Md),
    row("qwen", S, QWEN_SETTINGS, "", Json),
    row("qwen", S, QWEN_DEFAULTS, "", Json),
    row("opencode", U, OPENCODE_CONFIG, "", Jsonc),
    row("opencode", U, OPENCODE, "opencode.jsonc", Jsonc),
    row("opencode", U, OPENCODE, "AGENTS.md", Md),
    row("opencode", P, ROOT, "opencode.json", Jsonc),
    row("opencode", P, ROOT, "opencode.jsonc", Jsonc),
    row("opencode", P, OPENCODE_DIR, "opencode.json", Jsonc),
    row("opencode", P, OPENCODE_DIR, "opencode.jsonc", Jsonc),
    row("opencode", P, ROOT, "AGENTS.md", Md),
    row("opencode", P, OPENCODE_DIR, "agent/*.md", Md),
    row("opencode", P, OPENCODE_DIR, "command/*.md", Md),
    row("opencode", S, OPENCODE_SYSTEM, "opencode.json", Jsonc),
    row("opencode", S, OPENCODE_SYSTEM, "opencode.jsonc", Jsonc),
    row("copilot", U, COPILOT, "settings.json", Json),
    row("copilot", U, COPILOT, "mcp-config.json", Json),
    row("copilot", U, COPILOT, "lsp-config.json", Json),
    row("copilot", U, COPILOT, "copilot-instructions.md", Md),
    row("copilot", U, COPILOT, "instructions/*.instructions.md", Md),
    row("copilot", U, COPILOT, "agents/*.agent.md", Md),
    row("copilot", U, COPILOT, "skills/*/SKILL.md", Md),
    row("copilot", P, GITHUB, "copilot-instructions.md", Md),
    row("copilot", P, ROOT, "AGENTS.md", Md),
    row("copilot", P, GITHUB_COPILOT, "settings.json", Json),
    row("copilot", P, GITHUB_COPILOT, "settings.local.json", Json),
    row("copilot", P, GITHUB, "mcp.json", Json),
    row("vibe-acp", U, VIBE, "config.toml", Toml),
    row("vibe-acp", U, VIBE, "AGENTS.md", Md),
    row("vibe-acp", P, Base::Project(".vibe"), "config.toml", Toml),
    row("vibe-acp", P, ROOT, "AGENTS.md", Md),
    row("kimi", U, KIMI, "config.toml", Toml),
    row("kimi", U, KIMI, "mcp.json", Json),
    row("kimi", U, KIMI, "AGENTS.md", Md),
    row("kimi", U, Base::Home(".agents"), "AGENTS.md", Md),
    row("kimi", P, KIMI_DIR, "AGENTS.md", Md),
    row("kimi", P, KIMI_DIR, "mcp.json", Json),
    row("kimi", P, ROOT, "AGENTS.md", Md),
    row("kimi", P, ROOT, "agents.md", Md),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherFound {
    pub agent: &'static str,
    pub level: OtherLevel,
    pub label: String,
    pub path: PathBuf,
    pub notation: Notation,
    pub exists: bool,
    pub bytes: Option<u64>,
    /// The base's canonical folder, which a later read checks the file against with `in_base`.
    pub root: Option<PathBuf>,
}

pub fn other_files(env: &Env, system: &Path, project: Option<&Path>) -> Vec<OtherFound> {
    let mut out: Vec<OtherFound> = Vec::new();
    let mut per_agent: HashMap<&str, usize> = HashMap::new();
    for spec in AGENT_FILES {
        let Some((root, prefix)) = resolve(spec.base, env, system, project) else {
            continue;
        };
        let listed = per_agent.entry(spec.agent).or_default();
        let room = MAX_OTHER_FILES.saturating_sub(*listed);
        if room == 0 {
            continue;
        }
        let start = joined(&root, prefix);
        let real_root = fs::canonicalize(&root).ok();
        let mut found = Vec::new();
        if spec.pattern.contains('*') {
            let mut walk = Walk {
                start: &start,
                real_root: real_root.as_deref(),
                entries: 0,
                room,
                out: Vec::new(),
            };
            let segs: Vec<&str> = spec.pattern.split('/').collect();
            walk.walk(&start, &segs, 0);
            for (path, rel) in walk.out {
                let bytes = fs::metadata(&path).ok().map(|m| m.len());
                found.push((path, label(prefix, &rel), true, bytes));
            }
        } else {
            let (path, rel) = match spec.pattern {
                "" => (start, String::new()),
                p => (joined(&start, p), p.to_string()),
            };
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
            let secret = rel.split('/').chain(name.as_deref()).any(is_secret_only);
            if let (false, Some(state)) = (secret, fixed(&path, real_root.as_deref())) {
                let shown = match label(prefix, &rel) {
                    l if l.is_empty() => name.unwrap_or_default(),
                    l => l,
                };
                found.push((path, shown, state.is_some(), state));
            }
        }
        *listed += found.len();
        out.extend(
            found
                .into_iter()
                .map(|(path, label, exists, bytes)| OtherFound {
                    agent: spec.agent,
                    level: spec.level,
                    label,
                    path,
                    notation: spec.notation,
                    exists,
                    bytes,
                    root: real_root.clone(),
                }),
        );
    }
    out
}

/// The folder a base names, and the part of the label that leads to it from there.
fn resolve(
    base: Base,
    env: &Env,
    system: &Path,
    project: Option<&Path>,
) -> Option<(PathBuf, &'static str)> {
    let from_var = |name: &str| {
        env.vars
            .get(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    Some(match base {
        Base::Home(rel) => (env.home.clone(), rel),
        Base::Var { name, home } => match from_var(name) {
            Some(dir) => (dir, ""),
            None => (env.home.clone(), home),
        },
        Base::Project(rel) => (project?.to_path_buf(), rel),
        Base::System(rel) => (system.to_path_buf(), rel),
        Base::VarOrSystem { name, system: rel } => match from_var(name) {
            Some(file) => (file, ""),
            None => (system.to_path_buf(), rel),
        },
    })
}

/// One segment at a time, so a verbatim Windows path never holds a `/`.
fn joined(dir: &Path, rel: &str) -> PathBuf {
    rel.split('/')
        .filter(|s| !s.is_empty())
        .fold(dir.to_path_buf(), |p, s| p.join(s))
}

fn label(prefix: &str, rel: &str) -> String {
    [prefix, rel]
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("/")
}

fn is_secret_only(name: &str) -> bool {
    SECRET_ONLY_FILES
        .iter()
        .any(|s| s.eq_ignore_ascii_case(name))
}

/// A fixed name's size when it is a file, `Some(None)` when it is not there, and `None` when a
/// link leads it out of its base or to a sign-in name.
fn fixed(path: &Path, real_root: Option<&Path>) -> Option<Option<u64>> {
    if fs::symlink_metadata(path).is_err() {
        // Where the nearest folder there leads is where the file would be read from.
        let near = path
            .ancestors()
            .skip(1)
            .find(|a| fs::symlink_metadata(a).is_ok());
        let led_out = match (real_root, near.map(fs::canonicalize)) {
            (Some(root), Some(Ok(real))) => !in_base(&real, root),
            (Some(_), _) => true,
            (None, _) => false,
        };
        return (!led_out).then_some(None);
    }
    let Ok(real) = fs::canonicalize(path) else {
        return Some(None);
    };
    if !real_root.is_some_and(|r| in_base(&real, r)) {
        return None;
    }
    Some(
        fs::metadata(&real)
            .ok()
            .filter(|m| m.is_file())
            .map(|m| m.len()),
    )
}

/// Whether a canonical path lies in a base's canonical folder with no sign-in name on the way.
pub fn in_base(real: &Path, real_root: &Path) -> bool {
    real.strip_prefix(real_root).is_ok_and(|rel| {
        !rel.components()
            .any(|c| is_secret_only(&c.as_os_str().to_string_lossy()))
    })
}

fn wild(seg: &str, name: &str) -> bool {
    match seg.split_once('*') {
        Some((pre, post)) => {
            name.len() >= pre.len() + post.len() && name.starts_with(pre) && name.ends_with(post)
        }
        None => seg == name,
    }
}

/// A pattern's walk: no link followed out of the base, no sign-in name entered or listed.
struct Walk<'a> {
    start: &'a Path,
    real_root: Option<&'a Path>,
    entries: usize,
    room: usize,
    out: Vec<(PathBuf, String)>,
}

impl Walk<'_> {
    /// `deep` is how many folders `**` has matched so far.
    fn walk(&mut self, dir: &Path, segs: &[&str], deep: usize) {
        let Some((first, rest)) = segs.split_first() else {
            return;
        };
        if *first == "**" {
            self.walk(dir, rest, 0);
        }
        for (name, path, is_dir) in self.list(dir) {
            if self.out.len() >= self.room {
                return;
            }
            if *first == "**" {
                if is_dir && deep < MAX_LIST_DEPTH {
                    self.walk(&path, segs, deep + 1);
                }
            } else if wild(first, &name) {
                match (rest.is_empty(), is_dir) {
                    (true, false) => {
                        let rel = self.rel_of(&path);
                        self.out.push((path, rel));
                    }
                    (false, true) => self.walk(&path, rest, deep),
                    _ => {}
                }
            }
        }
    }

    fn inside(&self, path: &Path) -> bool {
        fs::canonicalize(path).is_ok_and(|real| self.real_root.is_some_and(|r| in_base(&real, r)))
    }

    fn rel_of(&self, path: &Path) -> String {
        let rel = path.strip_prefix(self.start).unwrap_or(path);
        rel.components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/")
    }

    /// A folder's entries by name, each a file or a folder once a link inside the base is
    /// followed.
    fn list(&mut self, dir: &Path) -> Vec<(String, PathBuf, bool)> {
        // A linked ancestor, the walk's own start included, would lead every entry out.
        if !self.inside(dir) {
            return Vec::new();
        }
        let Ok(reader) = fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for item in reader {
            if self.entries >= MAX_SCAN_ENTRIES {
                break;
            }
            self.entries += 1;
            let Ok(item) = item else { continue };
            let name = item.file_name().to_string_lossy().into_owned();
            if is_secret_only(&name) {
                continue;
            }
            let path = item.path();
            let Ok(mut meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                match fs::metadata(&path) {
                    Ok(target) if self.inside(&path) => meta = target,
                    _ => continue,
                }
            }
            if meta.is_dir() || meta.is_file() {
                out.push((name, path, meta.is_dir()));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
}

/// The folder system-wide configuration lives under.
pub fn system_root(env: &Env) -> PathBuf {
    match env.os {
        Os::Windows => PathBuf::from(
            env.vars
                .get("PROGRAMDATA")
                .map_or("C:\\ProgramData", String::as_str),
        ),
        Os::Macos => PathBuf::from("/Library/Application Support"),
        Os::Linux => PathBuf::from("/etc"),
    }
}

/// The text with its secret values hidden, and how many were.
pub fn masked_lines(text: &str, notation: Notation) -> (String, usize) {
    let parsed = match notation {
        Json => parse(text).ok(),
        Jsonc => parse(&without_comments(text)).ok(),
        Toml | Md => None,
    };
    let start = parsed
        .as_ref()
        .map_or_else(|| text.to_string(), masked_text);
    let mut state = Lines::default();
    let mut out = String::with_capacity(start.len());
    for piece in start.split_inclusive('\n') {
        let body = piece.trim_end_matches(['\n', '\r']);
        let words = match notation == Md || !body.contains(['"', '\'']) {
            true => mask_words(body),
            false => body.to_string(),
        };
        out.push_str(&state.line(&words, notation));
        out.push_str(&piece[body.len()..]);
        if notation == Md {
            state.arrays.clear();
        }
    }
    let count = out
        .matches(MASK)
        .count()
        .saturating_sub(text.matches(MASK).count() + state.continued);
    (out, count)
}

/// JSON with its `//` and `/* */` comments removed, every line end kept.
fn without_comments(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut i, mut from) = (0, 0);
    while i < b.len() {
        match b[i] {
            b'"' => i = string_end(text, i, b'"'),
            b'/' if b.get(i + 1) == Some(&b'/') => {
                out.push_str(text[from..i].trim_end_matches([' ', '\t']));
                let end = text[i..].find('\n').map_or(b.len(), |n| i + n);
                i = if text[..end].ends_with('\r') {
                    end - 1
                } else {
                    end
                };
                from = i;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                out.push_str(&text[from..i]);
                let end = text[i + 2..].find("*/").map_or(b.len(), |n| i + n + 4);
                out.extend(text[i..end].chars().filter(|c| *c == '\n'));
                i = end;
                from = i;
            }
            _ => i += 1,
        }
    }
    out.push_str(&text[from..]);
    out
}

/// The byte after the string that opens at `start`; the line's end when it is not closed.
fn string_end(text: &str, start: usize, quote: u8) -> usize {
    let b = text.as_bytes();
    let mut i = start + 1;
    while i < b.len() && b[i] != b'\n' {
        match b[i] {
            b'\\' if quote == b'"' => i += 2,
            c if c == quote => return i + 1,
            _ => i += 1,
        }
    }
    i.min(b.len())
}

/// What a line passes on to the next: a masked value that has not ended yet, and open arrays.
#[derive(Default)]
struct Lines {
    /// The closing delimiter of a multi-line string being masked.
    multi: Option<&'static str>,
    /// A secret name's value starts on the next line that is not empty.
    pending: bool,
    /// Open arrays, each true when every string in it is masked.
    arrays: Vec<bool>,
    /// The array's last string named a secret, so the next one is masked.
    after_flag: bool,
    /// Masks on the later lines of a multi-line string, which are not values of their own.
    continued: usize,
}

const QUOTED_MASK: &str = "\"•••\"";

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.')
}

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && matches!(b[i], b' ' | b'\t') {
        i += 1;
    }
    i
}

/// A string that names a secret as the word rule reads arguments, as `--token` does.
fn is_flag(word: &str) -> bool {
    let shown = redact_args(&[word.to_string(), "sample".to_string()]);
    shown.get(1).is_some_and(|s| s == MASK)
}

/// A string's text without its quotes.
fn inner(line: &str, start: usize, end: usize) -> &str {
    let b = line.as_bytes();
    let closed = end > start + 1 && b[end - 1] == b[start];
    &line[start + 1..if closed { end - 1 } else { end }]
}

fn splice(line: &str, mut cuts: Vec<(usize, usize, String)>) -> String {
    cuts.sort_by_key(|c| c.0);
    let mut out = String::with_capacity(line.len());
    let mut at = 0;
    for (start, end, with) in cuts {
        if start < at {
            continue;
        }
        out.push_str(&line[at..start]);
        out.push_str(&with);
        at = end;
    }
    out.push_str(&line[at..]);
    out
}

impl Lines {
    fn line(&mut self, line: &str, notation: Notation) -> String {
        let b = line.as_bytes();
        let mut cuts: Vec<(usize, usize, String)> = Vec::new();
        let mut i = 0;
        if let Some(delim) = self.multi {
            let start = skip_ws(b, 0);
            match line.find(delim) {
                Some(end) => {
                    i = end + delim.len();
                    cuts.push((start.min(end), i, MASK.to_string()));
                    self.continued += 1;
                    self.multi = None;
                }
                None => {
                    if start < b.len() {
                        cuts.push((start, b.len(), MASK.to_string()));
                        self.continued += 1;
                    }
                    return splice(line, cuts);
                }
            }
        }
        if self.pending {
            let start = skip_ws(b, i);
            if start == b.len() {
                return splice(line, cuts);
            }
            self.pending = false;
            i = self.value(line, start, notation, &mut cuts);
        }
        while i < b.len() {
            match b[i] {
                b'"' | b'\'' if b[i] == b'"' || notation == Toml => {
                    let end = string_end(line, i, b[i]);
                    let next = skip_ws(b, end);
                    let key = next < b.len()
                        && (b[next] == b':' || (b[next] == b'=' && b.get(next + 1) != Some(&b'=')));
                    if key {
                        let name = inner(line, i, end);
                        i = next + 1;
                        if is_secret_name(name) {
                            i = self.value(line, skip_ws(b, i), notation, &mut cuts);
                        }
                        continue;
                    }
                    let word = inner(line, i, end);
                    let all = self.arrays.last().copied();
                    if all.is_some_and(|all| all || self.after_flag) {
                        cuts.push((i, end, QUOTED_MASK.to_string()));
                    } else if notation != Md {
                        let shown = mask_words(word);
                        if shown != word {
                            cuts.push((i + 1, i + 1 + word.len(), shown));
                        }
                    }
                    if all.is_some() {
                        self.after_flag = is_flag(word);
                    }
                    i = end;
                }
                b'[' => {
                    let all = self.arrays.last().copied().unwrap_or(false);
                    self.arrays.push(all);
                    self.after_flag = false;
                    i += 1;
                }
                b']' => {
                    self.arrays.pop();
                    self.after_flag = false;
                    i += 1;
                }
                b'#' if notation == Toml => {
                    cuts.push((i, b.len(), mask_words(&line[i..])));
                    break;
                }
                b'/' if matches!(notation, Json | Jsonc) && b.get(i + 1) == Some(&b'/') => {
                    cuts.push((i, b.len(), mask_words(&line[i..])));
                    break;
                }
                c if is_ident(c) && (i == 0 || !is_ident(b[i - 1])) => {
                    let mut end = i;
                    while end < b.len() && is_ident(b[end]) {
                        end += 1;
                    }
                    let next = skip_ws(b, end);
                    let assigns =
                        next < b.len() && b[next] == b'=' && b.get(next + 1) != Some(&b'=');
                    let name = &line[i..end];
                    i = end;
                    if assigns && is_secret_name(name) {
                        i = self.value(line, skip_ws(b, next + 1), notation, &mut cuts);
                    }
                }
                _ => i += 1,
            }
        }
        splice(line, cuts)
    }

    /// Masks the value that starts at `p`, and answers where reading goes on.
    fn value(
        &mut self,
        line: &str,
        p: usize,
        notation: Notation,
        cuts: &mut Vec<(usize, usize, String)>,
    ) -> usize {
        let b = line.as_bytes();
        let rest = &line[p..];
        let comment = (notation == Toml && rest.starts_with('#'))
            || (matches!(notation, Json | Jsonc) && rest.starts_with("//"));
        if rest.is_empty() || comment {
            self.pending = true;
            return b.len();
        }
        if notation == Toml
            && let Some(delim) = ["\"\"\"", "\'\'\'"]
                .into_iter()
                .find(|d| rest.starts_with(d))
        {
            return match rest[3..].find(delim) {
                Some(n) => {
                    let end = p + 3 + n + 3;
                    cuts.push((p, end, MASK.to_string()));
                    end
                }
                None => {
                    cuts.push((p, b.len(), MASK.to_string()));
                    self.multi = Some(delim);
                    b.len()
                }
            };
        }
        match b[p] {
            q @ (b'"' | b'\'') if q == b'"' || notation == Toml => {
                let end = string_end(line, p, q);
                let with = if q == b'"' {
                    QUOTED_MASK
                } else {
                    "'•••'"
                };
                cuts.push((p, end, with.to_string()));
                end
            }
            b'[' => {
                self.arrays.push(true);
                self.after_flag = false;
                p + 1
            }
            b'{' => p,
            _ => {
                let stop = |i: usize| match notation {
                    Json | Jsonc => matches!(b[i], b',' | b'}' | b']'),
                    Toml => matches!(b[i], b'#' | b',' | b'}' | b']'),
                    Md => b[i] == b'#' && i > p && b[i - 1].is_ascii_whitespace(),
                };
                let end = (p..b.len()).find(|i| stop(*i)).unwrap_or(b.len());
                let value_end = p + line[p..end].trim_end().len();
                if &line[p..value_end] != MASK {
                    cuts.push((p, value_end, MASK.to_string()));
                }
                end
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_at(home: PathBuf, vars: &[(&str, &str)]) -> Env {
        Env {
            os: if cfg!(target_os = "macos") {
                Os::Macos
            } else if cfg!(windows) {
                Os::Windows
            } else {
                Os::Linux
            },
            home,
            vars: vars
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            path: Vec::new(),
        }
    }

    #[test]
    fn system_root_is_the_systems_folder() {
        let fake = if cfg!(windows) {
            "C:\\FakeProgramData"
        } else {
            "/fake/program-data"
        };
        let env = env_at(PathBuf::from("/fake/home"), &[("PROGRAMDATA", fake)]);
        let want = if cfg!(windows) {
            PathBuf::from(fake)
        } else if cfg!(target_os = "macos") {
            PathBuf::from("/Library/Application Support")
        } else {
            PathBuf::from("/etc")
        };
        assert_eq!(system_root(&env), want);
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_start_folder_is_not_walked() {
        let tmp = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let (home, project, outside) = (base.join("home"), base.join("p"), base.join("out"));
        for dir in [
            &home,
            &project,
            &outside.join("commands"),
            &outside.join("agent"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(outside.join("commands/leak.toml"), "x = 1\n").unwrap();
        fs::write(outside.join("agent/leak.md"), "fake\n").unwrap();
        fs::write(outside.join("settings.json"), "{}\n").unwrap();
        for name in [".gemini", ".opencode", ".github"] {
            std::os::unix::fs::symlink(&outside, project.join(name)).unwrap();
        }
        std::os::unix::fs::symlink(&outside, home.join(".copilot")).unwrap();
        let found = other_files(&env_at(home, &[]), &base.join("sys"), Some(&project));
        let leaked: Vec<_> = found
            .iter()
            .filter(|f| {
                f.exists && fs::canonicalize(&f.path).is_ok_and(|r| r.starts_with(&outside))
            })
            .collect();
        assert!(leaked.is_empty(), "{leaked:?}");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_sign_in_file_inside_the_base_is_not_listed() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let (home, project) = (base.join("home"), base.join("p"));
        let secrets = project.join(".gemini/mcp-secrets");
        for dir in [
            &home.join(".codex"),
            &secrets,
            &project.join(".opencode/agent"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(home.join(".codex/auth.json"), "{\"token\": \"fake\"}\n").unwrap();
        symlink(home.join(".codex/auth.json"), home.join(".codex/AGENTS.md")).unwrap();
        fs::write(secrets.join("leak.toml"), "x = 1\n").unwrap();
        fs::create_dir_all(project.join(".gemini/commands")).unwrap();
        symlink(&secrets, project.join(".gemini/commands/s")).unwrap();
        fs::write(project.join(".env"), "FAKE=1\n").unwrap();
        symlink(project.join(".env"), project.join(".opencode/agent/x.md")).unwrap();
        let found = other_files(&env_at(home, &[]), &base.join("sys"), Some(&project));
        let leaked: Vec<_> = found
            .iter()
            .filter(|f| {
                fs::canonicalize(&f.path).is_ok_and(|r| {
                    r.components()
                        .any(|c| is_secret_only(&c.as_os_str().to_string_lossy()))
                })
            })
            .collect();
        assert!(leaked.is_empty(), "{leaked:?}");
    }

    #[cfg(unix)]
    #[test]
    fn a_missing_file_under_a_linked_folder_is_not_listed() {
        let tmp = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let (home, project, outside) = (base.join("home"), base.join("p"), base.join("out"));
        for dir in [&home, &project, &outside] {
            fs::create_dir_all(dir).unwrap();
        }
        std::os::unix::fs::symlink(&outside, project.join(".codex")).unwrap();
        let found = other_files(&env_at(home, &[]), &base.join("sys"), Some(&project));
        let below: Vec<_> = found
            .iter()
            .filter(|f| f.path.starts_with(project.join(".codex")))
            .collect();
        assert!(below.is_empty(), "{below:?}");
    }

    #[cfg(unix)]
    #[test]
    fn in_base_refuses_paths_out_of_the_base_or_below_a_sign_in_name() {
        let root = Path::new("/fake/home");
        assert!(in_base(&root.join(".codex/AGENTS.md"), root));
        assert!(in_base(root, root));
        assert!(!in_base(&root.join(".codex/auth.json"), root));
        assert!(!in_base(&root.join("mcp-secrets/a.toml"), root));
        assert!(!in_base(Path::new("/fake/other/AGENTS.md"), root));
    }

    #[test]
    fn a_multi_line_string_counts_once() {
        let (shown, count) = masked_lines("key = '''\nFAKE_1\nFAKE_2'''\nx = 1\n", Toml);
        assert_eq!(count, 1, "{shown}");
        assert!(!shown.contains("FAKE"), "{shown}");
        let (_, count) = masked_lines("api_key = \"\"\"\nFAKE_1\n\"\"\"\n", Toml);
        assert_eq!(count, 1);
    }

    #[test]
    fn crlf_comment_lines_keep_their_line_end() {
        let text = "{\r\n  // a note\r\n  \"a\": 1\r\n}\r\n";
        assert_eq!(without_comments(text), "{\r\n\r\n  \"a\": 1\r\n}\r\n");
        let (shown, _) = masked_lines(text, Jsonc);
        assert_eq!(shown.matches("\r\n").count(), 4, "{shown:?}");
    }
}
