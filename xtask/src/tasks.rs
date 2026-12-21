use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

pub const PROGRESS_START: &str = "<!-- progress:start -->";
pub const PROGRESS_END: &str = "<!-- progress:end -->";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Planned,
    Todo,
    InProgress,
    Blocked,
    Done,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Todo => "todo",
            Self::InProgress => "in-progress",
            Self::Blocked => "blocked",
            Self::Done => "done",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "planned" => Self::Planned,
            "todo" => Self::Todo,
            "in-progress" => Self::InProgress,
            "blocked" => Self::Blocked,
            "done" => Self::Done,
            _ => return None,
        })
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskFile {
    pub id: String,
    pub title: String,
    pub plan: String,
    pub status: Status,
    pub depends_on: Vec<String>,
    pub test_commit: Option<String>,
    pub feat_commit: Option<String>,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskError {
    Parse { path: PathBuf, msg: String },
    DuplicateId(String),
    UnknownDependency { id: String, dep: String },
    DependencyCycle(Vec<String>),
    DoneWithoutFeatCommit(String),
    BadIdFormat(String),
}

impl fmt::Display for TaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse { path, msg } => write!(f, "{}: {msg}", path.display()),
            Self::DuplicateId(id) => write!(f, "duplicate task id {id}"),
            Self::UnknownDependency { id, dep } => {
                write!(f, "{id} depends on unknown task {dep}")
            }
            Self::DependencyCycle(ids) => write!(f, "dependency cycle: {}", ids.join(" -> ")),
            Self::DoneWithoutFeatCommit(id) => write!(f, "{id} is done but has no feat_commit"),
            Self::BadIdFormat(id) => {
                write!(f, "task id {id:?} does not match P<n>-T<nn> or P<n>-S<n>")
            }
        }
    }
}

/// `^P\d+-(T\d{2}|S\d)$`
pub fn is_valid_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix('P') else {
        return false;
    };
    let Some((plan, item)) = rest.split_once('-') else {
        return false;
    };
    let digits = |s: &str, n: Option<usize>| {
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && n.is_none_or(|n| s.len() == n)
    };
    if !digits(plan, None) {
        return false;
    }
    if let Some(n) = item.strip_prefix('T') {
        digits(n, Some(2))
    } else if let Some(n) = item.strip_prefix('S') {
        digits(n, Some(1))
    } else {
        false
    }
}

fn plan_number(id: &str) -> Option<u64> {
    id.strip_prefix('P')?.split_once('-')?.0.parse().ok()
}

pub fn load_tasks(dir: &Path) -> Result<Vec<TaskFile>, Vec<TaskError>> {
    let mut errors = Vec::new();
    let mut paths = Vec::new();
    match fs::read_dir(dir) {
        Ok(entries) => {
            for entry in entries {
                let path = match entry {
                    Ok(entry) => entry.path(),
                    Err(e) => {
                        errors.push(TaskError::Parse {
                            path: dir.to_path_buf(),
                            msg: e.to_string(),
                        });
                        continue;
                    }
                };
                let is_md = path.extension().is_some_and(|e| e == "md");
                let is_readme = path.file_name().is_some_and(|n| n == "README.md");
                if is_md && !is_readme && path.is_file() {
                    paths.push(path);
                }
            }
        }
        Err(e) => {
            return Err(vec![TaskError::Parse {
                path: dir.to_path_buf(),
                msg: e.to_string(),
            }]);
        }
    }
    paths.sort();

    let mut tasks = Vec::new();
    for path in paths {
        let parsed = fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| parse_task(&text, &path));
        match parsed {
            Ok(task) => tasks.push(task),
            Err(msg) => errors.push(TaskError::Parse { path, msg }),
        }
    }

    validate(&tasks, &mut errors);
    if errors.is_empty() {
        Ok(tasks)
    } else {
        Err(errors)
    }
}

fn validate(tasks: &[TaskFile], errors: &mut Vec<TaskError>) {
    let mut seen = HashSet::new();
    let mut reported = HashSet::new();
    for t in tasks {
        if !is_valid_id(&t.id) {
            errors.push(TaskError::BadIdFormat(t.id.clone()));
        }
        if !seen.insert(t.id.as_str()) && reported.insert(t.id.as_str()) {
            errors.push(TaskError::DuplicateId(t.id.clone()));
        }
        if t.status == Status::Done && t.feat_commit.is_none() {
            errors.push(TaskError::DoneWithoutFeatCommit(t.id.clone()));
        }
    }
    for t in tasks {
        for dep in &t.depends_on {
            if !seen.contains(dep.as_str()) {
                errors.push(TaskError::UnknownDependency {
                    id: t.id.clone(),
                    dep: dep.clone(),
                });
            }
        }
    }
    errors.extend(
        find_cycles(tasks)
            .into_iter()
            .map(TaskError::DependencyCycle),
    );
}

fn find_cycles(tasks: &[TaskFile]) -> Vec<Vec<String>> {
    let mut graph: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for t in tasks {
        graph
            .entry(t.id.as_str())
            .or_default()
            .extend(t.depends_on.iter().map(String::as_str));
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        Visiting,
        Done,
    }
    fn visit<'a>(
        node: &'a str,
        graph: &BTreeMap<&'a str, Vec<&'a str>>,
        marks: &mut HashMap<&'a str, Mark>,
        stack: &mut Vec<&'a str>,
        cycles: &mut Vec<Vec<String>>,
    ) {
        marks.insert(node, Mark::Visiting);
        stack.push(node);
        for &next in graph.get(node).into_iter().flatten() {
            if !graph.contains_key(next) {
                continue;
            }
            match marks.get(next) {
                Some(Mark::Visiting) => {
                    let start = stack.iter().position(|&n| n == next).unwrap_or(0);
                    cycles.push(stack[start..].iter().map(|s| (*s).to_string()).collect());
                }
                Some(Mark::Done) => {}
                None => visit(next, graph, marks, stack, cycles),
            }
        }
        stack.pop();
        marks.insert(node, Mark::Done);
    }

    let mut marks = HashMap::new();
    let mut cycles = Vec::new();
    for &node in graph.keys() {
        if !marks.contains_key(node) {
            visit(node, &graph, &mut marks, &mut Vec::new(), &mut cycles);
        }
    }
    cycles
}

const KEYS: [&str; 7] = [
    "id",
    "title",
    "plan",
    "status",
    "depends_on",
    "test_commit",
    "feat_commit",
];

#[derive(Debug)]
enum Value {
    Null,
    Str(String),
    List(Vec<String>),
}

fn parse_task(text: &str, path: &Path) -> Result<TaskFile, String> {
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r'));
    if lines.next().map(str::trim_end) != Some("---") {
        return Err("missing front matter: the file must start with a `---` line".into());
    }
    let mut fields: HashMap<&str, Value> = HashMap::new();
    let mut closed = false;
    for (n, line) in lines.enumerate() {
        let line_no = n + 2;
        if line.trim_end() == "---" {
            closed = true;
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (key, raw) = line
            .split_once(':')
            .ok_or_else(|| format!("line {line_no}: expected `key: value`"))?;
        let key = key.trim();
        let Some(&known) = KEYS.iter().find(|k| **k == key) else {
            return Err(format!("line {line_no}: unknown key `{key}`"));
        };
        let value = parse_value(raw).map_err(|e| format!("line {line_no}: {e}"))?;
        if fields.insert(known, value).is_some() {
            return Err(format!("line {line_no}: key `{key}` repeated"));
        }
    }
    if !closed {
        return Err("front matter is not closed by a `---` line".into());
    }

    let mut take = |key: &str| {
        fields
            .remove(key)
            .ok_or_else(|| format!("missing key `{key}`"))
    };
    let string = |key: &str, v: Value| match v {
        Value::Str(s) if !s.is_empty() => Ok(s),
        _ => Err(format!("`{key}` must be a non-empty string")),
    };
    let optional = |key: &str, v: Value| match v {
        Value::Null => Ok(None),
        Value::Str(s) if !s.is_empty() => Ok(Some(s)),
        _ => Err(format!("`{key}` must be null or a non-empty string")),
    };

    let id = string("id", take("id")?)?;
    let title = string("title", take("title")?)?;
    let plan = string("plan", take("plan")?)?;
    let status_raw = string("status", take("status")?)?;
    let status = Status::parse(&status_raw).ok_or_else(|| {
        format!("`status` must be planned, todo, in-progress, blocked or done, not `{status_raw}`")
    })?;
    let depends_on = match take("depends_on")? {
        Value::List(items) => items,
        _ => return Err("`depends_on` must be a list such as [P1-T01]".into()),
    };
    let test_commit = optional("test_commit", take("test_commit")?)?;
    let feat_commit = optional("feat_commit", take("feat_commit")?)?;

    Ok(TaskFile {
        id,
        title,
        plan,
        status,
        depends_on,
        test_commit,
        feat_commit,
        path: path.to_path_buf(),
    })
}

fn parse_value(raw: &str) -> Result<Value, String> {
    let s = strip_comment(raw).trim();
    if s.is_empty() || s == "null" || s == "~" {
        return Ok(Value::Null);
    }
    if let Some(inner) = s.strip_prefix('[') {
        let inner = inner
            .strip_suffix(']')
            .ok_or("list is not closed by `]`")?
            .trim();
        if inner.is_empty() {
            return Ok(Value::List(Vec::new()));
        }
        return inner
            .split(',')
            .map(|item| match parse_scalar(item.trim())? {
                Some(v) if !v.is_empty() => Ok(v),
                _ => Err("list items must be non-empty strings".to_string()),
            })
            .collect::<Result<_, _>>()
            .map(Value::List);
    }
    Ok(parse_scalar(s)?.map_or(Value::Null, Value::Str))
}

fn parse_scalar(s: &str) -> Result<Option<String>, String> {
    if let Some(body) = s.strip_prefix('"') {
        let body = body
            .strip_suffix('"')
            .ok_or("double-quoted string is not closed")?;
        let mut out = String::new();
        let mut chars = body.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    other => {
                        return Err(format!("unsupported escape `\\{}`", other.unwrap_or(' ')));
                    }
                }
            } else if c == '"' {
                return Err("unescaped `\"` inside a double-quoted string".into());
            } else {
                out.push(c);
            }
        }
        return Ok(Some(out));
    }
    if let Some(body) = s.strip_prefix('\'') {
        let body = body
            .strip_suffix('\'')
            .ok_or("single-quoted string is not closed")?;
        return Ok(Some(body.replace("''", "'")));
    }
    if s == "null" || s == "~" {
        return Ok(None);
    }
    if s.starts_with(['{', '&', '*', '!', '|', '>', '@', '`']) {
        return Err(format!("unsupported YAML value `{s}`"));
    }
    Ok(Some(s.to_string()))
}

fn strip_comment(raw: &str) -> &str {
    let mut quote = None;
    let mut prev_space = true;
    for (i, c) in raw.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, '#') if prev_space => return &raw[..i],
            _ => {}
        }
        prev_space = c.is_whitespace();
    }
    raw
}

pub fn render_progress(tasks: &[TaskFile]) -> String {
    let mut sorted: Vec<&TaskFile> = tasks.iter().collect();
    sorted.sort_by(|a, b| (&a.plan, &a.id).cmp(&(&b.plan, &b.id)));

    let mut out = String::from(
        "| Id | Title | Plan | Status | Depends on |\n| --- | --- | --- | --- | --- |\n",
    );
    for t in &sorted {
        let file = t
            .path
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        let deps = if t.depends_on.is_empty() {
            "—".to_string()
        } else {
            t.depends_on.join(", ")
        };
        out.push_str(&format!(
            "| [{}]({file}) | {} | {} | {} | {deps} |\n",
            t.id,
            t.title.replace('|', "\\|"),
            t.plan,
            t.status,
        ));
    }

    let mut counts: BTreeMap<u64, (usize, usize)> = BTreeMap::new();
    for t in tasks {
        if let Some(n) = plan_number(&t.id) {
            let entry = counts.entry(n).or_default();
            entry.1 += 1;
            if t.status == Status::Done {
                entry.0 += 1;
            }
        }
    }
    out.push('\n');
    for (n, (done, total)) in counts {
        out.push_str(&format!("- Plan {n}: {done}/{total} done\n"));
    }
    out
}

/// Replaces the text between the progress markers; `None` when a marker is missing.
pub fn splice_progress(readme: &str, table: &str) -> Option<String> {
    let start = readme.find(PROGRESS_START)? + PROGRESS_START.len();
    let end = start + readme[start..].find(PROGRESS_END)?;
    Some(format!("{}\n{table}{}", &readme[..start], &readme[end..]))
}
