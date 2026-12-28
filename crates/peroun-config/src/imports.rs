//! The files an instruction file imports with `@path` lines, followed hop by hop.

use std::collections::{HashMap, VecDeque};
use std::path::{Component, Path, PathBuf};

use crate::limits::{MAX_IMPORT_DEPTH, MAX_IMPORTS, MAX_PATH_CHARS};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub spec: String,
    pub path: PathBuf,
    pub from: PathBuf,
    pub depth: usize,
    pub found: bool,
    pub repeat: bool,
    pub skipped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportRead {
    Text(String),
    Missing,
    /// Not read, not even checked.
    Skipped,
}

/// The `@` specs of a Markdown text in order, without the `@`, outside code spans and fences.
pub fn import_specs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    for line in text.lines() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let lead = line.trim_start_matches([' ', '\t']);
        let marker = fence_marker(lead);
        match (fence, marker) {
            (Some((c, n)), Some((m, k))) if m == c && k >= n && lead[k..].trim().is_empty() => {
                fence = None;
                continue;
            }
            (Some(_), _) => continue,
            (None, Some(open)) => {
                fence = Some(open);
                continue;
            }
            (None, None) => {}
        }
        line_specs(line, &mut out);
    }
    out
}

// A run of three or more backticks or tildes opening the line.
fn fence_marker(lead: &str) -> Option<(char, usize)> {
    let c = lead.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = lead.chars().take_while(|x| *x == c).count();
    (n >= 3).then_some((c, n))
}

fn line_specs(line: &str, out: &mut Vec<String>) {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            let n = run_at(&chars, i);
            i = match closing(&chars, i + n, n) {
                Some(end) => end + n,
                None => i + n,
            };
            continue;
        }
        let starts = i == 0 || chars[i - 1].is_whitespace();
        if c == '@' && starts {
            let (spec, end) = path_at(&chars, i + 1);
            if let Some(spec) = trimmed(&spec) {
                out.push(spec);
            }
            i = end;
            continue;
        }
        i += 1;
    }
}

fn run_at(chars: &[char], at: usize) -> usize {
    chars[at..].iter().take_while(|c| **c == '`').count()
}

// Where the next backtick run of exactly `n` starts, from `from`.
fn closing(chars: &[char], from: usize, n: usize) -> Option<usize> {
    let mut i = from;
    while i < chars.len() {
        if chars[i] == '`' {
            let k = run_at(chars, i);
            if k == n {
                return Some(i);
            }
            i += k;
        } else {
            i += 1;
        }
    }
    None
}

// The path from `at` to the next whitespace a backslash does not escape.
fn path_at(chars: &[char], at: usize) -> (String, usize) {
    let mut spec = String::new();
    let mut i = at;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && chars.get(i + 1) == Some(&' ') {
            spec.push(' ');
            i += 2;
            continue;
        }
        if c.is_whitespace() {
            break;
        }
        spec.push(c);
        i += 1;
    }
    (spec, i)
}

fn trimmed(spec: &str) -> Option<String> {
    let spec = spec.trim_end_matches(['.', ',', ';', ':', ')']);
    (!spec.is_empty()).then(|| spec.chars().take(MAX_PATH_CHARS).collect())
}

/// `file`'s imports breadth first, each path followed once; `read` decides what each file holds.
pub fn follow(file: &Path, home: &Path, read: &dyn Fn(&Path) -> ImportRead) -> Vec<Import> {
    let mut out = Vec::new();
    let ImportRead::Text(text) = read(file) else {
        return out;
    };
    // Each path listed: whether it was found and skipped, and whether its repeat is listed.
    let mut listed: HashMap<PathBuf, (bool, bool, bool)> =
        HashMap::from([(fold(file), (true, false, false))]);
    let mut queue = VecDeque::from([(file.to_path_buf(), text, 0usize)]);
    while let Some((from, text, depth)) = queue.pop_front() {
        if depth >= MAX_IMPORT_DEPTH {
            continue;
        }
        for spec in import_specs(&text) {
            if out.len() >= MAX_IMPORTS {
                return out;
            }
            let path = resolve(&spec, &from, home);
            let mut import = Import {
                spec,
                path: path.clone(),
                from: from.clone(),
                depth: depth + 1,
                found: false,
                repeat: false,
                skipped: false,
            };
            if let Some((found, skipped, shown)) = listed.get_mut(&path) {
                if !*shown {
                    *shown = true;
                    import.found = *found;
                    import.skipped = *skipped;
                    import.repeat = true;
                    out.push(import);
                }
                continue;
            }
            match read(&path) {
                ImportRead::Text(next) => {
                    import.found = true;
                    queue.push_back((path.clone(), next, depth + 1));
                }
                ImportRead::Missing => {}
                ImportRead::Skipped => import.skipped = true,
            }
            listed.insert(path, (import.found, import.skipped, false));
            out.push(import);
        }
    }
    out
}

fn resolve(spec: &str, from: &Path, home: &Path) -> PathBuf {
    let joined = if spec == "~" {
        home.to_path_buf()
    } else if let Some(rest) = spec.strip_prefix("~/") {
        home.join(rest)
    } else if Path::new(spec).is_absolute() || Path::new(spec).has_root() {
        PathBuf::from(spec)
    } else {
        from.parent().unwrap_or(Path::new("")).join(spec)
    };
    fold(&joined)
}

/// `path` with `.` and `..` folded by name, no link followed.
pub fn fold(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => out.push(".."),
            },
            other => out.push(other),
        }
    }
    out
}
