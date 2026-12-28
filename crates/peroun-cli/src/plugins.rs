//! Parses the plugin list and plugin details output.

use std::fmt;

use serde_json::{Map, Value};

use crate::command::PluginId;
use crate::text::{clean, clean_line};

// `PluginId` allows 128 bytes on each side of the `@`.
const MAX_ID: usize = 257;
const MAX_PART: usize = 256;
const MAX_VERSION: usize = 64;
const MAX_DESCRIPTION: usize = 2000;
const MAX_ERROR: usize = 500;
const MAX_ERRORS: usize = 20;
const MAX_COMPONENT_NAME: usize = 200;
const MAX_COMPONENTS: usize = 1000;
const MAX_PROJECT_PATH: usize = 4096;
const MAX_ITEMS: usize = 10_000;
const MAX_INSTALL_PATH: usize = 4_096;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginList {
    pub installed: Vec<Plugin>,
    pub available: Vec<AvailablePlugin>,
    pub dropped: usize,
}

#[derive(Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plugin {
    pub id: String,
    pub name: String,
    pub marketplace: String,
    pub version: Option<String>,
    pub scope: PluginScope,
    pub enabled: bool,
    pub description: Option<String>,
    pub errors: Vec<String>,
    /// A newer version the agent reports.
    pub update: Option<String>,
    /// The folder a project or local install belongs to, as the agent prints it.
    pub project_path: Option<String>,
    /// The plugin's folder; never sent to the webview.
    #[serde(skip_serializing)]
    pub install_path: Option<String>,
}

// Free text and paths from the agent stay out of Debug output; only their size shows.
impl fmt::Debug for Plugin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Plugin")
            .field("id", &self.id)
            .field("version", &self.version)
            .field("scope", &self.scope)
            .field("enabled", &self.enabled)
            .field("update", &self.update)
            .field(
                "description_len",
                &self.description.as_ref().map(String::len),
            )
            .field("errors", &self.errors.len())
            .field("project_path", &self.project_path.is_some())
            .field(
                "install_path_len",
                &self.install_path.as_ref().map(|p| p.chars().count()),
            )
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginScope {
    User,
    Project,
    Local,
    Managed,
    Other,
}

#[derive(Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailablePlugin {
    pub id: String,
    pub name: String,
    pub marketplace: String,
    pub version: Option<String>,
    pub description: Option<String>,
    pub installed: bool,
    pub cost: Option<ContextCost>,
}

impl fmt::Debug for AvailablePlugin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AvailablePlugin")
            .field("id", &self.id)
            .field("version", &self.version)
            .field(
                "description_len",
                &self.description.as_ref().map(String::len),
            )
            .field("installed", &self.installed)
            .field("cost", &self.cost)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextCost {
    pub every_turn: Option<u64>,
    pub when_invoked: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginDetails {
    pub always_on: Option<u64>,
    pub components: Vec<Component>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    pub kind: ComponentKind,
    pub name: String,
    pub tokens: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ComponentKind {
    Skill,
    Agent,
    Command,
    Hook,
    McpServer,
    LspServer,
    Other,
}

/// A whole-list failure with a fixed message: `"not JSON"` or `"unexpected shape"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(pub &'static str);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for ParseError {}

/// Reads `plugin list --json`, with or without `--available`.
pub fn parse_plugin_list(stdout: &[u8]) -> Result<PluginList, ParseError> {
    let value: Value = serde_json::from_slice(stdout).map_err(|_| ParseError("not JSON"))?;
    let (installed, available): (&[Value], &[Value]) = match &value {
        Value::Array(items) => (items, &[]),
        Value::Object(map) => (
            array(map, "installed")
                .or_else(|| array(map, "plugins"))
                .unwrap_or(&[]),
            array(map, "available").unwrap_or(&[]),
        ),
        _ => return Err(ParseError("unexpected shape")),
    };
    let mut list = PluginList {
        installed: Vec::new(),
        available: Vec::new(),
        dropped: 0,
    };
    for item in installed {
        match installed_item(item) {
            Some(p) if list.installed.len() < MAX_ITEMS => list.installed.push(p),
            _ => list.dropped += 1,
        }
    }
    for item in available {
        match available_item(item) {
            Some(p) if list.available.len() < MAX_ITEMS => list.available.push(p),
            _ => list.dropped += 1,
        }
    }
    Ok(list)
}

fn array<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a [Value]> {
    map.get(key).and_then(Value::as_array).map(Vec::as_slice)
}

fn string<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key).and_then(Value::as_str)
}

fn plugin_id(map: &Map<String, Value>) -> Option<PluginId> {
    let raw = match string(map, "id").or_else(|| string(map, "pluginId")) {
        Some(id) => id.to_string(),
        None => {
            let name = string(map, "name")?;
            let marketplace =
                string(map, "marketplace").or_else(|| string(map, "marketplaceName"))?;
            format!("{name}@{marketplace}")
        }
    };
    PluginId::parse(&raw).ok()
}

fn nonblank_line(s: &str, max: usize) -> Option<String> {
    Some(clean_line(s, max)).filter(|s| !s.is_empty())
}

fn version(map: &Map<String, Value>, key: &str) -> Option<String> {
    string(map, key)
        .and_then(|v| nonblank_line(v, MAX_VERSION))
        .filter(|v| v != "unknown")
}

fn description(map: &Map<String, Value>, keys: [&str; 2]) -> Option<String> {
    keys.iter()
        .find_map(|k| string(map, k))
        .map(|d| clean(d, MAX_DESCRIPTION))
        .filter(|d| !d.trim().is_empty())
}

fn scope(map: &Map<String, Value>) -> PluginScope {
    let Some(s) = string(map, "scope") else {
        return PluginScope::Other;
    };
    match s.to_ascii_lowercase().as_str() {
        "user" => PluginScope::User,
        "project" => PluginScope::Project,
        "local" => PluginScope::Local,
        "managed" | "policy" | "enterprise" => PluginScope::Managed,
        _ => PluginScope::Other,
    }
}

fn installed_item(item: &Value) -> Option<Plugin> {
    let map = item.as_object()?;
    let id = plugin_id(map)?;
    let current = version(map, "version");
    let update = ["folderVersion", "latestVersion", "updateAvailable"]
        .iter()
        .find_map(|k| version(map, k))
        .filter(|u| Some(u) != current.as_ref());
    let errors = map
        .get("errors")
        .and_then(Value::as_array)
        .map(|errors| {
            errors
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|e| nonblank_line(e, MAX_ERROR))
                .take(MAX_ERRORS)
                .collect()
        })
        .unwrap_or_default();
    Some(Plugin {
        id: clean_line(id.as_str(), MAX_ID),
        name: clean_line(id.name(), MAX_PART),
        marketplace: clean_line(id.marketplace(), MAX_PART),
        version: current,
        scope: scope(map),
        enabled: map.get("enabled").and_then(Value::as_bool).unwrap_or(true),
        description: description(map, ["summary", "description"]),
        errors,
        update,
        project_path: string(map, "projectPath").and_then(project_path),
        install_path: string(map, "installPath").and_then(install_path),
    })
}

fn install_path(raw: &str) -> Option<String> {
    let fits = raw.chars().count() <= MAX_INSTALL_PATH && !raw.chars().any(char::is_control);
    (fits && !raw.is_empty()).then(|| raw.to_string())
}

// Spaces stay as printed: the host compares this with a real folder.
fn project_path(raw: &str) -> Option<String> {
    let path: String = clean(raw, MAX_PROJECT_PATH)
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    (!path.is_empty()).then_some(path)
}

fn available_item(item: &Value) -> Option<AvailablePlugin> {
    let map = item.as_object()?;
    let id = plugin_id(map)?;
    Some(AvailablePlugin {
        id: clean_line(id.as_str(), MAX_ID),
        name: clean_line(id.name(), MAX_PART),
        marketplace: clean_line(id.marketplace(), MAX_PART),
        version: version(map, "version"),
        description: description(map, ["description", "summary"]),
        installed: false,
        cost: None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Inventory,
    Costs(Columns),
}

/// Where the name and the always-on figure sit in a cost row, counted in cells.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Columns {
    name: usize,
    always_on: usize,
}

/// Reads `plugin details <id>`. Text in another layout gives no figure and no components.
pub fn parse_plugin_details(stdout: &str) -> PluginDetails {
    let mut details = PluginDetails {
        always_on: None,
        components: Vec::new(),
    };
    let mut section = Section::None;
    for raw in lines(stdout) {
        let line = raw.trim();
        if line.eq_ignore_ascii_case("Component inventory") {
            section = Section::Inventory;
            continue;
        }
        if let Some(rest) = strip_prefix_ignore_case(line, "Always-on:") {
            if details.always_on.is_none() {
                details.always_on = figure(rest.trim_start().trim_start_matches('~').trim_start());
            }
            section = Section::None;
            continue;
        }
        if let Some(columns) = cost_header(line) {
            section = Section::Costs(columns);
            continue;
        }
        match section {
            Section::None => {}
            Section::Inventory if line.is_empty() => {}
            Section::Inventory => match inventory_row(line) {
                Some((kind, names)) => {
                    for name in names {
                        if details.components.len() < MAX_COMPONENTS {
                            details.components.push(Component {
                                kind,
                                name,
                                tokens: None,
                            });
                        }
                    }
                }
                // An unindented line is the next heading; anything else is one unreadable row.
                None if !raw.starts_with(char::is_whitespace) => section = Section::None,
                None => {}
            },
            Section::Costs(_) if line.is_empty() => section = Section::None,
            Section::Costs(columns) => cost_row(line, columns, &mut details.components),
        }
    }
    details
}

/// Lines split on LF, CRLF or a lone CR.
pub(crate) fn lines(s: &str) -> impl Iterator<Item = &str> {
    s.split('\n')
        .flat_map(|l| l.strip_suffix('\r').unwrap_or(l).split('\r'))
}

fn strip_prefix_ignore_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &s[prefix.len()..])
}

/// A header naming an `always-on` column, such as `component  always-on  on-invoke`.
fn cost_header(line: &str) -> Option<Columns> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let find = |name: &str| words.iter().position(|w| w.eq_ignore_ascii_case(name));
    let always_on = find("always-on")?;
    let named = find("component").or_else(|| find("name"));
    let digits = words.iter().any(|w| w.bytes().any(|b| b.is_ascii_digit()));
    if digits || (named.is_none() && find("on-invoke").is_none()) {
        return None;
    }
    let name = named.unwrap_or(0);
    (name != always_on).then_some(Columns { name, always_on })
}

/// Splits a cost row into cells, keeping `~ 900` and `< 20` as one cell each.
fn cells(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut words = line.split_whitespace().peekable();
    while let Some(word) = words.next() {
        match words
            .next_if(|n| matches!(word, "~" | "<") && n.starts_with(|c: char| c.is_ascii_digit()))
        {
            Some(figure) => out.push(format!("{word}{figure}")),
            None => out.push(word.to_string()),
        }
    }
    out
}

/// Digits with `,` or `_` separators, up to the first other character.
fn figure(s: &str) -> Option<u64> {
    let mut total: u64 = 0;
    let mut digits = 0;
    for b in s.bytes() {
        match b {
            b'0'..=b'9' => {
                total = total.checked_mul(10)?.checked_add(u64::from(b - b'0'))?;
                digits += 1;
            }
            b',' | b'_' if digits > 0 => {}
            _ => break,
        }
    }
    (digits > 0).then_some(total)
}

fn component_kind(text: &str) -> ComponentKind {
    let lower = text.to_ascii_lowercase();
    match lower.strip_suffix('s').unwrap_or(&lower) {
        "skill" | "command" => ComponentKind::Skill,
        "agent" => ComponentKind::Agent,
        "hook" => ComponentKind::Hook,
        "mcp server" => ComponentKind::McpServer,
        "lsp server" => ComponentKind::LspServer,
        _ => ComponentKind::Other,
    }
}

/// `Skills (2)  greet, wave  (note)` gives the kind and the names.
fn inventory_row(line: &str) -> Option<(ComponentKind, Vec<String>)> {
    let open = line.find('(')?;
    let kind_text = line[..open].trim();
    if !kind_text.chars().any(char::is_alphabetic) || kind_text.contains(')') {
        return None;
    }
    let after = &line[open + 1..];
    let close = after.find(')')?;
    let count = &after[..close];
    if count.is_empty() || !count.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let rest = after[close + 1..].trim_start();
    let end = [rest.find("  "), rest.find('(')]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(rest.len());
    let names = rest[..end]
        .split(", ")
        .filter_map(|n| nonblank_line(n, MAX_COMPONENT_NAME))
        .collect();
    Some((component_kind(kind_text), names))
}

/// `greet  ~900  ~1,500` sets the always-on figure of the named component.
fn cost_row(line: &str, columns: Columns, components: &mut [Component]) {
    let cells = cells(line);
    let Some(name) = cells.get(columns.name) else {
        return;
    };
    let tokens = cells.get(columns.always_on).and_then(|cell| {
        if cell.starts_with('<') {
            None
        } else {
            figure(cell.trim_start_matches('~').trim_start())
        }
    });
    let fires = |k: ComponentKind| {
        !matches!(
            k,
            ComponentKind::Hook | ComponentKind::McpServer | ComponentKind::LspServer
        )
    };
    if let Some(c) = components
        .iter_mut()
        .find(|c| c.name == *name && fires(c.kind) && c.tokens.is_none())
    {
        c.tokens = tokens;
    }
}
