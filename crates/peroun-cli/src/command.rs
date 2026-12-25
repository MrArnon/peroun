//! Typed `plugin` and `mcp` commands that render to exact argument lists.

use std::fmt;
use std::time::Duration;

use crate::text::is_invisible_format;

const MAX_PART: usize = 128;
const MAX_SOURCE: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    User,
    Project,
    Local,
}

impl Scope {
    pub fn as_arg(self) -> &'static str {
        match self {
            Scope::User => "user",
            Scope::Project => "project",
            Scope::Local => "local",
        }
    }
}

/// A refusal with a fixed message, safe to show as is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidInput(pub &'static str);

impl fmt::Display for InvalidInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for InvalidInput {}

/// `<name>@<marketplace>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginId {
    id: String,
    at: usize,
}

impl PluginId {
    pub fn parse(s: &str) -> Result<PluginId, InvalidInput> {
        const REFUSED: InvalidInput = InvalidInput("not a plugin id");
        let (name, marketplace) = s.split_once('@').ok_or(REFUSED)?;
        let part_ok = |p: &str| is_token(p, |c| matches!(c, '.' | '_' | '-'));
        if !part_ok(name) || !part_ok(marketplace) {
            return Err(REFUSED);
        }
        Ok(PluginId {
            id: s.to_string(),
            at: name.len(),
        })
    }

    pub fn as_str(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.id[..self.at]
    }

    pub fn marketplace(&self) -> &str {
        &self.id[self.at + 1..]
    }
}

/// A server or marketplace name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name(String);

impl Name {
    pub fn parse(s: &str) -> Result<Name, InvalidInput> {
        if is_token(s, |c| matches!(c, '.' | '_' | ':' | '-')) {
            Ok(Name(s.to_string()))
        } else {
            Err(InvalidInput("not a valid name"))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A marketplace source: a repository, a URL or a local path.
#[derive(Clone, PartialEq, Eq)]
pub struct Source(String);

impl fmt::Debug for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Source").field(&debug_text(&self.0)).finish()
    }
}

/// `scheme://user:token@host/…` with the user info replaced, for Debug output.
pub(crate) fn hide_userinfo(s: &str) -> String {
    let Some(scheme_end) = s.find("://").map(|i| i + 3) else {
        return s.to_string();
    };
    let rest = &s[scheme_end..];
    // Up to the first `/` only, so a password holding `?` or `#` is hidden too.
    let authority = rest.find('/').map_or(rest, |i| &rest[..i]);
    match authority.rfind('@') {
        Some(at) => format!("{}***{}", &s[..scheme_end], &rest[at..]),
        None => s.to_string(),
    }
}

/// Free text for Debug output: secret-shaped values masked, user info hidden.
pub(crate) fn debug_text(s: &str) -> String {
    hide_userinfo(&crate::mcp::redact_detail(s))
}

impl Source {
    pub fn parse(s: &str) -> Result<Source, InvalidInput> {
        let forbidden = |c: char| {
            c < ' '
                || ('\u{7f}'..='\u{9f}').contains(&c)
                || matches!(c, '\u{2028}' | '\u{2029}')
                || is_invisible_format(c)
        };
        let ok = !s.is_empty()
            && s.len() <= MAX_SOURCE
            && !s.chars().any(forbidden)
            && !s.starts_with(|c: char| c == '-' || c.is_whitespace())
            && !s.ends_with(char::is_whitespace);
        if ok {
            Ok(Source(s.to_string()))
        } else {
            Err(InvalidInput("not a valid source"))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn with_scope<'a>(head: &[&'a str], scope: Option<Scope>) -> Vec<&'a str> {
    let mut args = head.to_vec();
    if let Some(scope) = scope {
        args.extend(["--scope", scope.as_arg()]);
    }
    args
}

fn is_token(s: &str, extra: impl Fn(char) -> bool) -> bool {
    (1..=MAX_PART).contains(&s.len())
        && s.starts_with(|c: char| c.is_ascii_alphanumeric())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || extra(c))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    PluginList {
        available: bool,
    },
    PluginDetails {
        id: PluginId,
    },
    PluginInstall {
        id: PluginId,
        scope: Scope,
    },
    PluginUninstall {
        id: PluginId,
        scope: Scope,
    },
    PluginEnable {
        id: PluginId,
        scope: Option<Scope>,
    },
    PluginDisable {
        id: PluginId,
        scope: Option<Scope>,
    },
    PluginUpdate {
        id: PluginId,
        scope: Option<Scope>,
    },
    MarketplaceList,
    MarketplaceAdd {
        source: Source,
    },
    MarketplaceRemove {
        name: Name,
    },
    MarketplaceUpdate {
        name: Option<Name>,
    },
    McpList,
    McpGet {
        name: Name,
    },
    McpAddJson(McpAddJson),
    McpRemove {
        name: Name,
        scope: Scope,
    },
    /// No `--scope`: the agent removes the server from the one scope that has it, or refuses
    /// when several do.
    McpRemoveAnyScope {
        name: Name,
    },
}

/// An `mcp add-json` request; the server JSON goes to the child on stdin.
#[derive(Clone, PartialEq, Eq)]
pub struct McpAddJson {
    name: Name,
    json: String,
    scope: Scope,
}

impl fmt::Debug for McpAddJson {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("McpAddJson")
            .field("name", &self.name)
            .field("json", &format_args!("<{} bytes>", self.json.len()))
            .field("scope", &self.scope)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
}

impl CliCommand {
    /// Refuses a value that is not a JSON object, or one with a top-level "env" or "headers" key.
    pub fn mcp_add_json(
        name: Name,
        server: &serde_json::Value,
        scope: Scope,
    ) -> Result<CliCommand, InvalidInput> {
        const REFUSED: InvalidInput = InvalidInput("secret values must go through the keychain");
        let object = server.as_object().ok_or(REFUSED)?;
        if object.contains_key("env") || object.contains_key("headers") {
            return Err(REFUSED);
        }
        Ok(CliCommand::McpAddJson(McpAddJson {
            name,
            json: server.to_string(),
            scope,
        }))
    }

    pub fn args(&self) -> Vec<String> {
        use CliCommand::*;
        let args: Vec<&str> = match self {
            PluginList { available: false } => vec!["plugin", "list", "--json"],
            PluginList { available: true } => vec!["plugin", "list", "--json", "--available"],
            PluginDetails { id } => vec!["plugin", "details", id.as_str()],
            PluginInstall { id, scope } => {
                with_scope(&["plugin", "install", id.as_str(), "--json"], Some(*scope))
            }
            PluginUninstall { id, scope } => with_scope(
                &["plugin", "uninstall", id.as_str(), "--json"],
                Some(*scope),
            ),
            PluginEnable { id, scope } => {
                with_scope(&["plugin", "enable", id.as_str(), "--json"], *scope)
            }
            PluginDisable { id, scope } => {
                with_scope(&["plugin", "disable", id.as_str(), "--json"], *scope)
            }
            PluginUpdate { id, scope } => {
                with_scope(&["plugin", "update", id.as_str(), "--json"], *scope)
            }
            MarketplaceList => vec!["plugin", "marketplace", "list", "--json"],
            MarketplaceAdd { source } => {
                vec!["plugin", "marketplace", "add", source.as_str(), "--json"]
            }
            MarketplaceRemove { name } => {
                vec!["plugin", "marketplace", "remove", name.as_str(), "--json"]
            }
            MarketplaceUpdate { name: None } => vec!["plugin", "marketplace", "update"],
            MarketplaceUpdate { name: Some(name) } => {
                vec!["plugin", "marketplace", "update", name.as_str(), "--json"]
            }
            McpList => vec!["mcp", "list"],
            McpGet { name } => vec!["mcp", "get", name.as_str()],
            McpAddJson(add) => vec![
                "mcp",
                "add-json",
                "--scope",
                add.scope.as_arg(),
                add.name.as_str(),
                "-",
            ],
            McpRemove { name, scope } => {
                vec!["mcp", "remove", "--scope", scope.as_arg(), name.as_str()]
            }
            McpRemoveAnyScope { name } => vec!["mcp", "remove", name.as_str()],
        };
        args.into_iter().map(str::to_string).collect()
    }

    pub fn stdin(&self) -> Option<Vec<u8>> {
        match self {
            CliCommand::McpAddJson(add) => Some(add.json.clone().into_bytes()),
            _ => None,
        }
    }

    pub fn access(&self) -> Access {
        use CliCommand::*;
        match self {
            PluginList { .. }
            | PluginDetails { .. }
            | MarketplaceList
            | McpList
            | McpGet { .. } => Access::Read,
            _ => Access::Write,
        }
    }

    pub fn timeout(&self) -> Duration {
        use CliCommand::*;
        let secs = match self {
            McpList => 60,
            PluginInstall { .. }
            | PluginUpdate { .. }
            | MarketplaceAdd { .. }
            | MarketplaceUpdate { .. } => 300,
            _ if self.access() == Access::Read => 20,
            _ => 120,
        };
        Duration::from_secs(secs)
    }
}
