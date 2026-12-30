use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use peroun_cli::command::{CliCommand, Name, Scope};
use peroun_cli::mcp::{
    MASK, McpScope, Transport, holds_secret, parse_mcp_get, parse_mcp_list, redact_args,
};
use peroun_cli::mcp_spec::{McpSpec, add_json, split_json};
use peroun_secrets::{McpSecrets, delete_mcp, save_mcp};
use serde_json::{Value, json};

use super::consent::ConsentRequest;
use super::core::Ctx;
use super::errors::{ErrorCode, JobError};
use super::plugins::message;
use super::settings::KeychainRecord;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpAddRequest {
    pub name: String,
    pub scope: Scope,
    pub folder: Option<String>,
    pub server: McpAddServer,
}

#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum McpAddServer {
    Stdio {
        command: String,
        args: Vec<String>,
        env: Vec<SecretPair>,
    },
    Http {
        url: String,
        headers: Vec<SecretPair>,
    },
    Sse {
        url: String,
        headers: Vec<SecretPair>,
    },
    Json {
        json: String,
    },
}

#[derive(serde::Deserialize)]
pub struct SecretPair {
    pub name: String,
    pub value: String,
}

impl fmt::Debug for SecretPair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecretPair")
            .field("name", &self.name)
            .field("value", &MASK)
            .finish()
    }
}

// Arguments, addresses and pasted JSON can all carry a secret, so none of them is printed.
impl fmt::Debug for McpAddServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            McpAddServer::Stdio { command, args, env } => f
                .debug_struct("Stdio")
                .field("command", &redact_args(std::slice::from_ref(command)))
                .field("args", &redact_args(args))
                .field("env", env)
                .finish(),
            McpAddServer::Http { headers, .. } => web(f, "Http", headers),
            McpAddServer::Sse { headers, .. } => web(f, "Sse", headers),
            McpAddServer::Json { json } => f
                .debug_struct("Json")
                .field("json", &format_args!("<{} bytes>", json.len()))
                .finish(),
        }
    }
}

fn web(f: &mut fmt::Formatter<'_>, kind: &str, headers: &[SecretPair]) -> fmt::Result {
    f.debug_struct(kind)
        .field("url", &MASK)
        .field("headers", &headers)
        .finish()
}

impl fmt::Debug for McpAddRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("McpAddRequest")
            .field("name", &self.name)
            .field("scope", &self.scope)
            .field("folder", &self.folder)
            .field("server", &self.server)
            .finish()
    }
}

fn split_pairs(pairs: Vec<SecretPair>) -> (Vec<String>, BTreeMap<String, String>) {
    let names = pairs.iter().map(|p| p.name.clone()).collect();
    let values = pairs.into_iter().map(|p| (p.name, p.value)).collect();
    (names, values)
}

/// The names-only spec and the values for the keychain; duplicate names fail validation.
fn spec_of(server: McpAddServer) -> Result<(McpSpec, McpSecrets), JobError> {
    let (spec, secrets) = match server {
        McpAddServer::Stdio { command, args, env } => {
            let (env_names, env) = split_pairs(env);
            let spec = McpSpec::Stdio {
                command,
                args,
                env_names,
            };
            (
                spec,
                McpSecrets {
                    env,
                    ..McpSecrets::default()
                },
            )
        }
        McpAddServer::Http { url, headers } => {
            let (header_names, headers) = split_pairs(headers);
            let spec = McpSpec::Http { url, header_names };
            (
                spec,
                McpSecrets {
                    headers,
                    ..McpSecrets::default()
                },
            )
        }
        McpAddServer::Sse { url, headers } => {
            let (header_names, headers) = split_pairs(headers);
            let spec = McpSpec::Sse { url, header_names };
            (
                spec,
                McpSecrets {
                    headers,
                    ..McpSecrets::default()
                },
            )
        }
        McpAddServer::Json { json } => split_json(&json)?,
    };
    spec.validate()?;
    if !secrets.is_sendable() {
        return Err(JobError::invalid(
            "a value holds characters that cannot be sent",
        ));
    }
    Ok((spec, secrets))
}

/// Where a record lives: user scope has no folder, whatever folder the UI has chosen.
pub(crate) fn record_folder(scope: Scope, cwd: &Path) -> Option<String> {
    match scope {
        Scope::User => None,
        Scope::Project | Scope::Local => Some(cwd.to_string_lossy().into_owned()),
    }
}

/// An add checked on the caller's thread; the job asks, saves and runs it.
pub(crate) struct AddPlan {
    name: String,
    scope: Scope,
    cwd: std::path::PathBuf,
    asks: Vec<ConsentRequest>,
    entry: Option<String>,
    secrets: McpSecrets,
    env_names: Vec<String>,
    header_names: Vec<String>,
    cmd: CliCommand,
}

pub(crate) fn plan_add(ctx: &Ctx, req: McpAddRequest) -> Result<AddPlan, JobError> {
    let McpAddRequest {
        name,
        scope,
        folder,
        server,
    } = req;
    let parsed = Name::parse(&name)?;
    let cwd = ctx.resolve(folder.as_deref(), Some(scope))?;
    let (spec, secrets) = spec_of(server)?;
    // The command is checked with the arguments: both are kept in clear.
    let (url, args, env_names, header_names) = match &spec {
        McpSpec::Stdio {
            command,
            args,
            env_names,
        } => (
            None,
            std::iter::once(command).chain(args).cloned().collect(),
            env_names.clone(),
            vec![],
        ),
        McpSpec::Http { url, header_names } | McpSpec::Sse { url, header_names } => {
            (Some(url.as_str()), vec![], vec![], header_names.clone())
        }
    };
    let mut asks = Vec::new();
    if holds_secret(url, &args) {
        asks.push(ConsentRequest::StoreInClear { name: name.clone() });
    }
    if let McpSpec::Stdio { command, args, .. } = &spec {
        asks.push(ConsentRequest::AddProgramServer {
            name: name.clone(),
            command: redact_args(std::slice::from_ref(command)).concat(),
            args: redact_args(args),
        });
    }
    let named = !env_names.is_empty() || !header_names.is_empty();
    let helper = if named {
        ctx.mcp_helper()?
    } else {
        std::path::PathBuf::new()
    };
    let entry = named.then(peroun_secrets::new_mcp_entry_id);
    let server_json = add_json(&spec, entry.as_deref(), &helper)?;
    let cmd = CliCommand::mcp_add_json(parsed, &server_json, scope)?;
    Ok(AddPlan {
        name,
        scope,
        cwd,
        asks,
        entry,
        secrets,
        env_names,
        header_names,
        cmd,
    })
}

const UNFINISHED: &str = "The agent did not finish; check the server list.";

fn failed(message: &str) -> JobError {
    JobError::new(ErrorCode::Failed, message)
}

/// Asks first, keeps the values in the keychain and their record next, then adds; any failure
/// after the values were saved deletes them again.
pub(crate) fn add(ctx: &Ctx, plan: AddPlan) -> Result<Value, JobError> {
    let saved: Vec<String> = plan
        .env_names
        .iter()
        .chain(&plan.header_names)
        .cloned()
        .collect();
    let last = plan.asks.len().saturating_sub(1);
    for (i, ask) in plan.asks.iter().enumerate() {
        let granted = if i == last {
            ctx.consent.confirm_saving(ask, &saved)
        } else {
            ctx.consent.confirm(ask)
        };
        if !granted {
            return Err(JobError::declined());
        }
    }
    let Some(entry) = plan.entry else {
        return Ok(message(&ctx.run_ok(&plan.cmd, &plan.cwd)?));
    };
    let store = ctx.secrets.as_ref();
    save_mcp(store, &entry, &plan.secrets)
        .map_err(|_| failed("Could not save the values in the keychain"))?;
    let record_key = (
        plan.name.clone(),
        plan.scope,
        record_folder(plan.scope, &plan.cwd),
    );
    let record = KeychainRecord {
        server: plan.name,
        scope: plan.scope,
        folder: record_folder(plan.scope, &plan.cwd),
        entry: entry.clone(),
        env_names: plan.env_names,
        header_names: plan.header_names,
    };
    if let Err(why) = ctx.settings.update(|s| s.add_record(record)) {
        let _ = delete_mcp(store, &entry);
        return Err(failed(
            &why.message_or("Could not record the keychain entry"),
        ));
    }
    match ctx.run_ok(&plan.cmd, &plan.cwd) {
        Ok(out) => {
            // The agent took the name, so older records for it point at nothing still in use.
            let older = ctx
                .settings
                .update(|s| s.drop_older(&record_key, &entry))
                .unwrap_or_default();
            delete_entries(ctx, &older);
            Ok(message(&out))
        }
        // The agent may have saved the server before it was stopped, so its values stay.
        Err(error) if matches!(error.code, ErrorCode::Timeout | ErrorCode::TooLarge) => {
            Err(JobError::new(error.code, UNFINISHED))
        }
        Err(error) => {
            delete_entries(ctx, &forget(ctx, &entry));
            Err(error)
        }
    }
}

/// Drops the record first, so a failed write leaves an orphan entry rather than a record that
/// points at a deleted one; returns the entries that may now be deleted.
fn forget(ctx: &Ctx, entry: &str) -> Vec<String> {
    match ctx.settings.update(|s| s.drop_entry(entry)) {
        Ok(()) => vec![entry.to_string()],
        Err(_) => Vec::new(),
    }
}

/// Whether every entry was deleted.
fn delete_entries(ctx: &Ctx, entries: &[String]) -> bool {
    let failed = entries
        .iter()
        .filter(|entry| delete_mcp(ctx.secrets.as_ref(), entry).is_err())
        .count();
    failed == 0
}

fn scope_of(scope: McpScope) -> Option<Scope> {
    match scope {
        McpScope::User => Some(Scope::User),
        McpScope::Project => Some(Scope::Project),
        McpScope::Local => Some(Scope::Local),
        McpScope::Managed | McpScope::Plugin | McpScope::Other => None,
    }
}

fn record_for(ctx: &Ctx, name: &str, scope: McpScope, cwd: &Path) -> Option<KeychainRecord> {
    let scope = scope_of(scope)?;
    let folder = record_folder(scope, cwd);
    ctx.settings
        .read(|s| s.record(name, scope, folder.as_deref()).cloned())
}

/// A server missing from the list keeps its values: absence is not proof it is gone, as on a
/// branch without the project's `.mcp.json`.
pub(crate) fn list(ctx: &Ctx, cwd: &Path) -> Result<Value, JobError> {
    let out = ctx.run_ok(&CliCommand::McpList, cwd)?;
    let mut list = parse_mcp_list(&String::from_utf8_lossy(&out.stdout));
    for row in list
        .servers
        .iter_mut()
        .filter(|r| r.scope.is_none() && !r.read_only)
    {
        if let Some(scope) = recorded_scope(ctx, &row.name, cwd) {
            row.scope = Some(scope);
            row.in_keychain = true;
        }
    }
    Ok(json!({ "servers": list.servers, "checkedAtMs": (ctx.clock)() }))
}

/// The scope of Peroun's record for a list row, local over project over user as the agent
/// shows them; the keychain is never read.
fn recorded_scope(ctx: &Ctx, name: &str, cwd: &Path) -> Option<McpScope> {
    [
        (Scope::Local, McpScope::Local),
        (Scope::Project, McpScope::Project),
        (Scope::User, McpScope::User),
    ]
    .into_iter()
    .find(|(scope, _)| {
        let folder = record_folder(*scope, cwd);
        ctx.settings
            .read(|s| s.record(name, *scope, folder.as_deref()).is_some())
    })
    .map(|(_, row)| row)
}

fn merge(names: &mut Vec<String>, more: &[String]) {
    for name in more {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
}

/// The details with the names Peroun saved for the server; no value and no entry id.
pub(crate) fn get(ctx: &Ctx, name: Name, cwd: &Path) -> Result<Value, JobError> {
    let out = ctx.run_ok(&CliCommand::McpGet { name }, cwd)?;
    let mut details =
        parse_mcp_get(&String::from_utf8_lossy(&out.stdout)).ok_or_else(JobError::parse)?;
    if let Some(record) = record_for(ctx, &details.name, details.scope, cwd) {
        match details.transport {
            Transport::Stdio => merge(&mut details.env_names, &record.env_names),
            Transport::Http | Transport::Sse => {
                merge(&mut details.header_names, &record.header_names);
            }
            Transport::Other => {}
        }
        details.in_keychain = true;
    }
    Ok(serde_json::to_value(details).unwrap_or(Value::Null))
}

pub(crate) const NO_RECORD: &str =
    "Peroun has no record of this server's saved values, so they were left in the keychain.";
const NOT_DELETED: &str = "Peroun could not delete this server's saved values from the keychain.";

const NOT_FORGOTTEN: &str = "Peroun could not update its settings, so this server's saved values were left in the keychain.";
const GONE_DELETED: &str = "Peroun deleted the values it had saved for this server.";

/// Why saved values stayed in the keychain after a remove.
#[derive(Clone, Copy)]
enum Kept {
    Left(&'static str),
    NotDeleted,
}

impl Kept {
    fn text(self) -> &'static str {
        match self {
            Kept::Left(text) => text,
            Kept::NotDeleted => NOT_DELETED,
        }
    }

    fn kind(self) -> &'static str {
        match self {
            Kept::Left(_) => "left",
            Kept::NotDeleted => "notDeleted",
        }
    }
}

fn with_note(mut result: Value, kept: Option<Kept>) -> Value {
    if let Some(kept) = kept {
        let note = kept.text();
        let text = result["message"].as_str().unwrap_or_default();
        let joined = if text.is_empty() {
            note.to_string()
        } else {
            format!("{text} {note}")
        };
        result["message"] = Value::String(joined);
        result["keychain"] = Value::String(kept.kind().to_string());
    }
    result
}

/// The agent's per-scope answer that the server is not in `scope`: proof that nothing there uses
/// its values. The scope-less form leaves out project servers awaiting approval, so it is not.
fn says_not_in_scope(out: &peroun_cli::run::Output, name: &str, scope: Scope) -> bool {
    let named = format!("No MCP server named \"{name}\" in ");
    let Some(line) = super::errors::lines(&out.stderr)
        .map(str::trim)
        .find(|line| !line.is_empty())
    else {
        return false;
    };
    line.strip_prefix(&named).is_some_and(|rest| {
        rest.starts_with(&format!("{} scope", scope.as_arg()))
            || (scope == Scope::Project && rest.starts_with(".mcp.json"))
    })
}

type Key = (String, Scope, Option<String>);

/// Records first, then entries: a failed write deletes nothing.
fn forget_servers(ctx: &Ctx, keys: &[Key]) -> Option<Kept> {
    let dropped = ctx.settings.update(|s| {
        keys.iter()
            .flat_map(|k| s.drop_older(k, ""))
            .collect::<Vec<_>>()
    });
    match dropped {
        Err(_) => Some(Kept::Left(NOT_FORGOTTEN)),
        Ok(entries) => (!delete_entries(ctx, &entries)).then_some(Kept::NotDeleted),
    }
}

const OPEN_DETAILS: &str = "Open its details to remove its saved values.";
const IN_SEVERAL_SCOPES: &str =
    "This server is set up in more than one scope. Open its details to choose which to remove.";
const SCOPE_UNKNOWN: &str = "Peroun could not tell which scope the server was removed from, so \
                             its saved values were left in the keychain.";

fn in_several_scopes(out: &peroun_cli::run::Output) -> bool {
    let stdout = String::from_utf8_lossy(&out.stdout);
    super::errors::lines(&out.stderr)
        .chain(super::errors::lines(&stdout))
        .any(|line| line.contains("exists in multiple scopes"))
}

/// The scope in `Removed MCP server <name> from <scope> config`, when the agent names one.
fn removed_scope(out: &peroun_cli::run::Output) -> Option<Scope> {
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|line| {
            let rest = line.trim().strip_prefix("Removed MCP server ")?;
            let (_, tail) = rest.rsplit_once(" from ")?;
            match tail.strip_suffix(" config")? {
                "user" => Some(Scope::User),
                "project" => Some(Scope::Project),
                "local" => Some(Scope::Local),
                _ => None,
            }
        })
}

/// Decides from Peroun's record and the agent's answer alone: `mcp get` would start the server.
/// Without a scope the agent picks the one scope that has the server, or refuses.
pub(crate) fn remove(
    ctx: &Ctx,
    name: Name,
    scope: Option<Scope>,
    cwd: &Path,
    in_keychain: bool,
) -> Result<Value, JobError> {
    let server = name.as_str().to_string();
    let key = |scope: Scope| (server.clone(), scope, record_folder(scope, cwd));
    let tried = scope.map_or_else(
        || vec![Scope::Local, Scope::Project, Scope::User],
        |s| vec![s],
    );
    let recorded: Vec<Key> = tried
        .into_iter()
        .map(key)
        .filter(|k| {
            ctx.settings
                .read(|s| s.record(&k.0, k.1, k.2.as_deref()).is_some())
        })
        .collect();
    let cmd = match scope {
        Some(scope) => CliCommand::McpRemove { name, scope },
        None => CliCommand::McpRemoveAnyScope { name },
    };
    let out = ctx.run(&cmd, cwd)?;
    if !out.success() {
        let mut error = JobError::failed(&out);
        let note = match scope {
            None if in_several_scopes(&out) => {
                return Err(JobError::new(ErrorCode::ManyScopes, IN_SEVERAL_SCOPES));
            }
            None => (!recorded.is_empty()).then_some(OPEN_DETAILS),
            Some(scope) if !recorded.is_empty() && says_not_in_scope(&out, &server, scope) => {
                Some(forget_servers(ctx, &recorded).map_or(GONE_DELETED, Kept::text))
            }
            Some(_) => None,
        };
        if let Some(note) = note {
            error.message = format!("{} {note}", error.message);
        }
        return Err(error);
    }
    // Only a success line that names the scope proves which scope's values are unused now.
    let confirmed = removed_scope(&out).filter(|removed| scope.is_none_or(|s| s == *removed));
    let note = match confirmed {
        Some(removed) => match recorded.iter().find(|k| k.1 == removed) {
            Some(k) => forget_servers(ctx, std::slice::from_ref(k)),
            None => in_keychain.then_some(Kept::Left(NO_RECORD)),
        },
        None => (!recorded.is_empty() || in_keychain).then_some(Kept::Left(SCOPE_UNKNOWN)),
    };
    Ok(with_note(removed_message(&out), note))
}

/// The `Removed MCP server` line, else the first line; never the `File modified:` path.
fn removed_message(out: &peroun_cli::run::Output) -> Value {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = super::errors::lines(&stdout)
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("File modified:"))
        .collect();
    let line = lines
        .iter()
        .find(|line| line.starts_with("Removed MCP server "))
        .or(lines.first());
    json!({ "message": super::errors::shown(line.copied().unwrap_or_default()) })
}

/// How a server's sign-in runs: the login command, or the agent itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LoginVia {
    Login,
    Agent,
}

pub struct LoginTerminal {
    pub spec: peroun_pty::PtySpec,
    pub title: String,
    pub hint: Option<String>,
    pub via: LoginVia,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginOpened {
    pub pty_id: String,
    pub hint: Option<String>,
    pub via: LoginVia,
}

const HELP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// `<agent> mcp --help`, run as the core's other runs are.
pub(crate) fn help_spec(ctx: &Ctx, cwd: &Path) -> Result<peroun_cli::run::RunSpec, JobError> {
    let mut spec = ctx.spec(&CliCommand::McpList, cwd)?;
    spec.args = ["mcp", "--help"].map(str::to_string).to_vec();
    spec.timeout = HELP_TIMEOUT;
    spec.stdin = None;
    Ok(spec)
}

/// Whether the help lists a `login` command among its entries.
pub(crate) fn lists_login(help: &str) -> bool {
    help.lines().any(|line| {
        let entry = line.trim_start();
        let indent = line.len() - entry.len();
        (1..=4).contains(&indent) && entry.split_whitespace().next() == Some("login")
    })
}

/// A plugin's server: the login refuses every form of its name.
pub(crate) fn is_plugin_server(name: &Name) -> bool {
    name.as_str().starts_with("plugin:")
}

pub(crate) fn agent_hint(name: &Name) -> String {
    format!(
        "In the terminal, type /mcp, pick {} and choose its sign-in. \
         Peroun reconnects it in your open sessions when you come back.",
        name.as_str()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed_with(stderr: &str) -> peroun_cli::run::Output {
        peroun_cli::run::Output {
            code: Some(1),
            stdout: Vec::new(),
            stderr: stderr.to_string(),
            stderr_truncated: false,
        }
    }

    #[test]
    fn only_the_per_scope_answer_proves_a_server_is_gone() {
        let local = failed_with("No MCP server named \"s\" in local scope");
        assert!(says_not_in_scope(&local, "s", Scope::Local));
        assert!(!says_not_in_scope(&local, "s", Scope::User));
        let project = failed_with("No MCP server named \"s\" in .mcp.json");
        assert!(says_not_in_scope(&project, "s", Scope::Project));
        assert!(!says_not_in_scope(&project, "s", Scope::Local));
        let any = failed_with("No MCP server named \"s\". Configured servers: a, b");
        for scope in [Scope::User, Scope::Project, Scope::Local] {
            assert!(!says_not_in_scope(&any, "s", scope));
        }
        assert!(!says_not_in_scope(&local, "t", Scope::Local));
    }

    #[test]
    fn login_is_an_entry_not_a_word_in_a_description() {
        let listed = "Commands:\r\n  login [options] <name>  Authenticate\r\n  logout <name>\r\n";
        assert!(lists_login(listed));
        let described = "Commands:\n  logout <name>         Clear the\n                        login of a server\n";
        assert!(!lists_login(described));
        assert!(!lists_login("Usage: agent mcp login [options] <name>\n"));
    }
}
